#include "backend.h"
#include "defaultapps.h"

#include <QTimer>
#include <utility>
#include <QJsonObject>
#include <QJsonDocument>
#include <functional>
#include "../../common/menu_defaults.h"
#include "../../common/widget_order.h"
#include "../../common/shifts.h"
#include "../../common/world_cities.h"
#include <QTimeZone>

#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QFontDatabase>
#include <QProcess>
#include <QCoreApplication>
#include <QRegularExpression>
#include <QSet>
#include <QSaveFile>
#include <QStandardPaths>
#include <QUrl>

#include <algorithm>

#include "../../common/i18n.h"
#include "desktopentry.h"
#include "minitoml.h"
#include "shortcuts.h"
#include "wallpapers.h"

namespace {

QString home() { return QDir::homePath(); }

QString colorOr(const QMap<QString, QVariant>& t, const char* key, const QString& fallback) {
    const QVariant v = t.value(QLatin1String(key));
    return v.isValid() && !v.toString().isEmpty() ? v.toString() : fallback;
}

}  // namespace

Backend::Backend(QString appearancePath, QStringList themeFiles, QObject* parent)
    : QObject(parent), m_path(std::move(appearancePath)), m_themeFiles(std::move(themeFiles)) {
    if (m_path.isEmpty()) m_path = home() + QStringLiteral("/.config/wavewm/appearance.toml");
    if (m_themeFiles.isEmpty()) {
        // od najnižeg ka najvišem prioritetu, isto kao u WM-u
        m_themeFiles = {QStringLiteral("/usr/share/wavewm/themes.toml"),
                        home() + QStringLiteral("/.config/linuxpanel/themes.toml"),
                        home() + QStringLiteral("/.config/wavewm/themes.toml")};
    }
    m_configPath = home() + QStringLiteral("/.config/wavewm/config.toml");
    m_xkbLst = QStringLiteral("/usr/share/X11/xkb/rules/base.lst");
    m_entries = desktopentry::installed();
    for (const DesktopEntry& e : m_entries) {
        m_installedApps.push_back(QVariantMap{{QStringLiteral("name"), e.name},
                                              {QStringLiteral("exec"), desktopentry::launchCommand(e)},
                                              {QStringLiteral("icon"), e.icon}});
    }
    loadExtras();
    m_fontFamilies = QFontDatabase::families();
    m_cursorThemes = scanCursorThemes();
    m_iconThemes = scanIconThemes();
    loadThemes(m_themeFiles);
    load();
}

QStringList Backend::scanIconThemes() {
    QStringList found;
    const QStringList roots = {QStringLiteral("/usr/share/icons"), home() + QStringLiteral("/.icons"),
                               home() + QStringLiteral("/.local/share/icons")};
    for (const QString& root : roots) {
        const auto entries = QDir(root).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
        for (const QString& e : entries) {
            if (found.contains(e)) continue;
            QFile idx(root + u'/' + e + QStringLiteral("/index.theme"));
            if (!idx.open(QIODevice::ReadOnly | QIODevice::Text)) continue;
            // teme samo za kursore nemaju liniju Directories=; „hicolor“ je rezervna i ne bira se
            if (e != QLatin1String("hicolor") && idx.readAll().contains("Directories=")) found << e;
        }
    }
    std::sort(found.begin(), found.end(), [](const QString& a, const QString& b) {
        return a.compare(b, Qt::CaseInsensitive) < 0;
    });
    return found;
}

QStringList Backend::scanCursorThemes() {
    QStringList found;
    const QStringList roots = {QStringLiteral("/usr/share/icons"), home() + QStringLiteral("/.icons"),
                               home() + QStringLiteral("/.local/share/icons")};
    for (const QString& root : roots) {
        const auto entries = QDir(root).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
        for (const QString& e : entries) {
            if (QDir(root + u'/' + e + QStringLiteral("/cursors")).exists() && !found.contains(e)) found << e;
        }
    }
    std::sort(found.begin(), found.end(), [](const QString& a, const QString& b) {
        return a.compare(b, Qt::CaseInsensitive) < 0;
    });
    return found;
}

void Backend::loadThemes(const QStringList& files) {
    QMap<QString, QMap<QString, QVariant>> merged;   // id → ključevi
    QStringList order;
    QString defaultTheme;
    for (const QString& f : files) {
        QFile file(f);
        if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) continue;
        const auto doc = minitoml::parse(QString::fromUtf8(file.readAll()));
        const QString def = doc.value(QStringLiteral("meta")).value(QStringLiteral("default")).toString();
        if (!def.isEmpty()) defaultTheme = def;
        for (auto it = doc.cbegin(); it != doc.cend(); ++it) {
            if (!it.key().startsWith(QStringLiteral("themes."))) continue;
            const QString id = it.key().mid(7);
            if (!merged.contains(id)) order << id;
            merged[id] = it.value();          // istoimena tema iz višeg fajla nadjačava
        }
    }
    std::sort(order.begin(), order.end(), [&](const QString& a, const QString& b) {
        return merged[a].value(QStringLiteral("display_name"), a).toString().compare(
                   merged[b].value(QStringLiteral("display_name"), b).toString(), Qt::CaseInsensitive) < 0;
    });
    m_themes.clear();
    for (const QString& id : order) {
        const auto& t = merged[id];
        const QString bg = colorOr(t, "bg", "#1a1b26");
        const QString top = colorOr(t, "titlebar_top", colorOr(t, "titlebar_focused", "#24253a"));
        QVariantMap m;
        m[QStringLiteral("id")] = id;
        m[QStringLiteral("name")] = t.value(QStringLiteral("display_name"), id).toString();
        m[QStringLiteral("dark")] = t.value(QStringLiteral("dark_mode"), true).toBool();
        m[QStringLiteral("bg")] = bg;
        m[QStringLiteral("bgAlt")] = colorOr(t, "bg_alt", bg);
        m[QStringLiteral("fg")] = colorOr(t, "fg", "#c0caf5");
        m[QStringLiteral("fgDim")] = colorOr(t, "fg_dim", "#6272a4");
        m[QStringLiteral("accent")] = colorOr(t, "accent", "#7aa2f7");
        m[QStringLiteral("border")] = colorOr(t, "border", "#2e3052");
        m[QStringLiteral("top")] = top;
        m[QStringLiteral("bottom")] = colorOr(t, "titlebar_bottom", top);
        m[QStringLiteral("text")] = colorOr(t, "titlebar_text", colorOr(t, "fg_bright", "#e0e3f4"));
        m[QStringLiteral("textInactive")] = colorOr(t, "titlebar_text_inactive", colorOr(t, "fg_dim", "#6272a4"));
        m[QStringLiteral("inactiveBar")] = colorOr(t, "titlebar_unfocused", bg);
        m[QStringLiteral("radius")] = static_cast<int>(t.value(QStringLiteral("corner_radius"), 6).toDouble());
        m[QStringLiteral("icons")] = t.value(QStringLiteral("button_style")).toString() == QLatin1String("icons");
        m[QStringLiteral("center")] = t.value(QStringLiteral("title_align")).toString() == QLatin1String("center");
        m[QStringLiteral("closeColor")] = colorOr(t, "button_close", colorOr(t, "danger", "#f7768e"));
        m[QStringLiteral("minColor")] = colorOr(t, "button_min", colorOr(t, "warning", "#e0af68"));
        m[QStringLiteral("maxColor")] = colorOr(t, "button_max", colorOr(t, "success", "#9ece6a"));
        m_themes.push_back(m);
    }
    if (m_theme.isEmpty()) m_theme = defaultTheme;
    emit themesChanged();
}

QVariantMap Backend::theme() const {
    for (const QVariant& v : m_themes) {
        if (v.toMap().value(QStringLiteral("id")).toString() == m_theme) return v.toMap();
    }
    return m_themes.isEmpty() ? QVariantMap{} : m_themes.first().toMap();
}

void Backend::applyWorkspaces(const QVariantMap& sec) {
    if (sec.isEmpty()) return;
    QStringList names = sec.value(QStringLiteral("names")).toStringList();
    for (QString& n : names) n = n.trimmed();
    const int cnt = static_cast<int>(sec.value(QStringLiteral("count"), 0.0).toDouble());
    int n = cnt > 0 ? cnt : qMax(names.size(), 4);
    n = qBound(1, n, kMaxWorkspaces);
    while (names.size() < n) names << QString::number(names.size() + 1);
    while (names.size() > n) names.removeLast();
    for (int i = 0; i < names.size(); ++i) if (names[i].isEmpty()) names[i] = QString::number(i + 1);
    m_wsNames = names;
}

void Backend::setIntQuiet(int& field, double raw, int off, int lo, int hi) {
    const int v = static_cast<int>(raw);
    field = v <= off ? off : qBound(lo, v, hi);
}

void Backend::setWorkspaceCount(int v) {
    v = qBound(1, v, kMaxWorkspaces);
    if (v == m_wsNames.size()) return;
    QStringList n = m_wsNames;
    while (n.size() < v) n << QString::number(n.size() + 1);
    while (n.size() > v) n.removeLast();
    set(m_wsNames, n);
}

void Backend::setWorkspaceName(int index, const QString& name) {
    if (index < 0 || index >= m_wsNames.size()) return;
    QStringList n = m_wsNames;
    n[index] = name.trimmed().isEmpty() ? QString::number(index + 1) : name.trimmed();
    set(m_wsNames, n);
}

// Odeljci koje toToml() ne piše; čuvaju se doslovno (sa komentarima) da ih „Primijeni“ ne obriše.
// Odeljci koje piše toToml(); ostali se čuvaju doslovno.
static const QStringList& knownSections() {
    static const QStringList known = {
        QStringLiteral("wallpaper"), QStringLiteral("font"), QStringLiteral("workspaces"), QStringLiteral("windows"),
        QStringLiteral("toolkit"), QStringLiteral("icons"), QStringLiteral("behavior"), QStringLiteral("mouse"),
        QStringLiteral("cursor"), QStringLiteral("autostart"), QStringLiteral("menu"), QStringLiteral("screenshot"), QStringLiteral("notifications"),
        QStringLiteral("weather"), QStringLiteral("widgets"), QStringLiteral("apps"), QStringLiteral("polkit"),
        QStringLiteral("rules"), QStringLiteral("shortcuts"), QStringLiteral("keyboard"), QStringLiteral("desktop")};
    return known;
}

// Šta „Primijeni“ smije da briše u postojećem fajlu (sve ostalo, i komentari, ostaje).
static minitoml::Ownership ownership() {
    minitoml::Ownership o;
    o.managed = knownSections();
    o.fullyOwned = {QStringLiteral("shortcuts")};           // obrisana prečica nestaje iz fajla
    o.optional = {
        {QString(), {QStringLiteral("theme")}},
        {QStringLiteral("windows"), {QStringLiteral("border_width")}},
        {QStringLiteral("toolkit"), {QStringLiteral("qt_sync")}},
        {QStringLiteral("weather"), {QStringLiteral("latitude"), QStringLiteral("longitude")}},
        {QStringLiteral("menu"), {QStringLiteral("items")}},
        {QStringLiteral("apps"), {QStringLiteral("terminal")}},
    };
    o.arrays = {QStringLiteral("rules")};                    // pravila se pišu iznova (redoslijed iz liste)
    return o;
}

QStringList Backend::foreignSections(const QString& text) {
    const QStringList& known = knownSections();
    QStringList out;
    QString current;          // tekst stranog odeljka koji se trenutno skuplja
    bool foreign = false;
    auto flush = [&] { if (foreign && !current.trimmed().isEmpty()) out << current.trimmed() + QLatin1Char('\n'); current.clear(); };
    for (const QString& line : text.split(QLatin1Char('\n'))) {
        const QString t = line.trimmed();
        if (t.startsWith(QLatin1Char('['))) {
            flush();
            QString name = t;
            name.remove(QLatin1Char('[')).remove(QLatin1Char(']'));
            name = name.section(QLatin1Char('#'), 0, 0).trimmed().section(QLatin1Char('.'), 0, 0).trimmed();
            foreign = !known.contains(name);
        }
        if (foreign) current += line + QLatin1Char('\n');
    }
    flush();
    return out;
}

void Backend::load() {
    // Prvo podrazumijevane vrijednosti: nepostojeći fajl (ili „Vrati“) mora poništiti izmjene
    const QString langBefore = m_language;
    m_language = QStringLiteral("auto");
    m_wpPath.clear(); m_wpMode = QStringLiteral("fill"); m_wpPick.clear();
    m_wpSource = QStringLiteral("image"); m_wpFolders.clear(); m_wpFoldersOff.clear(); m_wpCategory.clear();
    m_wpOrder = QStringLiteral("random"); m_wpInterval = 0; m_wpPerMonitor = false; m_wpColor = QStringLiteral("#000000");
    m_scrBlank = 10; m_scrLock = 0; m_scrSaver = 0; m_scrSaverCmd.clear(); m_scrInhibitFs = true; m_scrBlankOnLock = false;
    m_font.clear(); m_fontSize = 0.0;
    m_clickFocus = m_snapDrag = m_rootMenu = true;
    m_focusFollows = false;     // podrazumevano: fokus klikom
    {   // početne vrijednosti dolaze iz [general] u config.toml (ako je tamo već nešto podešeno)
        QFile cf(m_configPath);
        if (cf.open(QIODevice::ReadOnly | QIODevice::Text)) {
            const auto g = minitoml::parse(QString::fromUtf8(cf.readAll())).value(QStringLiteral("general"));
            m_focusFollows = g.value(QStringLiteral("focus_follows_mouse"), false).toBool();
            m_clickFocus = g.value(QStringLiteral("click_to_focus"), true).toBool();
            m_snapDrag = g.value(QStringLiteral("snap_on_drag"), true).toBool();
            if (g.contains(QStringLiteral("root_menu_command"))) m_rootMenu = !g.value(QStringLiteral("root_menu_command")).toString().trimmed().isEmpty();
        }
    }
    m_wsNames = {QStringLiteral("Dev"), QStringLiteral("Web"), QStringLiteral("Media"), QStringLiteral("Chat")};
    m_swPreviews = true; m_swAll = false; m_swGroup = false; m_animations = true; m_osd = true; m_focusStealing = true; m_argbFrames = true;
    m_titlebarH = 0; m_borderW = -1; m_qtTheme.clear(); m_xsettings = true;
    {   // broj i imena iz config.toml su početne vrijednosti
        QFile cf(m_configPath);
        if (cf.open(QIODevice::ReadOnly | QIODevice::Text)) {
            applyWorkspaces(minitoml::parse(QString::fromUtf8(cf.readAll())).value(QStringLiteral("workspaces")));
        }
    }
    m_fontRender = false; m_fontAa = true; m_fontHinting = QStringLiteral("slight"); m_fontSubpixel = QStringLiteral("rgb");
    m_fontLcd = QStringLiteral("default"); m_fontDpi = 0; m_iconTheme.clear();
    m_mouseApply = false; m_speed = 0.0; m_natural = false; m_left = false; m_tap = true;
    m_cursor.clear(); m_cursorSize = 0;
    m_autostart.clear();
    m_menuItems.clear();
    m_shotDir.clear(); m_shotDelay = 0; m_shotCopy = false; m_shotNotify = true; m_shotFps = 30;
    m_notifyEnabled = true; m_notifyDnd = false; m_notifyPosition = QStringLiteral("bottom-right");
    m_notifyTimeout = 6; m_notifyMax = 5;
    m_wSource = QStringLiteral("wavepanel"); m_wCity.clear(); m_wUnits = QStringLiteral("c"); m_wLat = m_wLon = QVariant();
    m_wRunner = true; m_wgClock = m_wgWeather = false; m_wgPos = QStringLiteral("top-right");
    m_wgSystem = m_wgPomo = m_wgCount = false;
    m_pomoWork = 25; m_pomoBreak = 5; m_pomoLong = 15; m_pomoRounds = 4;
    m_countLabel.clear(); m_countTo.clear();
    m_wgOrder = widgetorder::all();
    m_wgLayout = QStringLiteral("column");
    m_wgNote = m_wgTodo = false; m_todoShowDone = true; m_noteColor = QStringLiteral("yellow");
    m_wgWorld = m_wgShifts = m_wgTea = m_wgQuote = false;
    m_worldZones.clear(); m_shiftPattern.clear(); m_shiftStart.clear();
    m_shiftTimesList.clear(); m_shiftOverridesList.clear();
    m_teaList = {QStringLiteral("Green:3"), QStringLiteral("Black:4"), QStringLiteral("Herbal:6"), QStringLiteral("White:2")};
    m_quoteTitle = QStringLiteral("Quote of the day"); m_quoteSource = QStringLiteral("builtin");
    m_rules.clear();
    m_shortcuts.clear();
    m_kbApply = false; m_kbCaps = false; m_kbToggle.clear(); m_kbExtra.clear();
    m_kbLayouts = {QStringLiteral("us")}; m_kbVariants = {QString()};
    m_deskIcons = false; m_deskMode = QStringLiteral("grid"); m_deskSize = 64; m_deskFolder.clear();
    m_qtSync = true;
    m_foreign.clear();
    m_cfgTerminal.clear();
    m_polkitAgent = true;
    QFile f(m_path);
    if (f.open(QIODevice::ReadOnly | QIODevice::Text)) {
        const QString text = QString::fromUtf8(f.readAll());
        m_foreign = foreignSections(text);
        const auto doc = minitoml::parse(text);
        const auto root = doc.value(QString());
        const QString t = root.value(QStringLiteral("theme")).toString();
        if (!t.isEmpty()) m_theme = t;
        const QString lang = wavei18n::normalize(root.value(QStringLiteral("language")).toString());
        if (!lang.isEmpty()) m_language = lang;
        const auto wp = doc.value(QStringLiteral("wallpaper"));
        m_wpPath = wp.value(QStringLiteral("path")).toString();
        m_wpMode = wp.value(QStringLiteral("mode"), QStringLiteral("fill")).toString();
        m_wpSource = wp.value(QStringLiteral("source"), QStringLiteral("image")).toString() == u"folder"
                         ? QStringLiteral("folder") : QStringLiteral("image");
        m_wpFolders = wp.value(QStringLiteral("folders")).toStringList();
        m_wpFoldersOff = wp.value(QStringLiteral("folders_off")).toStringList();
        m_wpCategory = wp.value(QStringLiteral("category")).toString();
        m_wpOrder = wp.value(QStringLiteral("order"), QStringLiteral("random")).toString() == u"sequential"
                        ? QStringLiteral("sequential") : QStringLiteral("random");
        m_wpInterval = std::clamp(static_cast<int>(wp.value(QStringLiteral("interval"), 0.0).toDouble()), 0, 10080);
        m_wpPerMonitor = wp.value(QStringLiteral("per_monitor"), false).toBool();
        m_wpColor = wp.value(QStringLiteral("color"), QStringLiteral("#000000")).toString();
        {
            const auto sc = doc.value(QStringLiteral("screen"));
            auto mins = [&](const char* k, int def) {
                return std::clamp(static_cast<int>(sc.value(QLatin1String(k), double(def)).toDouble()), 0, 1080);
            };
            m_scrBlank = mins("blank_after", 10);
            m_scrLock = mins("lock_after", 0);
            m_scrSaver = mins("saver_after", 0);
            m_scrSaverCmd = sc.value(QStringLiteral("saver_command")).toString();
            m_scrInhibitFs = sc.value(QStringLiteral("inhibit_fullscreen"), true).toBool();
            m_scrBlankOnLock = sc.value(QStringLiteral("blank_on_lock"), false).toBool();
        }
        const auto font = doc.value(QStringLiteral("font"));
        m_font = font.value(QStringLiteral("family")).toString();
        m_fontSize = font.value(QStringLiteral("size"), 0.0).toDouble();
        m_fontRender = font.value(QStringLiteral("render"), false).toBool();
        m_fontAa = font.value(QStringLiteral("antialias"), true).toBool();
        m_fontHinting = font.value(QStringLiteral("hinting"), QStringLiteral("slight")).toString();
        m_fontSubpixel = font.value(QStringLiteral("subpixel"), QStringLiteral("rgb")).toString();
        m_fontLcd = font.value(QStringLiteral("lcd_filter"), QStringLiteral("default")).toString();
        m_fontDpi = qBound(0, static_cast<int>(font.value(QStringLiteral("dpi"), 0.0).toDouble()), 480);
        m_iconTheme = doc.value(QStringLiteral("icons")).value(QStringLiteral("theme")).toString();
        applyWorkspaces(doc.value(QStringLiteral("workspaces")));
        const auto win = doc.value(QStringLiteral("windows"));
        setIntQuiet(m_titlebarH, win.value(QStringLiteral("titlebar_height"), 0.0).toDouble(), 0, 20, 64);
        setIntQuiet(m_borderW, win.value(QStringLiteral("border_width"), -1.0).toDouble(), -1, 0, 8);
        m_swPreviews = win.value(QStringLiteral("switcher_previews"), true).toBool();
        m_swAll = win.value(QStringLiteral("switcher_all_workspaces"), false).toBool();
        m_swGroup = win.value(QStringLiteral("switcher_group_apps"), false).toBool();
        m_animations = win.value(QStringLiteral("animations"), true).toBool();
        m_osd = win.value(QStringLiteral("osd"), true).toBool();
        m_argbFrames = win.value(QStringLiteral("argb_frames"), true).toBool();
        m_focusStealing = win.value(QStringLiteral("focus_stealing_prevention"), true).toBool();
        const auto tk = doc.value(QStringLiteral("toolkit"));
        m_qtTheme = tk.value(QStringLiteral("qt_platform_theme")).toString();
        m_xsettings = tk.value(QStringLiteral("xsettings"), true).toBool();
        m_qtSync = tk.value(QStringLiteral("qt_sync"), true).toBool();
        const auto beh = doc.value(QStringLiteral("behavior"));
        m_focusFollows = beh.value(QStringLiteral("focus_follows_mouse"), m_focusFollows).toBool();
        m_clickFocus = beh.value(QStringLiteral("click_to_focus"), m_clickFocus).toBool();
        m_snapDrag = beh.value(QStringLiteral("snap_on_drag"), m_snapDrag).toBool();
        m_rootMenu = beh.value(QStringLiteral("root_menu"), m_rootMenu).toBool();
        const auto mouse = doc.value(QStringLiteral("mouse"));
        m_mouseApply = mouse.value(QStringLiteral("apply"), false).toBool();
        m_speed = mouse.value(QStringLiteral("speed"), 0.0).toDouble();
        m_natural = mouse.value(QStringLiteral("natural_scroll"), false).toBool();
        m_left = mouse.value(QStringLiteral("left_handed"), false).toBool();
        m_tap = mouse.value(QStringLiteral("tap_to_click"), true).toBool();
        const auto cur = doc.value(QStringLiteral("cursor"));
        m_cursor = cur.value(QStringLiteral("theme")).toString();
        m_cursorSize = static_cast<int>(cur.value(QStringLiteral("size"), 0.0).toDouble());

        m_autostart = doc.value(QStringLiteral("autostart")).value(QStringLiteral("apps")).toStringList();
        m_menuItems = doc.value(QStringLiteral("menu")).value(QStringLiteral("items")).toStringList();
        const auto shot = doc.value(QStringLiteral("screenshot"));
        m_shotDir = shot.value(QStringLiteral("dir")).toString();
        m_shotDelay = qBound(0, static_cast<int>(shot.value(QStringLiteral("delay"), 0.0).toDouble()), 60);
        m_shotCopy = shot.value(QStringLiteral("copy"), false).toBool();
        m_shotNotify = shot.value(QStringLiteral("notify"), true).toBool();
        m_shotFps = qBound(5, static_cast<int>(shot.value(QStringLiteral("fps"), 30.0).toDouble()), 60);
        const auto nt = doc.value(QStringLiteral("notifications"));
        m_notifyEnabled = nt.value(QStringLiteral("enabled"), true).toBool();
        m_notifyDnd = nt.value(QStringLiteral("dnd"), false).toBool();
        m_notifyPosition = QStringLiteral("bottom-right");
        setNotifyPosition(nt.value(QStringLiteral("position"), m_notifyPosition).toString());
        m_notifyTimeout = qBound(0, static_cast<int>(nt.value(QStringLiteral("timeout"), 6.0).toDouble()), 120);
        m_notifyMax = qBound(1, static_cast<int>(nt.value(QStringLiteral("max_visible"), 5.0).toDouble()), 10);
        const auto we = doc.value(QStringLiteral("weather"));
        m_wSource = we.value(QStringLiteral("source"), QStringLiteral("wavepanel")).toString() == u"own" ? QStringLiteral("own") : QStringLiteral("wavepanel");
        m_wCity = we.value(QStringLiteral("city")).toString().trimmed();
        m_wUnits = we.value(QStringLiteral("units"), QStringLiteral("c")).toString().toLower() == u"f" ? QStringLiteral("f") : QStringLiteral("c");
        m_wLat = we.contains(QStringLiteral("latitude")) ? we.value(QStringLiteral("latitude")) : QVariant();
        m_wLon = we.contains(QStringLiteral("longitude")) ? we.value(QStringLiteral("longitude")) : QVariant();
        m_wRunner = we.value(QStringLiteral("runner"), true).toBool();
        const auto wg = doc.value(QStringLiteral("widgets"));
        m_wgClock = wg.value(QStringLiteral("clock"), false).toBool();
        m_wgWeather = wg.value(QStringLiteral("weather"), false).toBool();
        m_wgSystem = wg.value(QStringLiteral("system"), false).toBool();
        m_wgPomo = wg.value(QStringLiteral("pomodoro"), false).toBool();
        m_wgCount = wg.value(QStringLiteral("countdown"), false).toBool();
        auto num = [&](const char* k, int def, int hi) {
            return std::clamp(static_cast<int>(wg.value(QLatin1String(k), double(def)).toDouble()), 1, hi);
        };
        m_pomoWork = num("pomodoro_work", 25, 180);
        m_pomoBreak = num("pomodoro_break", 5, 180);
        m_pomoLong = num("pomodoro_long_break", 15, 180);
        m_pomoRounds = num("pomodoro_rounds", 4, 12);
        m_countLabel = wg.value(QStringLiteral("countdown_label")).toString();
        m_countTo = wg.value(QStringLiteral("countdown_to")).toString();
        m_wgOrder = widgetorder::normalize(wg.value(QStringLiteral("order")));
        m_wgLayout = wg.value(QStringLiteral("layout")).toString() == u"free" ? QStringLiteral("free") : QStringLiteral("column");
        m_wgNote = wg.value(QStringLiteral("note"), false).toBool();
        setNoteColor(wg.value(QStringLiteral("note_color"), QStringLiteral("yellow")).toString().trimmed().toLower());
        m_wgTodo = wg.value(QStringLiteral("todo"), false).toBool();
        m_todoShowDone = wg.value(QStringLiteral("todo_show_done"), true).toBool();
        m_wgWorld = wg.value(QStringLiteral("world_clock"), false).toBool();
        for (const QString& z : wg.value(QStringLiteral("world_zones")).toStringList())
            if (!z.trimmed().isEmpty() && !m_worldZones.contains(z.trimmed())) m_worldZones << z.trimmed();
        m_wgShifts = wg.value(QStringLiteral("shifts"), false).toBool();
        m_shiftPattern = wg.value(QStringLiteral("shift_pattern")).toString().trimmed();
        m_shiftStart = wg.value(QStringLiteral("shift_start")).toString().trimmed();
        m_shiftTimesList = wg.value(QStringLiteral("shift_times")).toStringList();
        m_shiftOverridesList = shifts::formatOverrides(shifts::parseOverrides(wg.value(QStringLiteral("shift_overrides")).toStringList()));
        m_wgTea = wg.value(QStringLiteral("tea"), false).toBool();
        if (wg.contains(QStringLiteral("tea_presets"))) m_teaList = wg.value(QStringLiteral("tea_presets")).toStringList();
        m_wgQuote = wg.value(QStringLiteral("quote"), false).toBool();
        const QString qt = wg.value(QStringLiteral("quote_title")).toString().trimmed();
        m_quoteTitle = qt.isEmpty() ? QStringLiteral("Quote of the day") : qt;
        m_quoteSource = wg.value(QStringLiteral("quote_source")).toString() == u"file" ? QStringLiteral("file") : QStringLiteral("builtin");
        m_wgPos = QStringLiteral("top-right");
        setWidgetPosition(wg.value(QStringLiteral("position"), m_wgPos).toString());

        for (const auto& t : minitoml::arrayTables(doc, QStringLiteral("rules"))) {
            QVariantMap in;
            in.insert(QStringLiteral("cls"), t.value(QStringLiteral("class")));
            in.insert(QStringLiteral("title"), t.value(QStringLiteral("title")));
            in.insert(QStringLiteral("workspace"), t.value(QStringLiteral("workspace"), 0.0));
            in.insert(QStringLiteral("width"), t.value(QStringLiteral("width"), 0.0));
            in.insert(QStringLiteral("height"), t.value(QStringLiteral("height"), 0.0));
            for (const char* k : {"above", "sticky", "titlebar", "maximized"})
                in.insert(QString::fromLatin1(k), t.contains(QString::fromLatin1(k)) ? (t.value(QString::fromLatin1(k)).toBool() ? 1 : 2) : 0);
            in.insert(QStringLiteral("skipTaskbar"), t.contains(QStringLiteral("skip_taskbar")) ? (t.value(QStringLiteral("skip_taskbar")).toBool() ? 1 : 2) : 0);
            const QVariantMap r = normalizeRule(in);
            if (!r.isEmpty()) m_rules << r;
        }

        const auto sc = doc.value(QStringLiteral("shortcuts"));
        for (auto it = sc.begin(); it != sc.end(); ++it) {
            const QString v = it.value().toString().trimmed();
            if (!it.key().trimmed().isEmpty() && !v.isEmpty()) m_shortcuts.insert(shortcuts::canonicalCombo(it.key()), v);
        }

        const auto kb = doc.value(QStringLiteral("keyboard"));
        m_kbApply = kb.value(QStringLiteral("apply"), false).toBool();
        const QString layouts = kb.value(QStringLiteral("layouts"), QStringLiteral("us")).toString();
        m_kbLayouts = layouts.split(u',', Qt::SkipEmptyParts);
        for (QString& l : m_kbLayouts) l = l.trimmed();
        if (m_kbLayouts.isEmpty()) m_kbLayouts = {QStringLiteral("us")};
        m_kbVariants = kb.value(QStringLiteral("variants")).toString().split(u',');
        while (m_kbVariants.size() < m_kbLayouts.size()) m_kbVariants << QString();
        while (m_kbVariants.size() > m_kbLayouts.size()) m_kbVariants.removeLast();
        for (QString& v : m_kbVariants) v = v.trimmed();
        for (const QString& raw : kb.value(QStringLiteral("options")).toString().split(u',', Qt::SkipEmptyParts)) {
            const QString o = raw.trimmed();
            if (o.startsWith(QLatin1String("grp:")) && m_kbToggle.isEmpty()) m_kbToggle = o;
            else if (o == QLatin1String("caps:escape")) m_kbCaps = true;
            else m_kbExtra << o;
        }

        const auto desk = doc.value(QStringLiteral("desktop"));
        m_deskIcons = desk.value(QStringLiteral("icons"), false).toBool();
        m_deskMode = desk.value(QStringLiteral("mode"), QStringLiteral("grid")).toString();
        if (m_deskMode != QLatin1String("free")) m_deskMode = QStringLiteral("grid");
        m_deskSize = qBound(32, static_cast<int>(desk.value(QStringLiteral("size"), 64.0).toDouble()), 128);
        m_deskFolder = desk.value(QStringLiteral("folder")).toString();
        m_cfgTerminal = doc.value(QStringLiteral("apps")).value(QStringLiteral("terminal")).toString();
        m_polkitAgent = doc.value(QStringLiteral("polkit")).value(QStringLiteral("enabled"), true).toBool();
    }
    loadDefaultApps();
    m_dirty = false;
    emit changed();
    // „Vrati“ posle probe drugog jezika: i prozor postavki se vraća na sačuvani jezik
    if (m_language != langBefore) emit languagePreview(m_language == u"auto" ? systemLanguage() : wavei18n::resolve(m_language));
}

// ── Podrazumevani programi ───────────────────────────────────────────────────

void Backend::loadDefaultApps() {
    QStringList texts;
    for (const QString& path : defaultapps::mimeappsFiles())
        if (QFile f(path); f.open(QIODevice::ReadOnly | QIODevice::Text)) texts << QString::fromUtf8(f.readAll());
    QStringList ids;
    for (const DesktopEntry& e : m_entries) ids << e.id;
    m_appChoice.clear();
    for (const defaultapps::Category& c : defaultapps::categories()) {
        QString id;
        if (c.terminal) {
            id = m_cfgTerminal;
            if (id.isEmpty()) {
                QFile f(defaultapps::configHome() + QStringLiteral("/xdg-terminals.list"));
                if (f.open(QIODevice::ReadOnly | QIODevice::Text)) id = defaultapps::firstTerminal(QString::fromUtf8(f.readAll()));
            }
        } else {
            id = defaultapps::current(c, texts, ids);
        }
        m_appChoice.insert(c.key, id);
    }
    m_appLoaded = m_appChoice;
}

QVariantList Backend::defaultApps() const {
    auto entry = [](const DesktopEntry& e) {
        return QVariantMap{{QStringLiteral("id"), e.id}, {QStringLiteral("name"), e.name}, {QStringLiteral("icon"), e.icon}};
    };
    QVariantList out;
    for (const defaultapps::Category& c : defaultapps::categories()) {
        QVariantList cands;
        const QString cur = m_appChoice.value(c.key);
        bool curListed = cur.isEmpty();
        for (const DesktopEntry& e : defaultapps::candidates(c, m_entries)) {
            cands << entry(e);
            curListed = curListed || e.id == cur;
        }
        if (!curListed)                      // izabran program koji ne prijavljuje tu vrstu (ili ručno upisan)
            cands.prepend(QVariantMap{{QStringLiteral("id"), cur}, {QStringLiteral("name"), cur}, {QStringLiteral("icon"), QString()}});
        out << QVariantMap{{QStringLiteral("key"), c.key}, {QStringLiteral("label"), c.label}, {QStringLiteral("icon"), c.icon},
                           {QStringLiteral("current"), cur}, {QStringLiteral("candidates"), cands}};
    }
    return out;
}

void Backend::setDefaultApp(const QString& key, const QString& id) {
    if (!defaultapps::find(key) || m_appChoice.value(key) == id) return;
    m_appChoice.insert(key, id);
    if (key == QLatin1String("terminal")) m_cfgTerminal = id;
    m_dirty = true;
    emit changed();
}

// mimeapps.list i xdg-terminals.list se pišu samo za vrste koje su stvarno promenjene.
bool Backend::saveDefaultApps() {
    QMap<QString, QString> choices;
    bool terminalChanged = false;
    for (const defaultapps::Category& c : defaultapps::categories()) {
        const QString id = m_appChoice.value(c.key);
        if (id.isEmpty() || id == m_appLoaded.value(c.key)) continue;
        if (c.terminal) { terminalChanged = true; continue; }
        DesktopEntry app;
        for (const DesktopEntry& e : m_entries) if (e.id == id) { app = e; break; }
        for (const QString& mime : defaultapps::typesToSet(c, app)) choices.insert(mime, id);
    }
    auto rewrite = [this](const QString& path, const std::function<QString(const QString&)>& change) {
        QString original;
        if (QFile f(path); f.open(QIODevice::ReadOnly | QIODevice::Text)) original = QString::fromUtf8(f.readAll());
        QDir().mkpath(QFileInfo(path).absolutePath());
        QSaveFile out(path);
        if (!out.open(QIODevice::WriteOnly | QIODevice::Text) || out.write(change(original).toUtf8()) < 0 || !out.commit()) {
            setStatus(tr("Save failed: %1").arg(path));
            return false;
        }
        return true;
    };
    const QString home = defaultapps::configHome();
    if (!choices.isEmpty() && !rewrite(home + QStringLiteral("/mimeapps.list"),
                                       [&](const QString& t) { return defaultapps::mergeMimeapps(t, choices); }))
        return false;
    if (terminalChanged && !rewrite(home + QStringLiteral("/xdg-terminals.list"),
                                    [&](const QString& t) { return defaultapps::withTerminal(t, m_appChoice.value(QStringLiteral("terminal"))); }))
        return false;
    m_appLoaded = m_appChoice;
    return true;
}

QString Backend::toToml() const {
    auto b = [](bool v) { return v ? QStringLiteral("true") : QStringLiteral("false"); };
    QString s;
    s += QStringLiteral("# Written by wavewm-settings. Manual edits are fine; the WM reads them on reload.\n");
    if (!m_theme.isEmpty()) s += QStringLiteral("theme = %1\n").arg(minitoml::quote(m_theme));
    if (m_language != u"auto") s += QStringLiteral("language = %1\n").arg(minitoml::quote(m_language));
    s += QStringLiteral("\n[wallpaper]\npath = %1\nmode = %2\nsource = %3\nfolders = %4\ncategory = %5\norder = %6\n")
             .arg(minitoml::quote(m_wpPath), minitoml::quote(m_wpMode), minitoml::quote(m_wpSource),
                  minitoml::quoteList(m_wpFolders), minitoml::quote(m_wpCategory), minitoml::quote(m_wpOrder));
    s += QStringLiteral("interval = %1\nper_monitor = %2\ncolor = %3\nfolders_off = %4\n")
             .arg(m_wpInterval).arg(b(m_wpPerMonitor), minitoml::quote(m_wpColor), minitoml::quoteList(m_wpFoldersOff));
    s += QStringLiteral("\n[screen]\nblank_after = %1\nlock_after = %2\nsaver_command = %3\nsaver_after = %4\n"
                        "inhibit_fullscreen = %5\nblank_on_lock = %6\n")
             .arg(m_scrBlank).arg(m_scrLock).arg(minitoml::quote(m_scrSaverCmd)).arg(m_scrSaver)
             .arg(b(m_scrInhibitFs), b(m_scrBlankOnLock));
    s += QStringLiteral("\n[font]\nfamily = %1\nsize = %2\nrender = %3\nantialias = %4\nhinting = %5\nsubpixel = %6\nlcd_filter = %7\ndpi = %8\n")
             .arg(minitoml::quote(m_font), QString::number(m_fontSize, 'f', 1), b(m_fontRender), b(m_fontAa),
                  minitoml::quote(m_fontHinting), minitoml::quote(m_fontSubpixel), minitoml::quote(m_fontLcd))
             .arg(m_fontDpi);
    s += QStringLiteral("\n[workspaces]\ncount = %1\nnames = %2\n").arg(m_wsNames.size()).arg(minitoml::quoteList(m_wsNames));
    s += QStringLiteral("\n[windows]\ntitlebar_height = %1\n").arg(m_titlebarH);
    if (m_borderW >= 0) s += QStringLiteral("border_width = %1\n").arg(m_borderW);
    s += QStringLiteral("switcher_previews = %1\nswitcher_all_workspaces = %2\nswitcher_group_apps = %3\nanimations = %4\nosd = %5\nfocus_stealing_prevention = %6\nargb_frames = %7\n")
             .arg(b(m_swPreviews), b(m_swAll), b(m_swGroup), b(m_animations), b(m_osd), b(m_focusStealing)).arg(b(m_argbFrames));
    s += QStringLiteral("\n[toolkit]\nqt_platform_theme = %1\nxsettings = %2\n").arg(minitoml::quote(m_qtTheme), b(m_xsettings));
    if (!m_qtSync) s += QStringLiteral("qt_sync = false\n");          // samo ručno; stranica ga ne mijenja
    s += QStringLiteral("\n[icons]\ntheme = %1\n").arg(minitoml::quote(m_iconTheme));
    s += QStringLiteral("\n[behavior]\nfocus_follows_mouse = %1\nclick_to_focus = %2\nsnap_on_drag = %3\nroot_menu = %4\n")
             .arg(b(m_focusFollows), b(m_clickFocus), b(m_snapDrag), b(m_rootMenu));
    s += QStringLiteral("\n[mouse]\napply = %1\nspeed = %2\nnatural_scroll = %3\nleft_handed = %4\ntap_to_click = %5\n")
             .arg(b(m_mouseApply), QString::number(m_speed, 'f', 2), b(m_natural), b(m_left), b(m_tap));
    s += QStringLiteral("\n[cursor]\ntheme = %1\nsize = %2\n").arg(minitoml::quote(m_cursor)).arg(m_cursorSize);
    s += QStringLiteral("\n[autostart]\napps = %1\n").arg(minitoml::quoteList(m_autostart));
    if (!m_menuItems.isEmpty()) s += QStringLiteral("\n[menu]\nitems = %1\n").arg(minitoml::quoteList(m_menuItems));
    s += QStringLiteral("\n[screenshot]\ndir = %1\ndelay = %2\ncopy = %3\nnotify = %4\nfps = %5\n")
             .arg(minitoml::quote(m_shotDir)).arg(m_shotDelay).arg(b(m_shotCopy), b(m_shotNotify)).arg(m_shotFps);
    s += QStringLiteral("\n[notifications]\nenabled = %1\nposition = %2\ntimeout = %3\nmax_visible = %4\ndnd = %5\n")
             .arg(b(m_notifyEnabled), minitoml::quote(m_notifyPosition)).arg(m_notifyTimeout).arg(m_notifyMax).arg(b(m_notifyDnd));
    s += QStringLiteral("\n[weather]\nsource = %1\ncity = %2\nunits = %3\nrunner = %4\n")
             .arg(minitoml::quote(m_wSource), minitoml::quote(m_wCity), minitoml::quote(m_wUnits), b(m_wRunner));
    if (m_wLat.isValid() && m_wLon.isValid())
        s += QStringLiteral("latitude = %1\nlongitude = %2\n").arg(m_wLat.toDouble(), 0, 'f', 4).arg(m_wLon.toDouble(), 0, 'f', 4);
    s += QStringLiteral("\n[widgets]\nclock = %1\nweather = %2\nposition = %3\n")
             .arg(b(m_wgClock), b(m_wgWeather), minitoml::quote(m_wgPos));
    s += QStringLiteral("system = %1\npomodoro = %2\npomodoro_work = %3\npomodoro_break = %4\npomodoro_long_break = %5\n"
                        "pomodoro_rounds = %6\ncountdown = %7\ncountdown_label = %8\ncountdown_to = %9\n")
             .arg(b(m_wgSystem), b(m_wgPomo)).arg(m_pomoWork).arg(m_pomoBreak).arg(m_pomoLong).arg(m_pomoRounds)
             .arg(b(m_wgCount), minitoml::quote(m_countLabel), minitoml::quote(m_countTo));
    s += QStringLiteral("note = %1\nnote_color = %2\ntodo = %3\ntodo_show_done = %4\n")
             .arg(b(m_wgNote), minitoml::quote(m_noteColor), b(m_wgTodo), b(m_todoShowDone));
    s += QStringLiteral("world_clock = %1\nworld_zones = %2\nshifts = %3\nshift_pattern = %4\nshift_start = %5\n")
             .arg(b(m_wgWorld), minitoml::quoteList(m_worldZones), b(m_wgShifts), minitoml::quote(m_shiftPattern),
                  minitoml::quote(m_shiftStart));
    {
        // izmene starije od 60 dana se više ne čuvaju
        QMap<QDate, QString> ov = shifts::parseOverrides(m_shiftOverridesList);
        const QDate cut = QDate::currentDate().addDays(-60);
        for (auto it = ov.begin(); it != ov.end();) it = it.key() < cut ? ov.erase(it) : std::next(it);
        s += QStringLiteral("shift_times = %1\nshift_overrides = %2\n")
                 .arg(minitoml::quoteList(m_shiftTimesList), minitoml::quoteList(shifts::formatOverrides(ov)));
    }
    s += QStringLiteral("tea = %1\ntea_presets = %2\nquote = %3\nquote_title = %4\nquote_source = %5\n")
             .arg(b(m_wgTea), minitoml::quoteList(m_teaList), b(m_wgQuote), minitoml::quote(m_quoteTitle),
                  minitoml::quote(m_quoteSource));
    s += QStringLiteral("layout = %1\n").arg(minitoml::quote(m_wgLayout));
    s += QStringLiteral("order = %1\n").arg(minitoml::quoteList(m_wgOrder));
    if (!m_cfgTerminal.isEmpty()) s += QStringLiteral("\n[apps]\nterminal = %1\n").arg(minitoml::quote(m_cfgTerminal));
    s += QStringLiteral("\n[polkit]\nenabled = %1\n").arg(b(m_polkitAgent));
    for (const QVariant& rv : m_rules) {
        const QVariantMap r = rv.toMap();
        s += QStringLiteral("\n[[rules]]\n");
        if (!r.value(QStringLiteral("cls")).toString().isEmpty()) s += QStringLiteral("class = %1\n").arg(minitoml::quote(r.value(QStringLiteral("cls")).toString()));
        if (!r.value(QStringLiteral("title")).toString().isEmpty()) s += QStringLiteral("title = %1\n").arg(minitoml::quote(r.value(QStringLiteral("title")).toString()));
        if (r.value(QStringLiteral("workspace")).toInt() > 0) s += QStringLiteral("workspace = %1\n").arg(r.value(QStringLiteral("workspace")).toInt());
        if (r.value(QStringLiteral("width")).toInt() > 0 && r.value(QStringLiteral("height")).toInt() > 0)
            s += QStringLiteral("width = %1\nheight = %2\n").arg(r.value(QStringLiteral("width")).toInt()).arg(r.value(QStringLiteral("height")).toInt());
        const struct { const char* key; const char* toml; } tri[] = {
            {"above", "above"}, {"sticky", "sticky"}, {"titlebar", "titlebar"}, {"maximized", "maximized"}, {"skipTaskbar", "skip_taskbar"}};
        for (const auto& t : tri) {
            const int v = r.value(QString::fromLatin1(t.key)).toInt();
            if (v == 1 || v == 2) s += QStringLiteral("%1 = %2\n").arg(QString::fromLatin1(t.toml), b(v == 1));
        }
    }
    s += QStringLiteral("\n[shortcuts]\n");
    for (auto it = m_shortcuts.begin(); it != m_shortcuts.end(); ++it)
        s += QStringLiteral("%1 = %2\n").arg(minitoml::quote(it.key()), minitoml::quote(it.value()));
    s += QStringLiteral("\n[keyboard]\napply = %1\nlayouts = %2\nvariants = %3\noptions = %4\n")
             .arg(b(m_kbApply), minitoml::quote(xkbLayouts()), minitoml::quote(xkbVariants()), minitoml::quote(xkbOptions()));
    s += QStringLiteral("\n[desktop]\nicons = %1\nmode = %2\nsize = %3\nfolder = %4\n")
             .arg(b(m_deskIcons), minitoml::quote(m_deskMode)).arg(m_deskSize).arg(minitoml::quote(m_deskFolder));
    // odeljci koje stranice ne poznaju (ručno dopisani ili iz novije verzije WM-a) ostaju netaknuti
    for (const QString& block : m_foreign) s += QLatin1Char('\n') + block;
    return s;
}

void Backend::setStatus(const QString& s) {
    m_status = s;
    emit statusChanged();
}

bool Backend::save() {
    if (!QDir().mkpath(QFileInfo(m_path).absolutePath())) {
        setStatus(tr("Cannot create the folder for %1").arg(m_path));
        return false;
    }
    // Postojeći fajl se ne piše iznova nego se u njega upisuju vrijednosti: ručni komentari,
    // formatiranje i ključevi koje stranice ne poznaju ostaju (AUDIT R10).
    QString original;
    if (QFile old(m_path); old.open(QIODevice::ReadOnly | QIODevice::Text)) original = QString::fromUtf8(old.readAll());
    const QString text = minitoml::merge(original, toToml(), ownership());
    QSaveFile f(m_path);
    if (!f.open(QIODevice::WriteOnly | QIODevice::Text) || f.write(text.toUtf8()) < 0 || !f.commit()) {
        setStatus(tr("Save failed: %1").arg(f.errorString()));
        return false;
    }
    if (!saveDefaultApps()) return false;
    m_dirty = false;
    emit changed();
    setStatus(tr("Saved to %1").arg(m_path));
    return true;
}

bool Backend::apply() {
    if (!save()) return false;
    // WM prati promjenu svojstva _WAVEWM_RELOAD na root prozoru; vrijednost je trenutno vrijeme
    // da se svojstvo uvijek stvarno promijeni.
    QProcess p;
    p.start(QStringLiteral("xprop"),
            {QStringLiteral("-root"), QStringLiteral("-f"), QStringLiteral("_WAVEWM_RELOAD"), QStringLiteral("32c"),
             QStringLiteral("-set"), QStringLiteral("_WAVEWM_RELOAD"),
             QString::number(QDateTime::currentSecsSinceEpoch() % 2000000000)});
    if (!p.waitForFinished(3000) || p.exitCode() != 0) {
        setStatus(tr("Saved, but the window manager was not notified (needs xprop and a running WaveWM). Restart the WM or press the reload shortcut."));
        return false;
    }
    // slika izabrana u galeriji („Iz foldera“): posle reload-a, da WM već ima nove foldere/kategoriju
    if (m_wpSource == u"folder" && !m_wpPick.isEmpty()) {
        const QString pick = std::exchange(m_wpPick, QString());
        const QString bin = wavewmBin();
        if (!bin.isEmpty())
            QTimer::singleShot(300, this, [bin, pick] {
                QProcess::startDetached(bin, {QStringLiteral("--wallpaper"), QStringLiteral("set"), pick});
            });
        emit changed();
    }
    setStatus(tr("Applied"));
    return true;
}

void Backend::revert() {
    load();
    setStatus(tr("Reverted to the saved state"));
}

QString Backend::localPath(const QString& url) const {
    const QUrl u(url);
    return u.isLocalFile() ? u.toLocalFile() : url;
}

// ── autostart ────────────────────────────────────────────────────────────────

void Backend::loadExtras() {
    m_configAutostart.clear();
    m_cfgKeybinds.clear();
    m_cfgHasKeybinds = false;
    QFile f(m_configPath);
    if (f.open(QIODevice::ReadOnly | QIODevice::Text)) {
        const auto doc = minitoml::parse(QString::fromUtf8(f.readAll()));
        m_configAutostart = doc.value(QStringLiteral("autostart")).value(QStringLiteral("apps")).toStringList();
        m_cfgKeybinds.clear();
        const auto kb = doc.value(QStringLiteral("keybinds"));
        for (auto it = kb.begin(); it != kb.end(); ++it) m_cfgKeybinds.insert(shortcuts::canonicalCombo(it.key()), it.value().toString().trimmed());
        m_cfgHasKeybinds = !m_cfgKeybinds.isEmpty();
    }
    loadXkbLists();
    emit extrasChanged();
}

void Backend::setExtraPaths(const QString& configToml, const QString& xkbLst) {
    m_configPath = configToml;
    m_xkbLst = xkbLst;
    loadExtras();
    load();      // početne vrijednosti ponašanja dolaze iz config.toml, pa se čitaju ponovo s novom putanjom
}

bool Backend::addAutostart(const QString& command) {
    const QString c = command.trimmed();
    if (c.isEmpty() || m_autostart.contains(c) || m_configAutostart.contains(c)) return false;
    m_autostart << c;
    m_dirty = true;
    emit changed();
    return true;
}

void Backend::removeAutostart(int index) {
    if (index < 0 || index >= m_autostart.size()) return;
    m_autostart.removeAt(index);
    m_dirty = true;
    emit changed();
}

// ── meni desnog klika ────────────────────────────────────────────────────────

QVariantList Backend::menuItems() const {
    const QStringList src = m_menuItems.isEmpty() ? menudefaults::entries() : m_menuItems;
    QVariantList out;
    for (const QString& line : src) {
        const QString t = line.trimmed();
        if (t == QLatin1String("-")) {
            out.push_back(QVariantMap{{QStringLiteral("label"), QString()}, {QStringLiteral("command"), QString()}, {QStringLiteral("separator"), true}});
            continue;
        }
        if (t == QLatin1String("@kategorije") || t == QLatin1String("@programi")) {
            out.push_back(QVariantMap{{QStringLiteral("label"), t == QLatin1String("@programi")
                                           ? tr("“Applications” submenu with categories")
                                           : tr("Application categories (Graphics, Internet, Office…)")},
                                      {QStringLiteral("command"), tr("automatic, from installed applications")},
                                      {QStringLiteral("separator"), false}, {QStringLiteral("special"), t.mid(1)}});
            continue;
        }
        const int bar = t.indexOf(u'|');
        // ugrađeni nazivi su engleski i prevode se za prikaz (upisuje se izvorni tekst)
        out.push_back(QVariantMap{{QStringLiteral("label"), wtr((bar > 0 ? t.left(bar).trimmed() : t).toUtf8().constData())},
                                  {QStringLiteral("command"), bar > 0 ? t.mid(bar + 1).trimmed() : QString()},
                                  {QStringLiteral("separator"), false}});
    }
    return out;
}

bool Backend::addMenuItem(const QString& label, const QString& command) {
    const QString l = label.trimmed(), c = command.trimmed();
    if (l.isEmpty() || c.isEmpty() || l.contains(u'|')) return false;
    if (m_menuItems.isEmpty()) m_menuItems = menudefaults::entries();
    m_menuItems << l + QLatin1Char('|') + c;
    m_dirty = true;
    emit changed();
    return true;
}

void Backend::addMenuSeparator() {
    if (m_menuItems.isEmpty()) m_menuItems = menudefaults::entries();
    if (!m_menuItems.isEmpty() && m_menuItems.last() != QLatin1String("-")) m_menuItems << QStringLiteral("-");
    m_dirty = true;
    emit changed();
}

void Backend::removeMenuItem(int index) {
    if (m_menuItems.isEmpty()) m_menuItems = menudefaults::entries();
    if (index < 0 || index >= m_menuItems.size()) return;
    m_menuItems.removeAt(index);
    // prazan meni bi se vratio na podrazumijevani; ostavi bar jednu stavku ako je korisnik sve obrisao
    if (m_menuItems.isEmpty()) m_menuItems = QStringList{QStringLiteral("Postavke|wavewm-settings")};
    m_dirty = true;
    emit changed();
}

void Backend::moveMenuItem(int index, int delta) {
    if (m_menuItems.isEmpty()) m_menuItems = menudefaults::entries();
    const int to = index + delta;
    if (index < 0 || index >= m_menuItems.size() || to < 0 || to >= m_menuItems.size()) return;
    m_menuItems.move(index, to);
    m_dirty = true;
    emit changed();
}

bool Backend::updateMenuItem(int index, const QString& label, const QString& command) {
    const QString l = label.trimmed(), c = command.trimmed();
    if (l.isEmpty() || c.isEmpty() || l.contains(u'|')) return false;
    if (m_menuItems.isEmpty()) m_menuItems = menudefaults::entries();
    if (index < 0 || index >= m_menuItems.size()) return false;
    const QString cur = m_menuItems[index].trimmed();
    if (cur == QLatin1String("-") || cur.startsWith(u'@')) return false;      // separator i automatske stavke se ne uređuju
    m_menuItems[index] = l + QLatin1Char('|') + c;
    m_dirty = true;
    emit changed();
    return true;
}

int Backend::menuStyle() const {
    if (m_menuItems.contains(QStringLiteral("@kategorije"))) return 1;
    if (m_menuItems.contains(QStringLiteral("@programi"))) return 2;
    return 0;
}

void Backend::setMenuStyle(int style) {
    if (style == menuStyle()) return;
    QStringList items = m_menuItems.isEmpty() ? menudefaults::entries() : m_menuItems;
    // ukloni automatske stavke i separator odmah iza njih
    for (int i = items.size() - 1; i >= 0; --i) {
        if (items[i].startsWith(u'@')) {
            if (i + 1 < items.size() && items[i + 1] == QLatin1String("-")) items.removeAt(i + 1);
            items.removeAt(i);
        }
    }
    if (style == 1 || style == 2) {
        items.prepend(QStringLiteral("-"));
        items.prepend(style == 1 ? QStringLiteral("@kategorije") : QStringLiteral("@programi"));
    }
    // jednostavan meni jednak podrazumijevanom = podrazumijevani (prati buduće izmjene)
    m_menuItems = (items == menudefaults::entries()) ? QStringList() : items;
    m_dirty = true;
    emit changed();
}

void Backend::customizeMenu() {
    if (!m_menuItems.isEmpty()) return;
    m_menuItems = menudefaults::entries();
    m_dirty = true;
    emit changed();
}

void Backend::resetMenu() {
    if (m_menuItems.isEmpty()) return;
    m_menuItems.clear();
    m_dirty = true;
    emit changed();
}

// ── pravila po aplikaciji ────────────────────────────────────────────────────

// Isti oblik pri učitavanju i iz QML-a: obrezani nizovi, granice, tri stanja 0..2.
// Prazna mapa = nevažeće pravilo (nema ni klase ni naslova).
QVariantMap Backend::normalizeRule(const QVariantMap& in) {
    QVariantMap r;
    const QString cls = in.value(QStringLiteral("cls")).toString().trimmed();
    const QString title = in.value(QStringLiteral("title")).toString().trimmed();
    if (cls.isEmpty() && title.isEmpty()) return r;
    r.insert(QStringLiteral("cls"), cls);
    r.insert(QStringLiteral("title"), title);
    r.insert(QStringLiteral("workspace"), qBound(0, in.value(QStringLiteral("workspace")).toInt(), kMaxWorkspaces));
    r.insert(QStringLiteral("width"), qBound(0, in.value(QStringLiteral("width")).toInt(), 16000));
    r.insert(QStringLiteral("height"), qBound(0, in.value(QStringLiteral("height")).toInt(), 16000));
    for (const char* k : {"above", "sticky", "titlebar", "maximized", "skipTaskbar"})
        r.insert(QString::fromLatin1(k), qBound(0, in.value(QString::fromLatin1(k)).toInt(), 2));
    return r;
}

bool Backend::addRule(const QVariantMap& rule) {
    const QVariantMap r = normalizeRule(rule);
    if (r.isEmpty()) return false;
    m_rules << r;
    m_dirty = true;
    emit changed();
    return true;
}

bool Backend::updateRule(int index, const QVariantMap& rule) {
    const QVariantMap r = normalizeRule(rule);
    if (r.isEmpty() || index < 0 || index >= m_rules.size()) return false;
    m_rules[index] = r;
    m_dirty = true;
    emit changed();
    return true;
}

void Backend::removeRule(int index) {
    if (index < 0 || index >= m_rules.size()) return;
    m_rules.removeAt(index);
    m_dirty = true;
    emit changed();
}

void Backend::moveRule(int index, int delta) {
    const int to = index + delta;
    if (index < 0 || index >= m_rules.size() || to < 0 || to >= m_rules.size() || delta == 0) return;
    m_rules.move(index, to);
    m_dirty = true;
    emit changed();
}

// ── tastatura ────────────────────────────────────────────────────────────────

void Backend::loadXkbLists() {
    m_layoutChoices.clear();
    m_variantChoices.clear();
    QFile f(m_xkbLst);
    QString section;
    if (f.open(QIODevice::ReadOnly | QIODevice::Text)) {
        for (const QString& raw : QString::fromUtf8(f.readAll()).split(u'\n')) {
            if (raw.startsWith(u'!')) { section = raw.mid(1).trimmed(); continue; }
            const QString line = raw.trimmed();
            if (line.isEmpty()) continue;
            const int sp = line.indexOf(QRegularExpression(QStringLiteral("\\s")));
            if (sp <= 0) continue;
            const QString code = line.left(sp);
            const QString rest = line.mid(sp).trimmed();
            if (section == QLatin1String("layout")) {
                m_layoutChoices.push_back(QVariantMap{{QStringLiteral("code"), code}, {QStringLiteral("name"), rest}});
            } else if (section == QLatin1String("variant")) {
                const int colon = rest.indexOf(u':');
                if (colon <= 0) continue;
                const QString layout = rest.left(colon).trimmed();
                m_variantChoices[layout].push_back(
                    QVariantMap{{QStringLiteral("code"), code}, {QStringLiteral("name"), rest.mid(colon + 1).trimmed()}});
            }
        }
    }
    if (m_layoutChoices.isEmpty()) {
        // rezerva kad xkeyboard-config lista nije na očekivanom mjestu
        const QList<QPair<QString, QString>> fallback = {
            {"us", "English (US)"}, {"gb", "English (UK)"}, {"rs", "Serbian"}, {"hr", "Croatian"},
            {"ba", "Bosnian"}, {"si", "Slovenian"}, {"de", "German"}, {"fr", "French"},
            {"es", "Spanish"}, {"it", "Italian"}, {"ru", "Russian"}};
        for (const auto& p : fallback)
            m_layoutChoices.push_back(QVariantMap{{QStringLiteral("code"), p.first}, {QStringLiteral("name"), p.second}});
        m_variantChoices[QStringLiteral("rs")] = {QVariantMap{{QStringLiteral("code"), QStringLiteral("latin")},
                                                              {QStringLiteral("name"), QStringLiteral("Serbian (Latin)")}}};
    }
}

QVariantList Backend::toggleChoices() const {
    auto e = [](const QString& code, const QString& name) {
        return QVariantMap{{QStringLiteral("code"), code}, {QStringLiteral("name"), name}};
    };
    return {e(QString(), tr("No shortcut")),
            e(QStringLiteral("grp:alt_shift_toggle"), QStringLiteral("Alt + Shift")),
            e(QStringLiteral("grp:ctrl_shift_toggle"), QStringLiteral("Ctrl + Shift")),
            e(QStringLiteral("grp:win_space_toggle"), QStringLiteral("Super + Space")),
            e(QStringLiteral("grp:alt_space_toggle"), QStringLiteral("Alt + Space")),
            e(QStringLiteral("grp:ctrl_alt_toggle"), QStringLiteral("Ctrl + Alt")),
            e(QStringLiteral("grp:caps_toggle"), QStringLiteral("Caps Lock"))};
}

QVariantList Backend::variantChoices(const QString& layout) const {
    QVariantList out;
    out.push_back(QVariantMap{{QStringLiteral("code"), QString()}, {QStringLiteral("name"), tr("(default)")}});
    out += m_variantChoices.value(layout);
    return out;
}

bool Backend::addKeyboardLayout(const QString& code) {
    const QString c = code.trimmed();
    if (c.isEmpty() || m_kbLayouts.contains(c)) return false;
    m_kbLayouts << c;
    m_kbVariants << QString();
    m_dirty = true;
    emit changed();
    return true;
}

void Backend::removeKeyboardLayout(int index) {
    if (m_kbLayouts.size() <= 1 || index < 0 || index >= m_kbLayouts.size()) return;   // ostaje bar jedan
    m_kbLayouts.removeAt(index);
    m_kbVariants.removeAt(index);
    m_dirty = true;
    emit changed();
}

void Backend::moveKeyboardLayout(int index, int delta) {
    const int to = index + delta;
    if (index < 0 || index >= m_kbLayouts.size() || to < 0 || to >= m_kbLayouts.size()) return;
    m_kbLayouts.swapItemsAt(index, to);
    m_kbVariants.swapItemsAt(index, to);
    m_dirty = true;
    emit changed();
}

void Backend::setKeyboardVariant(int index, const QString& variant) {
    if (index < 0 || index >= m_kbVariants.size() || m_kbVariants[index] == variant) return;
    m_kbVariants[index] = variant;
    m_dirty = true;
    emit changed();
}

QString Backend::xkbVariants() const {
    // ako nijedan raspored nema varijantu, polje ostaje prazno (a ne ",,")
    bool any = false;
    for (const QString& v : m_kbVariants) any = any || !v.isEmpty();
    return any ? m_kbVariants.join(u',') : QString();
}

QString Backend::xkbOptions() const {
    QStringList o;
    if (!m_kbToggle.isEmpty()) o << m_kbToggle;
    if (m_kbCaps) o << QStringLiteral("caps:escape");
    o += m_kbExtra;
    return o.join(u',');
}

// ── prečice ──────────────────────────────────────────────────────────────────

// Osnova koju WM vidi pre prečica iz postavki: [keybinds] iz config.toml, a ako ga nema, podrazumevane.
QMap<QString, QString> Backend::baseKeybinds() const {
    QMap<QString, QString> base;
    if (m_cfgHasKeybinds) {
        base = m_cfgKeybinds;
        for (auto it = base.begin(); it != base.end(); ++it) it.value() = shortcuts::legacyDefaultApp(it.key(), it.value());
        for (const auto& d : shortcuts::featureDefaults()) {
            const QString c = shortcuts::canonicalCombo(d.first);
            if (!base.contains(c)) base.insert(c, d.second);
        }
    } else {
        for (const auto& d : shortcuts::defaultBindings()) base.insert(shortcuts::canonicalCombo(d.first), d.second);
    }
    for (auto it = base.begin(); it != base.end();) {
        if (it.value().isEmpty() || it.value().compare(QLatin1String("none"), Qt::CaseInsensitive) == 0) it = base.erase(it);
        else ++it;
    }
    return base;
}

QVariantList Backend::builtinActions() const {
    auto e = [](const QString& kind, const QString& label) { return QVariantMap{{"kind", kind}, {"label", label}}; };
    return {e("exec", tr("Run a program")),
            e("app:terminal", tr("Default terminal")), e("app:browser", tr("Default web browser")),
            e("app:files", tr("Default file manager")), e("close", tr("Close window")),
            e("minimize", tr("Minimize window")),   e("maximize", tr("Maximize window")),
            e("sticky", tr("On all workspaces (toggle)")),
            e("fullscreen", tr("Fullscreen")), e("workspace", tr("Go to workspace")),
            e("moveto", tr("Move window to workspace")), e("switcher", tr("Window switcher")),
            e("runner", tr("Application launcher")),  e("reload_theme", tr("Reload theme")),
            e("snap:left", tr("Window to the left half")), e("snap:right", tr("Window to the right half")),
            e("snap:up", tr("Maximize (Super+Up)")), e("snap:down", tr("Restore / minimize (Super+Down)")),
            e("snap:topleft", tr("Window to the top-left corner")), e("snap:topright", tr("Window to the top-right corner")),
            e("snap:bottomleft", tr("Window to the bottom-left corner")), e("snap:bottomright", tr("Window to the bottom-right corner")),
            e("workspace:next", tr("Next workspace")), e("workspace:prev", tr("Previous workspace")),
            e("quit", tr("Log out"))};
}

QVariantList Backend::shortcuts() const {
    const QMap<QString, QString> base = baseKeybinds();
    QSet<QString> keys;
    for (auto it = base.begin(); it != base.end(); ++it) keys.insert(it.key());
    for (auto it = m_shortcuts.begin(); it != m_shortcuts.end(); ++it) keys.insert(it.key());
    QVariantList rows;
    for (const QString& combo : keys) {
        const bool hasCustom = m_shortcuts.contains(combo);
        const QString custom = m_shortcuts.value(combo);
        const bool disabled = hasCustom && custom.compare(QLatin1String("none"), Qt::CaseInsensitive) == 0;
        if (disabled && !base.contains(combo)) continue;      // „none“ bez osnove nema šta da prikaže
        const QString action = disabled ? base.value(combo) : (hasCustom ? custom : base.value(combo));
        QString overrides;
        if (hasCustom && !disabled && base.contains(combo) && base.value(combo) != custom)
            overrides = shortcuts::actionLabel(base.value(combo));
        rows.push_back(QVariantMap{{"combo", combo},
                                   {"display", shortcuts::displayCombo(combo)},
                                   {"action", action},
                                   {"label", shortcuts::actionLabel(action)},
                                   {"source", hasCustom && !disabled ? QStringLiteral("custom") : QStringLiteral("config")},
                                   {"disabled", disabled},
                                   {"overrides", overrides}});
    }
    std::sort(rows.begin(), rows.end(), [](const QVariant& a, const QVariant& b) {
        const auto x = a.toMap(), y = b.toMap();
        const int c = x["label"].toString().compare(y["label"].toString(), Qt::CaseInsensitive);
        return c != 0 ? c < 0 : x["combo"].toString() < y["combo"].toString();
    });
    return rows;
}

QString Backend::setShortcut(const QString& combo, const QString& action) {
    const QString err = shortcuts::validate(combo, action);
    if (!err.isEmpty()) return err;
    const QString c = shortcuts::canonicalCombo(combo);
    const QString a = action.trimmed();
    const QMap<QString, QString> base = baseKeybinds();
    if (base.value(c) == a) m_shortcuts.remove(c);        // isto kao osnova: nema potrebe za nadjačavanjem
    else m_shortcuts.insert(c, a);
    m_dirty = true;
    emit changed();
    return {};
}

QString Backend::replaceShortcut(const QString& oldCombo, const QString& newCombo, const QString& action) {
    const QString err = shortcuts::validate(newCombo, action);
    if (!err.isEmpty()) return err;        // ništa se ne dira ako je novi unos neispravan
    const QString o = shortcuts::canonicalCombo(oldCombo), n = shortcuts::canonicalCombo(newCombo);
    if (!oldCombo.trimmed().isEmpty() && o != n) {
        if (m_shortcuts.contains(o) && m_shortcuts.value(o).compare(QLatin1String("none"), Qt::CaseInsensitive) != 0) m_shortcuts.remove(o);
        else if (baseKeybinds().contains(o)) m_shortcuts.insert(o, QStringLiteral("none"));
    }
    return setShortcut(newCombo, action);
}

void Backend::removeShortcut(const QString& combo) {
    if (m_shortcuts.remove(shortcuts::canonicalCombo(combo)) > 0) {
        m_dirty = true;
        emit changed();
    }
}

void Backend::disableShortcut(const QString& combo) {
    const QString c = shortcuts::canonicalCombo(combo);
    if (!baseKeybinds().contains(c)) return;
    m_shortcuts.insert(c, QStringLiteral("none"));
    m_dirty = true;
    emit changed();
}

QString Backend::comboFromKey(int key, int modifiers) const { return shortcuts::comboFromKey(key, modifiers); }
QVariantMap Backend::actionParts(const QString& action) const { return shortcuts::actionParts(action); }
QString Backend::displayCombo(const QString& combo) const { return shortcuts::displayCombo(combo); }

void Backend::setNotifyPosition(const QString& v) {
    static const QStringList ok = {QStringLiteral("top-right"), QStringLiteral("top-left"),
                                   QStringLiteral("bottom-right"), QStringLiteral("bottom-left")};
    const QString p = v.trimmed().toLower().replace(u'_', u'-');
    if (ok.contains(p)) set(m_notifyPosition, p);
}

bool Backend::testNotification() {
    // isti folder kao postavke (instalacija u /usr/bin ili build), pa PATH
    const QString own = QCoreApplication::applicationDirPath() + QStringLiteral("/wavewm-notify");
    const QString bin = QFileInfo(own).isExecutable() ? own : QStandardPaths::findExecutable(QStringLiteral("wavewm-notify"));
    if (!bin.isEmpty() && QProcess::startDetached(bin, {QStringLiteral("--test")})) return true;
    const QString ns = QStandardPaths::findExecutable(QStringLiteral("notify-send"));
    return !ns.isEmpty() && QProcess::startDetached(ns, {tr("WaveWM notifications"),
                                                         tr("This is what a test notification looks like.")});
}

void Backend::setWidgetPosition(const QString& v) {
    static const QStringList ok = {QStringLiteral("top-right"), QStringLiteral("top-left"),
                                   QStringLiteral("bottom-right"), QStringLiteral("bottom-left")};
    const QString p = v.trimmed().toLower().replace(u'_', u'-');
    if (ok.contains(p)) set(m_wgPos, p);
}

static QString wavewmBinary() {
    const QString own = QCoreApplication::applicationDirPath() + QStringLiteral("/wavewm");
    return QFileInfo(own).isExecutable() ? own : QStandardPaths::findExecutable(QStringLiteral("wavewm"));
}

QString Backend::weatherInfo() const {
    const QString wm = wavewmBinary();
    if (wm.isEmpty()) return tr("wavewm not found");
    QProcess p;
    p.start(wm, {QStringLiteral("--weather-info")});
    if (!p.waitForFinished(3000)) { p.kill(); return QString(); }
    const QStringList f = QString::fromUtf8(p.readAllStandardOutput()).trimmed().split(u'|');
    if (f.value(0) == u"wavepanel")
        return tr("Now: from WavePanel — %1%2").arg(f.value(1).isEmpty() ? f.value(2) + QStringLiteral(", ") + f.value(3) : f.value(1),
                                                   f.value(5).isEmpty() ? QString() : QStringLiteral(" (") + f.value(5) + QStringLiteral(")"));
    if (f.value(0) == u"postavke") return tr("Now: from these settings — %1").arg(f.value(1).isEmpty() ? f.value(2) + QStringLiteral(", ") + f.value(3) : f.value(1));
    return tr("Now: no location set (WavePanel has none and no city is entered here)");
}

void Backend::weatherTest() {
    const QString wm = wavewmBinary();
    if (wm.isEmpty()) { m_weatherResult = tr("wavewm not found"); emit weatherResultChanged(); return; }
    m_weatherResult = tr("Downloading…");
    emit weatherResultChanged();
    auto* p = new QProcess(this);
    connect(p, &QProcess::finished, this, [this, p] {
        const QString out = QString::fromUtf8(p->readAllStandardOutput()).trimmed();
        const QString err = QString::fromUtf8(p->readAllStandardError()).trimmed();
        m_weatherResult = out.isEmpty() ? err : out;
        emit weatherResultChanged();
        p->deleteLater();
    });
    p->start(wm, {QStringLiteral("--weather")});
}

// ── Pozadina: folderi i kategorije ───────────────────────────────────────────

void Backend::setWallpaperColor(const QString& v) {
    static const QRegularExpression hex(QStringLiteral("^#[0-9a-fA-F]{6}$"));
    if (hex.match(v.trimmed()).hasMatch()) set(m_wpColor, v.trimmed().toLower());
}

bool Backend::addWallpaperFolder(const QString& path) {
    const QString p = QDir::cleanPath(path.trimmed());
    if (path.trimmed().isEmpty() || !QFileInfo(wallpapers::expandHome(p)).isDir()) return false;
    for (const QString& f : m_wpFolders)
        if (QDir::cleanPath(wallpapers::expandHome(f)) == QDir::cleanPath(wallpapers::expandHome(p))) return false;
    m_wpFolders << p;
    if (m_wpFolders.size() == 1) m_wpSource = QStringLiteral("folder");    // prvi folder: to je i izbor
    m_dirty = true;
    emit changed();
    return true;
}

static QString normDir(const QString& f) { return QDir::cleanPath(wallpapers::expandHome(f.trimmed())); }

QStringList Backend::activeWallpaperFolders() const {
    QStringList off;
    for (const QString& f : m_wpFoldersOff) off << normDir(f);
    QStringList out;
    for (const QString& f : m_wpFolders)
        if (!f.trimmed().isEmpty() && !off.contains(normDir(f))) out << f;
    return out;
}

bool Backend::wallpaperFolderOn(int index) const {
    if (index < 0 || index >= m_wpFolders.size()) return false;
    return activeWallpaperFolders().contains(m_wpFolders[index]);
}

void Backend::setWallpaperFolderOn(int index, bool on) {
    if (index < 0 || index >= m_wpFolders.size() || wallpaperFolderOn(index) == on) return;
    const QString d = normDir(m_wpFolders[index]);
    m_wpFoldersOff.erase(std::remove_if(m_wpFoldersOff.begin(), m_wpFoldersOff.end(),
                                        [&](const QString& f) { return normDir(f) == d; }), m_wpFoldersOff.end());
    if (!on) {
        m_wpFoldersOff << m_wpFolders[index];
        // kategorija iz isključenog foldera više nije izbor
        const QString cat = normDir(m_wpCategory);
        if (!m_wpCategory.isEmpty() && (cat == d || cat.startsWith(d + u'/'))) m_wpCategory.clear();
        if (!m_wpPick.isEmpty() && normDir(m_wpPick).startsWith(d + u'/')) m_wpPick.clear();
    }
    m_dirty = true;
    emit changed();
}

int Backend::imageCount(const QString& dir) const {
    return static_cast<int>(wallpapers::imagesIn(normDir(dir), 5000).size());
}

QVariantList Backend::listDirectory(const QString& dir, bool images) const {
    QVariantList out;
    const QDir d(normDir(dir));
    const auto filters = QDir::AllDirs | QDir::NoDotAndDotDot | (images ? QDir::Files : QDir::Filter(0));
    for (const QFileInfo& fi : d.entryInfoList(filters, QDir::DirsFirst | QDir::Name | QDir::IgnoreCase)) {
        if (fi.fileName().startsWith(u'.')) continue;
        if (!fi.isDir() && !wallpapers::isImage(fi.filePath())) continue;
        out << QVariantMap{{QStringLiteral("name"), fi.fileName()}, {QStringLiteral("path"), fi.absoluteFilePath()},
                           {QStringLiteral("dir"), fi.isDir()}};
    }
    return out;
}

QVariantList Backend::places() const {
    QVariantList out;
    QStringList seen;
    auto add = [&](const QString& label, const QString& path) {
        if (path.isEmpty() || seen.contains(path) || !QFileInfo(path).isDir()) return;
        seen << path;
        out << QVariantMap{{QStringLiteral("label"), label}, {QStringLiteral("path"), path}};
    };
    add(tr("Home"), QDir::homePath());
    add(tr("Pictures"), QStandardPaths::writableLocation(QStandardPaths::PicturesLocation));
    add(tr("Desktop"), QStandardPaths::writableLocation(QStandardPaths::DesktopLocation));
    add(tr("Downloads"), QStandardPaths::writableLocation(QStandardPaths::DownloadLocation));
    add(tr("WaveWM wallpapers"), bundledWallpapers());
    add(tr("Computer"), QStringLiteral("/"));
    return out;
}

QString Backend::parentDirectory(const QString& dir) const {
    const QString d = normDir(dir);
    return d == u"/" ? d : QFileInfo(d).absolutePath();
}

bool Backend::isDirectory(const QString& path) const { return QFileInfo(normDir(path)).isDir(); }

void Backend::removeWallpaperFolder(int index) {
    if (index < 0 || index >= m_wpFolders.size()) return;
    if (!wallpaperFolderOn(index)) setWallpaperFolderOn(index, true);      // skini i iz folders_off
    const QString gone = QDir::cleanPath(wallpapers::expandHome(m_wpFolders.takeAt(index)));
    // izabrana kategorija iz tog foldera više ne postoji
    const QString cat = QDir::cleanPath(wallpapers::expandHome(m_wpCategory));
    if (!m_wpCategory.isEmpty() && (cat == gone || cat.startsWith(gone + u'/'))) m_wpCategory.clear();
    m_dirty = true;
    emit changed();
}

QVariantList Backend::wallpaperCategories() const {
    QVariantList out;
    const QStringList active = activeWallpaperFolders();
    const auto cats = wallpapers::categories(active);
    int total = 0;
    QStringList seen;
    for (const auto& f : active) {
        const QString d = QDir::cleanPath(wallpapers::expandHome(f.trimmed()));
        if (!seen.contains(d)) { seen << d; total += static_cast<int>(wallpapers::imagesIn(d).size()); }
    }
    out << QVariantMap{{QStringLiteral("label"), tr("All pictures")}, {QStringLiteral("path"), QString()},
                       {QStringLiteral("count"), total}};
    for (const auto& c : cats)
        out << QVariantMap{{QStringLiteral("label"), c.label}, {QStringLiteral("path"), c.path},
                           {QStringLiteral("count"), c.count}};
    return out;
}

QStringList Backend::wallpaperImages(const QString& category, int limit) const {
    if (!category.trimmed().isEmpty()) return wallpapers::imagesIn(category, limit);
    QStringList all;
    for (const auto& f : activeWallpaperFolders()) all += wallpapers::imagesIn(f);
    all.removeDuplicates();
    std::sort(all.begin(), all.end(), [](const QString& a, const QString& b) { return a.toLower() < b.toLower(); });
    if (limit > 0 && all.size() > limit) all = all.mid(0, limit);
    return all;
}

QStringList Backend::currentWallpapers() const {
    QString state = qEnvironmentVariable("XDG_STATE_HOME");
    if (state.isEmpty()) state = QDir::homePath() + QStringLiteral("/.local/state");
    return wallpapers::currentImages(state + QStringLiteral("/wavewm/wallpaper-state"));
}

QString Backend::wavewmBin() {
    const QString own = QCoreApplication::applicationDirPath() + QStringLiteral("/wavewm");
    return QFileInfo(own).isExecutable() ? own : QStandardPaths::findExecutable(QStringLiteral("wavewm"));
}

bool Backend::nextWallpaper() {
    const QString bin = wavewmBin();
    return !bin.isEmpty() && QProcess::startDetached(bin, {QStringLiteral("--wallpaper"), QStringLiteral("next")});
}

void Backend::pickWallpaperImage(const QString& path) {
    if (path.isEmpty()) return;
    if (m_wpSource == u"folder") {
        if (m_wpPick == path) return;
        m_wpPick = path;
        m_dirty = true;
        emit changed();
    } else {
        setWallpaperPath(path);
    }
}

QStringList Backend::wallpaperGallery(int limit) const {
    QStringList all = wallpaperImages(QString(), 0);
    if (const QString b = bundledWallpapers(); !b.isEmpty()) all += wallpapers::imagesIn(b);
    all.removeDuplicates();
    if (limit > 0 && all.size() > limit) all = all.mid(0, limit);
    return all;
}

void Backend::useWallpaperImage(const QString& path) {
    if (path.isEmpty()) return;
    m_wpPath = path;
    m_wpSource = QStringLiteral("image");
    m_dirty = true;
    emit changed();
}

bool Backend::screenAction(const QString& what) {
    if (what != u"saver" && what != u"blank") return false;
    const QString own = QCoreApplication::applicationDirPath() + QStringLiteral("/wavewm");
    const QString bin = QFileInfo(own).isExecutable() ? own : QStandardPaths::findExecutable(QStringLiteral("wavewm"));
    return !bin.isEmpty() && QProcess::startDetached(bin, {QStringLiteral("--screen"), what});
}

QString Backend::countdownPreview(const QString& text) {
    const QString t = text.trimmed();
    for (const char* fmt : {"yyyy-MM-dd HH:mm", "yyyy-MM-ddTHH:mm", "yyyy-MM-dd HH:mm:ss", "yyyy-MM-ddTHH:mm:ss",
                            "d.M.yyyy. HH:mm", "d.M.yyyy HH:mm", "d.M.yyyy.", "d.M.yyyy", "yyyy-MM-dd"}) {
        const QDateTime d = QDateTime::fromString(t, QLatin1String(fmt));
        if (d.isValid()) return d.toString(QStringLiteral("d.M.yyyy. HH:mm"));
    }
    return {};
}

void Backend::moveWidget(const QString& name, int delta) {
    QStringList next = m_wgOrder;
    const int i = next.indexOf(name), j = i + delta;
    if (i < 0 || j < 0 || j >= next.size()) return;
    next.move(i, j);
    set(m_wgOrder, next);
}

// ── widgeti, treći talas ─────────────────────────────────────────────────────

bool Backend::addWorldZone(const QString& zone) {
    const QString z = zone.trimmed();
    if (z.isEmpty() || m_worldZones.contains(z) || m_worldZones.size() >= 8) return false;
    if (!QTimeZone(z.toUtf8()).isValid()) return false;
    QStringList next = m_worldZones;
    next << z;
    set(m_worldZones, next);
    return true;
}

void Backend::removeWorldZone(const QString& zone) {
    QStringList next = m_worldZones;
    if (next.removeAll(zone)) set(m_worldZones, next);
}

void Backend::moveWorldZone(const QString& zone, int delta) {
    QStringList next = m_worldZones;
    const int i = next.indexOf(zone), j = i + delta;
    if (i < 0 || j < 0 || j >= next.size()) return;
    next.move(i, j);
    set(m_worldZones, next);
}

QVariantList Backend::worldCityChoices() {
    QVariantList out;
    for (const auto& p : worldcities::list())
        out << QVariantMap{{QStringLiteral("zone"), p.first}, {QStringLiteral("name"), wtr(p.second)},
                           {QStringLiteral("label"), wtr(p.second) + QStringLiteral("  (") + p.first + u')'}};
    return out;
}

QString Backend::worldCityName(const QString& zone) { return worldcities::displayName(zone); }

QString Backend::worldTimeNow(const QString& zone) {
    const QTimeZone tz(zone.trimmed().toUtf8());
    if (!tz.isValid()) return {};
    const QDateTime now = QDateTime::currentDateTimeUtc();
    const int off = tz.offsetFromUtc(now);
    QString o = QStringLiteral("UTC");
    if (off) {
        o += (off < 0 ? QChar(0x2212) : QChar(u'+')) + QString::number(std::abs(off) / 3600);
        if (std::abs(off) % 3600) o += u':' + QString::number(std::abs(off) % 3600 / 60).rightJustified(2, u'0');
    }
    return now.toTimeZone(tz).toString(QStringLiteral("HH:mm")) + QStringLiteral("  (") + o + u')';
}

QVariantList Backend::shiftPreview(const QString& pattern, const QString& start, int count) {
    const QStringList p = shifts::parsePattern(pattern);
    const QDate s = shifts::parseDate(start);
    QVariantList out;
    if (p.isEmpty() || !s.isValid()) return out;
    const QDate today = QDate::currentDate();
    for (int i = 0; i < std::clamp(count, 1, 31); ++i) {
        const QDate d = today.addDays(i);
        const QString tok = shifts::tokenFor(p, s, d);
        out << QVariantMap{{QStringLiteral("day"), shifts::shortDay(d)}, {QStringLiteral("num"), d.day()},
                           {QStringLiteral("token"), tok}, {QStringLiteral("abbr"), shifts::abbr(tok)},
                           {QStringLiteral("name"), shifts::name(tok)},
                           {QStringLiteral("color"), shifts::color(tok)}, {QStringLiteral("today"), i == 0}};
    }
    return out;
}

bool Backend::shiftDateValid(const QString& start) { return shifts::parseDate(start).isValid(); }

QString Backend::todayIso() { return QDate::currentDate().toString(Qt::ISODate); }

QVariantList Backend::teaPresets() const {
    QVariantList out;
    for (const QString& item : m_teaList) {
        const int at = item.lastIndexOf(u':');
        out << QVariantMap{{QStringLiteral("name"), at > 0 ? item.left(at).trimmed() : item.trimmed()},
                           {QStringLiteral("minutes"), at > 0 ? std::clamp(item.mid(at + 1).toInt(), 1, 240) : 3}};
    }
    return out;
}

void Backend::setTeaPreset(int i, const QString& name, int minutes) {
    if (i < 0 || i >= m_teaList.size()) return;
    QString n = name.trimmed();
    n.remove(u':');
    if (n.isEmpty()) n = QStringLiteral("Tea");
    QStringList next = m_teaList;
    next[i] = n + u':' + QString::number(std::clamp(minutes, 1, 240));
    set(m_teaList, next);
}

void Backend::addTeaPreset() {
    if (m_teaList.size() >= 6) return;
    QStringList next = m_teaList;
    next << QStringLiteral("Tea:3");
    set(m_teaList, next);
}

void Backend::removeTeaPreset(int i) {
    if (i < 0 || i >= m_teaList.size()) return;
    QStringList next = m_teaList;
    next.removeAt(i);
    set(m_teaList, next);
}

QString Backend::quotesFilePath() {
    QString base = qEnvironmentVariable("XDG_DATA_HOME");
    if (base.isEmpty()) base = QDir::homePath() + QStringLiteral("/.local/share");
    return base + QStringLiteral("/wavewm/quotes.txt");
}

int Backend::quotesFileCount() {
    QFile f(quotesFilePath());
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) return 0;
    int n = 0;
    for (const QByteArray& l : f.readAll().split('\n')) {
        const QByteArray t = l.trimmed();
        if (!t.isEmpty() && !t.startsWith('#')) ++n;
    }
    return n;
}

bool Backend::openQuotesFile() {
    const QString path = quotesFilePath();
    if (!QFile::exists(path)) {
        QDir().mkpath(QFileInfo(path).path());
        QSaveFile f(path);
        if (f.open(QIODevice::WriteOnly)) {
            f.write("# Quotes (or words of the day) for the desktop widget, one per line.\n"
                    "# The author (or a translation/meaning) goes after \" — \". Lines starting with # are skipped.\n"
                    "# Example:\n"
                    "Patience is a virtue. — proverb\n"
                    "serendipity — a happy accident (word of the day)\n");
            f.commit();
        }
    }
    return QProcess::startDetached(QStringLiteral("xdg-open"), {path});
}

// ── smene: model rada, ciklus, radno vreme, izmene dana ─────────────────────

QStringList Backend::shiftCycle() const { return shifts::parsePattern(m_shiftPattern); }

QString Backend::shiftPatternText() const { return shifts::displayPattern(shiftCycle()); }

void Backend::setShiftPatternText(const QString& v) {
    const QStringList tokens = shifts::parseInput(v);
    if (tokens == shiftCycle()) return;            // isto (npr. samo drugi razmaci): bez „izmenjeno“
    setShiftPattern(tokens.join(QStringLiteral(", ")));
}

QString Backend::shiftPatternExample() { return shifts::displayPattern({"D", "N", "S", "O"}); }

int Backend::shiftTodayIndex() const {
    return shifts::cycleIndex(int(shiftCycle().size()), shifts::parseDate(m_shiftStart), QDate::currentDate());
}

QString Backend::shiftPresetId() const {
    const QStringList cur = shiftCycle();
    for (const auto& p : shifts::presets())
        if (shifts::parsePattern(QString::fromUtf8(p.pattern)) == cur) return QLatin1String(p.id);
    return {};
}

QVariantMap Backend::shiftTimes() const {
    QVariantMap out;
    const auto t = shifts::parseTimes(m_shiftTimesList);
    for (auto it = t.cbegin(); it != t.cend(); ++it) out.insert(it.key(), it.value());
    return out;
}

QVariantList Backend::shiftOverrides() const {
    QVariantList out;
    const QStringList pat = shiftCycle();
    const QDate start = shifts::parseDate(m_shiftStart), today = QDate::currentDate();
    const auto times = shifts::parseTimes(m_shiftTimesList);
    const auto ov = shifts::parseOverrides(m_shiftOverridesList);
    for (auto it = ov.cbegin(); it != ov.cend(); ++it)
        if (it.key() >= today.addDays(-1)) out << shifts::dayInfo(pat, start, ov, times, it.key(), today);
    return out;
}

QVariantList Backend::shiftKinds() {
    QVariantList out;
    for (const auto& k : shifts::kinds())
        out << QVariantMap{{QStringLiteral("token"), QLatin1String(k.token)}, {QStringLiteral("abbr"), QString::fromUtf8(k.abbr)},
                           {QStringLiteral("name"), QString::fromUtf8(k.name)},
                           {QStringLiteral("color"), QLatin1String(k.color)}, {QStringLiteral("work"), k.work}};
    return out;
}

QVariantList Backend::shiftPresets() {
    QVariantList out;
    for (const auto& p : shifts::presets())
        out << QVariantMap{{QStringLiteral("id"), QLatin1String(p.id)}, {QStringLiteral("name"), QString::fromUtf8(p.name)},
                           {QStringLiteral("pattern"), QString::fromUtf8(p.pattern)}, {QStringLiteral("note"), QString::fromUtf8(p.note)}};
    return out;
}

void Backend::applyShiftPreset(const QString& id) {
    for (const auto& p : shifts::presets()) {
        if (id != QLatin1String(p.id)) continue;
        // danas ostaje isti dan ciklusa koliko je moguće; nedeljni rasporedi kreću od ponedeljka
        const QDate today = QDate::currentDate();
        setShiftPattern(QString::fromUtf8(p.pattern));
        if (p.monday) setShiftStart(today.addDays(1 - today.dayOfWeek()).toString(Qt::ISODate));
        else if (!shifts::parseDate(m_shiftStart).isValid()) setShiftStart(today.toString(Qt::ISODate));
        return;
    }
}

void Backend::setCycleDay(int index, const QString& token) {
    QStringList c = shiftCycle();
    const QString t = token.trimmed().toUpper();
    if (index < 0 || index >= c.size() || t.isEmpty()) return;
    c[index] = t;
    setShiftPattern(c.join(QStringLiteral(", ")));
}

void Backend::addCycleDay(const QString& token) {
    QStringList c = shiftCycle();
    if (c.size() >= 42) return;
    c << (token.trimmed().isEmpty() ? QStringLiteral("O") : token.trimmed().toUpper());
    setShiftPattern(c.join(QStringLiteral(", ")));
    if (!shifts::parseDate(m_shiftStart).isValid()) setShiftStart(QDate::currentDate().toString(Qt::ISODate));
}

void Backend::removeCycleDay(int index) {
    QStringList c = shiftCycle();
    if (index < 0 || index >= c.size()) return;
    // danas ostaje isti dan ciklusa: ako se briše dan pre današnjeg, početak se pomera
    const int today = shiftTodayIndex();
    c.removeAt(index);
    setShiftPattern(c.join(QStringLiteral(", ")));
    if (today >= 0 && !c.isEmpty()) setShiftTodayIndex(index < today ? today - 1 : std::min(today, int(c.size()) - 1));
}

void Backend::setShiftTodayIndex(int index) {
    const int n = int(shiftCycle().size());
    if (index < 0 || index >= n) return;
    setShiftStart(QDate::currentDate().addDays(-index).toString(Qt::ISODate));
}

bool Backend::setShiftTime(const QString& token, const QString& text) {
    const QString tok = token.trimmed().toUpper();
    const QString t = shifts::normalizeTime(text);
    if (tok.isEmpty() || (!text.trimmed().isEmpty() && t.isEmpty())) return false;
    QStringList next;
    for (const QString& item : m_shiftTimesList)
        if (item.section(u'=', 0, 0).trimmed().toUpper() != tok) next << item;
    QString ascii = t;
    ascii.replace(QChar(0x2013), u'-');
    next << tok + u'=' + ascii;      // prazno = bez vremena
    set(m_shiftTimesList, next);
    return true;
}

QVariantList Backend::shiftCalendar(int weeks) const {
    QVariantList out;
    const QDate today = QDate::currentDate();
    const QDate monday = today.addDays(1 - today.dayOfWeek());
    const QStringList pat = shiftCycle();
    const QDate start = shifts::parseDate(m_shiftStart);
    const auto ov = shifts::parseOverrides(m_shiftOverridesList);
    const auto times = shifts::parseTimes(m_shiftTimesList);
    for (int i = 0; i < std::clamp(weeks, 1, 12) * 7; ++i)
        out << shifts::dayInfo(pat, start, ov, times, monday.addDays(i), today);
    return out;
}

void Backend::setShiftOverride(const QString& isoDate, const QString& token) {
    const QDate d = shifts::parseDate(isoDate);
    if (!d.isValid()) return;
    auto ov = shifts::parseOverrides(m_shiftOverridesList);
    const QString t = token.trimmed().toUpper();
    const QString planned = shifts::tokenFor(shiftCycle(), shifts::parseDate(m_shiftStart), d);
    if (t.isEmpty() || t == planned) ov.remove(d);
    else ov.insert(d, t);
    set(m_shiftOverridesList, shifts::formatOverrides(ov));
}

int Backend::movedWidgetCount() const {
    QFile f(QFileInfo(m_path).absolutePath() + QStringLiteral("/widget-positions.json"));
    if (!f.open(QIODevice::ReadOnly)) return 0;
    return int(QJsonDocument::fromJson(f.readAll()).object().size());
}

void Backend::resetWidgetPositions() {
    QFile::remove(QFileInfo(m_path).absolutePath() + QStringLiteral("/widget-positions.json"));
    emit changed();
}

void Backend::setLanguage(const QString& v) {
    const QString n = v == u"auto" ? v : wavei18n::normalize(v);
    if (n.isEmpty() || n == m_language) return;
    set(m_language, n);
    emit languagePreview(n == u"auto" ? systemLanguage() : wavei18n::resolve(n));
}

QString Backend::systemLanguage() { return wavei18n::resolve(wavei18n::configuredSetting(QString())); }

QVariantList Backend::languages() {
    QVariantList out;
    for (const wavei18n::Language& l : wavei18n::languages())
        out << QVariantMap{{QStringLiteral("v"), l.code}, {QStringLiteral("t"), l.name},
                           {QStringLiteral("e"), QString::fromUtf8(wavei18n::englishName(l.code))}};
    return out;
}
