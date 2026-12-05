#include "../../common/widget_order.h"
#include "../../common/shifts.h"
#include "desktopbackend.h"
#include "rootbackdrop.h"
#include "widgets.h"
#include "polkithelpers.h"
#include "../../common/i18n.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QDirIterator>
#include <QLocale>
#include <QFile>
#include <QFileInfo>
#include <QFileSystemWatcher>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonArray>
#include <QJsonObject>
#include <QMimeDatabase>
#include <QPainterPath>
#include <QProcess>
#include <QQuickWindow>
#include <QRegion>
#include <QSaveFile>
#include <QScreen>
#include <QStandardPaths>
#include <QUrl>

#include <algorithm>

#include "desktopentry.h"
#include "iconlayout.h"
#include "minitoml.h"

namespace {

constexpr int kMargin = 12;

QString expandHome(const QString& p) {
    if (p == QLatin1String("~")) return QDir::homePath();
    if (p.startsWith(QLatin1String("~/"))) return QDir::homePath() + p.mid(1);
    return p;
}

}  // namespace

DesktopBackend::DesktopBackend(QString appearancePath, QString positionsPath, QObject* parent)
    : QObject(parent), m_appearancePath(std::move(appearancePath)), m_positionsPath(std::move(positionsPath)) {
    if (m_appearancePath.isEmpty()) m_appearancePath = QDir::homePath() + QStringLiteral("/.config/wavewm/appearance.toml");
    if (m_positionsPath.isEmpty()) m_positionsPath = QDir::homePath() + QStringLiteral("/.config/wavewm/desktop-icons.json");

    m_stats = new SystemStats(this);
    connect(m_stats, &SystemStats::changed, this, &DesktopBackend::statsChanged);
    m_pomodoro = new Pomodoro(this);
    connect(m_pomodoro, &Pomodoro::finished, this, [this](const QString& t, const QString& b) { notifyUser(t, b); });
    m_note = new NoteStore(this);
    m_todo = new TodoList(this);
    m_tea = new TeaTimer(this);
    connect(m_tea, &TeaTimer::finished, this, [this](const QString& t, const QString& b) { notifyUser(t, b, wtr("Tea")); });

    m_backdrop = new RootBackdrop(this);
    connect(m_backdrop, &RootBackdrop::changed, this, &DesktopBackend::wallpaperChanged);
    QTimer::singleShot(3000, this, [this] { m_startupGrace = false; emit wallpaperChanged(); });

    m_watcher = new QFileSystemWatcher(this);
    m_debounce.setSingleShot(true);
    m_debounce.setInterval(200);
    connect(&m_debounce, &QTimer::timeout, this, &DesktopBackend::reload);
    connect(m_watcher, &QFileSystemWatcher::fileChanged, this, [this] { m_debounce.start(); });
    connect(m_watcher, &QFileSystemWatcher::directoryChanged, this, [this] { m_debounce.start(); });

    // vrijeme: WM upisuje keš (atomski, novim fajlom), pa se prati i folder
    m_weatherWatcher = new QFileSystemWatcher(this);
    const QString cache = qEnvironmentVariableIsSet("XDG_CACHE_HOME") && QDir::isAbsolutePath(qEnvironmentVariable("XDG_CACHE_HOME"))
        ? qEnvironmentVariable("XDG_CACHE_HOME") : QDir::homePath() + QStringLiteral("/.cache");
    m_weatherPath = cache + QStringLiteral("/wavewm/weather.json");
    connect(m_weatherWatcher, &QFileSystemWatcher::fileChanged, this, [this] { loadWeather(); });
    connect(m_weatherWatcher, &QFileSystemWatcher::directoryChanged, this, [this] { loadWeather(); });
    // starost podataka („prije 20 min“) se osvježava i bez novog fajla
    auto* ageTimer = new QTimer(this);
    ageTimer->setInterval(60 * 1000);
    connect(ageTimer, &QTimer::timeout, this, [this] { if (m_weatherOn) loadWeather(); });
    ageTimer->start();
    const QString home = QDir::homePath();
    m_themeFiles = {QStringLiteral("/usr/share/wavewm/themes.toml"), home + QStringLiteral("/.config/linuxpanel/themes.toml"),
                    home + QStringLiteral("/.config/wavewm/themes.toml")};

    loadPositions();
    if (qGuiApp) {
        connect(qGuiApp, &QGuiApplication::screenAdded, this, [this] { updateScreens(); });
        connect(qGuiApp, &QGuiApplication::screenRemoved, this, [this] { updateScreens(); });
        connect(qGuiApp, &QGuiApplication::primaryScreenChanged, this, [this] { updateScreens(); });
    }
    reload();
    updateScreens();
}

void DesktopBackend::setArea(QSize area) {
    m_useScreens = false;   // zadato izvana (testovi), pa ekrani ne mijenjaju površinu
    if (area == m_area) return;
    m_area = area;
    layout();
    emit itemsChanged();
}

void DesktopBackend::setDragging(bool v) {
    if (m_dragging == v) return;
    m_dragging = v;
    emit draggingChanged();
}

// ── konfiguracija ────────────────────────────────────────────────────────────

void DesktopBackend::loadConfig() {
    m_mode = QStringLiteral("grid");
    m_size = 64;
    m_enabled = false;
    m_iconsOn = m_clock = m_weatherOn = false;
    m_sysOn = m_pomoOn = m_countOn = false;
    m_noteOn = m_todoOn = false;
    m_todoShowDone = true;
    m_noteColor = QStringLiteral("yellow");
    m_worldOn = m_shiftsOn = m_teaOn = m_quoteOn = false;
    m_worldZones.clear(); m_shiftPattern.clear(); m_shiftStart = {};
    m_shiftOverrides.clear(); m_shiftTimes = shifts::parseTimes({});
    m_teaPresets = parseTeaPresets(defaultTeaPresets());
    m_quoteTitle = QStringLiteral("Quote of the day"); m_quoteSource = QStringLiteral("builtin");
    m_countLabel.clear();
    m_countTarget = {};
    m_widgetOrder = widgetorder::all();
    m_widgetLayout = QStringLiteral("column");
    m_corner = QStringLiteral("top-right");
    m_themeName.clear();
    m_folder.clear();
    m_wallpaperExpected = false;
    QFile f(m_appearancePath);
    if (f.open(QIODevice::ReadOnly | QIODevice::Text)) {
        const auto doc = minitoml::parse(QString::fromUtf8(f.readAll()));
        const auto d = doc.value(QStringLiteral("desktop"));
        m_iconsOn = d.value(QStringLiteral("icons"), false).toBool();
        const auto wp = doc.value(QStringLiteral("wallpaper"));   // isto kao WallpaperConfig::is_set u WM-u
        bool anyFolder = false;
        for (const QVariant& v : wp.value(QStringLiteral("folders")).toList())
            if (!v.toString().trimmed().isEmpty()) anyFolder = true;
        m_wallpaperExpected = wp.value(QStringLiteral("source")).toString() == u"folder"
                                  ? anyFolder : !wp.value(QStringLiteral("path")).toString().trimmed().isEmpty();
        const auto wg = doc.value(QStringLiteral("widgets"));
        m_clock = wg.value(QStringLiteral("clock"), false).toBool();
        m_weatherOn = wg.value(QStringLiteral("weather"), false).toBool();
        m_corner = wg.value(QStringLiteral("position"), QStringLiteral("top-right")).toString();
        if (!QStringList{QStringLiteral("top-left"), QStringLiteral("top-right"), QStringLiteral("bottom-left"),
                         QStringLiteral("bottom-right")}.contains(m_corner)) m_corner = QStringLiteral("top-right");
        m_sysOn = wg.value(QStringLiteral("system"), false).toBool();
        m_pomoOn = wg.value(QStringLiteral("pomodoro"), false).toBool();
        m_countOn = wg.value(QStringLiteral("countdown"), false).toBool();
        auto mins = [&](const char* k, int def, int hi) {
            return std::clamp(static_cast<int>(wg.value(QLatin1String(k), double(def)).toDouble()), 1, hi);
        };
        m_pomoWork = mins("pomodoro_work", 25, 180);
        m_pomoBreak = mins("pomodoro_break", 5, 180);
        m_pomoLong = mins("pomodoro_long_break", 15, 180);
        m_pomoRounds = mins("pomodoro_rounds", 4, 12);
        m_countLabel = wg.value(QStringLiteral("countdown_label")).toString().trimmed();
        m_countTarget = countdown::parseTarget(wg.value(QStringLiteral("countdown_to")).toString());
        m_widgetOrder = widgetorder::normalize(wg.value(QStringLiteral("order")));
        m_widgetLayout = wg.value(QStringLiteral("layout")).toString() == u"free" ? QStringLiteral("free") : QStringLiteral("column");
        m_noteOn = wg.value(QStringLiteral("note"), false).toBool();
        m_noteColor = wg.value(QStringLiteral("note_color"), QStringLiteral("yellow")).toString().trimmed().toLower();
        if (!QStringList{QStringLiteral("yellow"), QStringLiteral("green"), QStringLiteral("blue"), QStringLiteral("pink"),
                         QStringLiteral("theme")}.contains(m_noteColor)) m_noteColor = QStringLiteral("yellow");
        m_todoOn = wg.value(QStringLiteral("todo"), false).toBool();
        m_todoShowDone = wg.value(QStringLiteral("todo_show_done"), true).toBool();
        m_worldOn = wg.value(QStringLiteral("world_clock"), false).toBool();
        for (const QString& z : wg.value(QStringLiteral("world_zones")).toStringList())
            if (!z.trimmed().isEmpty() && !m_worldZones.contains(z.trimmed())) m_worldZones << z.trimmed();
        m_shiftsOn = wg.value(QStringLiteral("shifts"), false).toBool();
        m_shiftPattern = shifts::parsePattern(wg.value(QStringLiteral("shift_pattern")).toString());
        m_shiftStart = shifts::parseDate(wg.value(QStringLiteral("shift_start")).toString());
        m_shiftTimes = shifts::parseTimes(wg.value(QStringLiteral("shift_times")).toStringList());
        m_shiftOverrides = shifts::parseOverrides(wg.value(QStringLiteral("shift_overrides")).toStringList());
        m_teaOn = wg.value(QStringLiteral("tea"), false).toBool();
        if (wg.contains(QStringLiteral("tea_presets")))
            m_teaPresets = parseTeaPresets(wg.value(QStringLiteral("tea_presets")).toStringList());
        m_quoteOn = wg.value(QStringLiteral("quote"), false).toBool();
        const QString qt = wg.value(QStringLiteral("quote_title")).toString().trimmed();
        if (!qt.isEmpty()) m_quoteTitle = qt;
        m_quoteSource = wg.value(QStringLiteral("quote_source"), QStringLiteral("builtin")).toString() == u"file"
                            ? QStringLiteral("file") : QStringLiteral("builtin");
        m_enabled = m_iconsOn || m_clock || m_weatherOn || m_sysOn || m_pomoOn || m_countOn || m_noteOn || m_todoOn
                    || m_worldOn || m_shiftsOn || m_teaOn || m_quoteOn;
        m_themeName = doc.value(QString()).value(QStringLiteral("theme")).toString();
        m_mode = d.value(QStringLiteral("mode"), QStringLiteral("grid")).toString();
        if (m_mode != QLatin1String("free")) m_mode = QStringLiteral("grid");
        m_size = std::clamp(static_cast<int>(d.value(QStringLiteral("size"), 64.0).toDouble()), 32, 128);
        m_folder = expandHome(d.value(QStringLiteral("folder")).toString().trimmed());
    }
    if (m_folder.isEmpty()) {
        m_folder = QStandardPaths::writableLocation(QStandardPaths::DesktopLocation);
        if (m_folder.isEmpty()) m_folder = QDir::homePath() + QStringLiteral("/Desktop");
    }
}

bool DesktopBackend::hasWallpaper() const { return m_backdrop && m_backdrop->available(); }
bool DesktopBackend::waitingForWallpaper() const { return m_wallpaperExpected && m_startupGrace && !hasWallpaper(); }
int DesktopBackend::wallpaperSerial() const { return m_backdrop ? m_backdrop->serial() : 0; }

void DesktopBackend::rewatch() {
    const QStringList old = m_watcher->files() + m_watcher->directories();
    if (!old.isEmpty()) m_watcher->removePaths(old);
    // QSaveFile zamjenjuje fajl novim, pa se prati i folder u kojem leži appearance.toml
    const QString cfgDir = QFileInfo(m_appearancePath).absolutePath();
    if (QDir(cfgDir).exists()) m_watcher->addPath(cfgDir);
    if (QFileInfo::exists(m_appearancePath)) m_watcher->addPath(m_appearancePath);
    if (QDir(m_folder).exists()) m_watcher->addPath(m_folder);
}

void DesktopBackend::reload() {
    loadConfig();
    loadWidgetPositions();
    applyWidgets();
    loadColors();
    loadWeather();
    rewatch();
    scanFolder();
    layout();
    emit configChanged();
    emit itemsChanged();
    // izabrane ikonice koje više ne postoje (obrisane, preimenovane spolja) ispadaju iz izbora
    const int before = m_selection.size();
    m_selection.erase(std::remove_if(m_selection.begin(), m_selection.end(), [this](const QString& id) { return !find(id); }),
                      m_selection.end());
    if (m_selection.size() != before) emit selectionChanged();
    if (!m_enabled) emit disabled();
}

// ── sadržaj foldera ──────────────────────────────────────────────────────────

void DesktopBackend::scanFolder() {
    m_items.clear();
    if (!m_iconsOn) return;            // samo widgeti
    const QString lang = QLocale().name().section(u'_', 0, 0);
    QMimeDatabase mime;
    const auto entries = QDir(m_folder).entryInfoList(QDir::AllEntries | QDir::NoDotAndDotDot | QDir::Hidden | QDir::System,
                                                      QDir::Name | QDir::IgnoreCase);
    for (const QFileInfo& fi : entries) {
        if (fi.fileName().startsWith(u'.')) continue;
        Item it;
        it.id = fi.fileName();
        it.path = fi.absoluteFilePath();
        if (fi.suffix() == QLatin1String("desktop") && fi.isFile()) {
            const DesktopEntry e = desktopentry::parseFile(fi.absoluteFilePath(), lang);
            if (!e.valid || e.hidden) continue;
            // Kao GNOME/KDE: preuzet .desktop fajl bez +x se ne pokreće. Inače bi „racun.pdf“ sa
            // ikonom PDF-a mogao pokrenuti bilo koju komandu. Prikazuje se pravo ime fajla i upozorenje.
            if (!fi.isExecutable()) {
                it.name = fi.fileName();
                it.icon = QStringLiteral("dialog-warning,text-x-generic");
                it.untrusted = true;
                m_items << it;
                continue;
            }
            it.name = e.name;
            // apsolutna putanja ostaje cijela (može imati zarez); imena dobijaju rezervnu ikonu
            it.icon = e.icon.startsWith(u'/') ? e.icon
                    : (e.icon.isEmpty() ? QStringLiteral("application-x-executable")
                                        : e.icon + QStringLiteral(",application-x-executable"));
            it.program = QStringLiteral("sh");
            it.args = {QStringLiteral("-c"), desktopentry::launchCommand(e)};
        } else if (fi.isDir()) {
            it.name = fi.fileName();
            it.icon = QStringLiteral("folder");
            it.dir = true;
            it.program = QStringLiteral("xdg-open");
            it.args = {fi.absoluteFilePath()};
        } else {
            it.name = fi.fileName();
            const QMimeType mt = mime.mimeTypeForFile(fi);
            // lanac zamjena: specifična MIME ikona → generička (npr. text-plain → text-x-generic)
            QStringList names;
            for (const QString& n : {mt.iconName(), mt.genericIconName(), QStringLiteral("text-x-generic")})
                if (!n.isEmpty() && !names.contains(n)) names << n;
            it.icon = names.join(u',');
            it.program = QStringLiteral("xdg-open");
            it.args = {fi.absoluteFilePath()};
        }
        m_items << it;
    }
    // mape prve, pa po imenu bez obzira na velika slova
    std::stable_sort(m_items.begin(), m_items.end(), [](const Item& a, const Item& b) {
        if (a.dir != b.dir) return a.dir;
        return a.name.compare(b.name, Qt::CaseInsensitive) < 0;
    });
}

// ── raspored ─────────────────────────────────────────────────────────────────

void DesktopBackend::layout() {
    const QSize cell(cellWidth(), cellHeight());
    if (m_mode == QLatin1String("free")) {
        QList<QRect> placed;
        bool assigned = false;
        // prvo ikonice s poznatim mjestom, da nove ne sjednu preko njih
        for (Item& it : m_items) {
            if (m_saved.contains(it.id)) {
                it.pos = iconlayout::clamp(m_saved.value(it.id), cell, m_area);
                placed << QRect(it.pos, cell);
            }
        }
        for (Item& it : m_items) {
            if (m_saved.contains(it.id)) continue;
            it.pos = iconlayout::firstFree(cell, m_area, kMargin, placed);
            m_saved.insert(it.id, it.pos);
            placed << QRect(it.pos, cell);
            assigned = true;
        }
        if (assigned) savePositions();
    } else {
        const auto pts = iconlayout::grid(static_cast<int>(m_items.size()), cell, m_area, kMargin);
        for (int i = 0; i < m_items.size(); ++i) m_items[i].pos = pts[i];
    }
}

void DesktopBackend::loadPositions() {
    m_saved.clear();
    QFile f(m_positionsPath);
    if (!f.open(QIODevice::ReadOnly)) return;
    const QJsonObject o = QJsonDocument::fromJson(f.readAll()).object();
    for (auto it = o.begin(); it != o.end(); ++it) {
        const auto a = it.value().toArray();
        if (a.size() == 2) m_saved.insert(it.key(), QPoint(a[0].toInt(), a[1].toInt()));
    }
}

void DesktopBackend::savePositions() const {
    QJsonObject o;
    for (auto it = m_saved.begin(); it != m_saved.end(); ++it) o.insert(it.key(), QJsonArray{it.value().x(), it.value().y()});
    QDir().mkpath(QFileInfo(m_positionsPath).absolutePath());
    QSaveFile f(m_positionsPath);
    if (f.open(QIODevice::WriteOnly)) {
        f.write(QJsonDocument(o).toJson(QJsonDocument::Compact));
        f.commit();
    }
}

QVariantList DesktopBackend::items() const {
    QVariantList out;
    for (const Item& it : m_items) {
        out.push_back(QVariantMap{{QStringLiteral("id"), it.id},   {QStringLiteral("name"), it.name},
                                  {QStringLiteral("icon"), it.icon}, {QStringLiteral("dir"), it.dir},
                                  {QStringLiteral("x"), it.pos.x()}, {QStringLiteral("y"), it.pos.y()}});
    }
    return out;
}

void DesktopBackend::moveItem(const QString& id, int x, int y) {
    if (locked()) return;
    const QSize cell(cellWidth(), cellHeight());
    const QPoint p = iconlayout::clamp(QPoint(x, y), cell, m_area);
    for (Item& it : m_items) {
        if (it.id == id) it.pos = p;
    }
    m_saved.insert(id, p);
    savePositions();
}

// Meni je uvijek samo jedan: prethodni se zatvara prije otvaranja novog (Qt popup se ne zatvara
// uvijek sam kad klik završi na drugom prozoru, pa bi se meniji gomilali).
void DesktopBackend::closeMenu() {
    QProcess::execute(QStringLiteral("pkill"), {QStringLiteral("-x"), QStringLiteral("wavewm-menu")});
}

void DesktopBackend::openMenu() {
    closeMenu();
    QProcess::startDetached(QStringLiteral("wavewm-menu"), {});
}

static QString shq(const QString& s) {
    QString r = s;
    r.replace(QLatin1Char('\''), QStringLiteral("'\\''"));
    return QLatin1Char('\'') + r + QLatin1Char('\'');
}

const DesktopBackend::Item* DesktopBackend::find(const QString& id) const {
    for (const Item& it : m_items)
        if (it.id == id) return &it;
    return nullptr;
}

QStringList DesktopBackend::itemMenuEntries(const QString& id) const {
    const Item* it = find(id);
    if (!it) return {};
    // desni klik na jednu od više izabranih ikonica: meni važi za sve izabrane
    if (m_selection.size() > 1 && m_selection.contains(id)) {
        QStringList opens, paths;
        for (const QString& sid : m_selection) {
            const Item* s = find(sid);
            if (!s) continue;
            paths << shq(s->path);
            if (s->untrusted) continue;                 // nepovjerljivi pokretač se ne pokreće ni ovako
            QStringList cmd{s->program};
            cmd += s->args;
            for (QString& a : cmd) a = shq(a);
            opens << QStringLiteral("(") + cmd.join(u' ') + QStringLiteral(" &)");
        }
        const QString n = QString::number(paths.size());
        QStringList out;
        if (!opens.isEmpty()) out << wtr("Open all (%1)").arg(opens.size()) + u'|' + opens.join(QStringLiteral("; "));
        out << QStringLiteral("-") << wtr("Move to trash (%1)").arg(n) + QStringLiteral("|gio trash ") + paths.join(u' ');
        return out;
    }
    const QString self = QStringLiteral("wavewm-desktop");
    QStringList out;
    if (it->untrusted) {
        // chmod mijenja samo atribut fajla; dodir foldera javi promjenu pa se ikonica osvježi
        out << wtr("Allow launching") + QStringLiteral("|chmod +x ") + shq(it->path) + QStringLiteral(" && touch ") + shq(QFileInfo(it->path).absolutePath());
    } else {
        QStringList open{it->program};
        open += it->args;
        for (QString& a : open) a = shq(a);
        out << wtr("Open") + u'|' + open.join(u' ');
    }
    out << wtr("Rename…  (F2)") + u'|' + self + QStringLiteral(" --rename ") + shq(it->id)
        << QStringLiteral("-")
        << wtr("Move to trash") + QStringLiteral("|gio trash ") + shq(it->path)
        << QStringLiteral("-")
        << wtr("Properties") + u'|' + self + QStringLiteral(" --properties ") + shq(it->id);
    return out;
}

void DesktopBackend::openItemMenu(const QString& id) {
    const QStringList entries = itemMenuEntries(id);
    if (entries.isEmpty()) return;
    closeMenu();
    QStringList args;
    for (const QString& e : entries) args << QStringLiteral("--entry") << e;
    QProcess::startDetached(QStringLiteral("wavewm-menu"), args);
}

// ── izbor ────────────────────────────────────────────────────────────────────

void DesktopBackend::select(const QString& id, bool toggle) {
    if (!find(id)) return;
    QStringList next = m_selection;
    if (toggle) {
        if (next.contains(id)) next.removeAll(id);
        else next << id;
    } else {
        next = {id};
    }
    if (next == m_selection) return;
    m_selection = next;
    emit selectionChanged();
}

void DesktopBackend::selectAll() {
    QStringList all;
    for (const Item& it : m_items) all << it.id;
    if (all == m_selection) return;
    m_selection = all;
    emit selectionChanged();
}

void DesktopBackend::clearSelection() {
    if (m_selection.isEmpty()) return;
    m_selection.clear();
    emit selectionChanged();
}

void DesktopBackend::activateSelection() {
    for (const QString& id : m_selection)
        if (const Item* it = find(id); it && !it->untrusted) QProcess::startDetached(it->program, it->args);
}

void DesktopBackend::trashSelection() {
    QStringList args{QStringLiteral("trash")};
    for (const QString& id : m_selection)
        if (const Item* it = find(id)) args << it->path;
    if (args.size() > 1) QProcess::startDetached(QStringLiteral("gio"), args);
}

// ── preimenovanje ───────────────────────────────────────────────────────────

namespace {

/// `Name=` u [Desktop Entry] dobija novu vrijednost, a prevedena imena (`Name[sr]=`…) se uklanjaju
/// da novo ime važi u svakom jeziku. Ostatak fajla ostaje kakav jeste.
QString withDesktopName(const QString& text, const QString& name) {
    QStringList out;
    bool inEntry = false, done = false;
    const QStringList lines = text.split(u'\n');
    for (int i = 0; i < lines.size(); ++i) {
        const QString& line = lines[i];
        const QString t = line.trimmed();
        if (t.startsWith(u'[')) {
            if (inEntry && !done) { out << QStringLiteral("Name=") + name; done = true; }
            inEntry = (t == QLatin1String("[Desktop Entry]"));
        } else if (inEntry) {
            const QString key = t.section(u'=', 0, 0).trimmed();
            if (key == QLatin1String("Name")) {
                if (!done) { out << QStringLiteral("Name=") + name; done = true; }
                continue;
            }
            if (key.startsWith(QLatin1String("Name["))) continue;
        }
        out << line;
    }
    if (inEntry && !done) {
        while (!out.isEmpty() && out.last().isEmpty()) out.removeLast();
        out << QStringLiteral("Name=") + name << QString();
    }
    return out.join(u'\n');
}

}  // namespace

QString DesktopBackend::editableName(const QString& id) const {
    const Item* it = find(id);
    return it ? it->name : QString();
}

QString DesktopBackend::rename(const QString& id, const QString& newNameIn) {
    const Item* it = find(id);
    if (!it) return wtr("The icon no longer exists.");
    const QString name = newNameIn.trimmed();
    if (name.isEmpty()) return wtr("The name cannot be empty.");
    if (name == it->name) return {};
    const bool launcher = id.endsWith(QLatin1String(".desktop")) && !it->untrusted && !it->dir;
    if (launcher) {
        // pokretač: mijenja se ime koje prikazuje, a fajl ostaje isti (kao u GNOME-u i KDE-u)
        if (name.contains(u'\n')) return wtr("The name cannot contain a line break.");
        QFile in(it->path);
        if (!in.open(QIODevice::ReadOnly | QIODevice::Text)) return wtr("The file cannot be read.");
        const QString text = withDesktopName(QString::fromUtf8(in.readAll()), name);
        in.close();
        QSaveFile out(it->path);
        if (!out.open(QIODevice::WriteOnly | QIODevice::Text) || out.write(text.toUtf8()) < 0 || !out.commit())
            return wtr("Writing failed (no permission?).");
        reload();
        return {};
    }
    if (name.contains(u'/')) return wtr("The name cannot contain “/”.");
    if (name == QLatin1String(".") || name == QLatin1String("..")) return wtr("That name is not allowed.");
    const QString target = QFileInfo(it->path).absolutePath() + u'/' + name;
    // promjena samo velikih/malih slova je isti fajl na nekim sistemima: dozvoljena
    if (QFileInfo::exists(target) && name.compare(id, Qt::CaseInsensitive) != 0)
        return wtr("“%1” already exists.").arg(name);
    if (!QFile::rename(it->path, target)) return wtr("Renaming failed (no permission?).");
    // položaj i izbor prelaze na novo ime
    if (m_saved.contains(id)) {
        m_saved.insert(name, m_saved.take(id));
        savePositions();
    }
    const int si = m_selection.indexOf(id);
    if (si >= 0) { m_selection[si] = name; emit selectionChanged(); }
    reload();
    return {};
}

// ── svojstva ────────────────────────────────────────────────────────────────

namespace {

QString humanSize(qint64 bytes) {
    const QLocale loc(QLocale::Serbian, QLocale::LatinScript, QLocale::Serbia);
    return loc.formattedDataSize(bytes, 1, QLocale::DataSizeTraditionalFormat);
}

QString permString(QFileDevice::Permissions p, bool dir) {
    QString s = dir ? QStringLiteral("d") : QStringLiteral("-");
    s += p & QFileDevice::ReadOwner ? u'r' : u'-';
    s += p & QFileDevice::WriteOwner ? u'w' : u'-';
    s += p & QFileDevice::ExeOwner ? u'x' : u'-';
    s += p & QFileDevice::ReadGroup ? u'r' : u'-';
    s += p & QFileDevice::WriteGroup ? u'w' : u'-';
    s += p & QFileDevice::ExeGroup ? u'x' : u'-';
    s += p & QFileDevice::ReadOther ? u'r' : u'-';
    s += p & QFileDevice::WriteOther ? u'w' : u'-';
    s += p & QFileDevice::ExeOther ? u'x' : u'-';
    return s;
}

QString when(const QDateTime& t) {
    return t.isValid() ? t.toLocalTime().toString(wtr("yyyy-MM-dd HH:mm")) : QStringLiteral("—");
}

}  // namespace

QVariantMap DesktopBackend::properties(const QString& id) const {
    const Item* it = find(id);
    if (!it) return {};
    const QFileInfo fi(it->path);
    QVariantMap m;
    m.insert(QStringLiteral("id"), it->id);
    m.insert(QStringLiteral("name"), it->name);
    m.insert(QStringLiteral("icon"), it->icon);
    m.insert(QStringLiteral("fileName"), fi.fileName());
    m.insert(QStringLiteral("path"), fi.absoluteFilePath());
    m.insert(QStringLiteral("folder"), fi.absolutePath());
    m.insert(QStringLiteral("modified"), when(fi.lastModified()));
    m.insert(QStringLiteral("created"), when(fi.birthTime()));
    m.insert(QStringLiteral("accessed"), when(fi.lastRead()));
    m.insert(QStringLiteral("owner"), fi.owner().isEmpty() ? QString::number(fi.ownerId()) : fi.owner());
    m.insert(QStringLiteral("group"), fi.group().isEmpty() ? QString::number(fi.groupId()) : fi.group());
    m.insert(QStringLiteral("permissions"), permString(fi.permissions(), fi.isDir()));
    m.insert(QStringLiteral("readable"), fi.isReadable());
    m.insert(QStringLiteral("writable"), fi.isWritable());
    m.insert(QStringLiteral("executable"), fi.isExecutable());
    m.insert(QStringLiteral("dir"), fi.isDir());
    m.insert(QStringLiteral("symlink"), fi.isSymLink());
    m.insert(QStringLiteral("target"), fi.isSymLink() ? fi.symLinkTarget() : QString());
    const bool desktop = fi.suffix() == QLatin1String("desktop") && fi.isFile();
    m.insert(QStringLiteral("launcher"), desktop);
    m.insert(QStringLiteral("untrusted"), it->untrusted);
    if (fi.isDir()) {
        qint64 bytes = 0;
        int files = 0, dirs = 0;
        bool capped = false;
        QDirIterator di(fi.absoluteFilePath(), QDir::AllEntries | QDir::NoDotAndDotDot | QDir::Hidden | QDir::System,
                        QDirIterator::Subdirectories);
        while (di.hasNext()) {
            di.next();
            const QFileInfo e = di.fileInfo();
            if (e.isDir() && !e.isSymLink()) ++dirs;
            else { ++files; bytes += e.isSymLink() ? 0 : e.size(); }
            if (files + dirs >= 50000) { capped = true; break; }     // ogroman folder: ne blokiraj radnu površinu
        }
        m.insert(QStringLiteral("type"), wtr("Folder"));
        const QString counts = wtr("%1 files, %2 folders").arg(files).arg(dirs);
        m.insert(QStringLiteral("size"), capped ? wtr("more than %1").arg(humanSize(bytes)) : humanSize(bytes));
        m.insert(QStringLiteral("contents"), capped ? wtr("more than %1").arg(counts) : counts);
    } else {
        const QMimeType mt = QMimeDatabase().mimeTypeForFile(fi);
        m.insert(QStringLiteral("type"), desktop ? wtr("Application launcher (.desktop)")
                                                 : (mt.comment().isEmpty() ? mt.name() : mt.comment()));
        m.insert(QStringLiteral("mime"), mt.name());
        m.insert(QStringLiteral("size"), fi.size() < 1024 ? QStringLiteral("%1 B").arg(fi.size())
                 : QStringLiteral("%1 (%2 B)").arg(humanSize(fi.size()), QLocale().toString(fi.size())));
    }
    if (desktop) {
        const DesktopEntry e = desktopentry::parseFile(fi.absoluteFilePath(), QLocale().name().section(u'_', 0, 0));
        QFile f(fi.absoluteFilePath());
        QString comment, rawExec;
        if (f.open(QIODevice::ReadOnly | QIODevice::Text)) {
            for (const QString& line : QString::fromUtf8(f.readAll()).split(u'\n')) {
                const QString t = line.trimmed();
                if (t.startsWith(QLatin1String("Comment=")) && comment.isEmpty()) comment = t.mid(8);
                if (t.startsWith(QLatin1String("Exec=")) && rawExec.isEmpty()) rawExec = t.mid(5);
            }
        }
        m.insert(QStringLiteral("command"), rawExec);
        m.insert(QStringLiteral("comment"), comment);
        m.insert(QStringLiteral("terminal"), e.terminal);
        m.insert(QStringLiteral("appName"), e.name);
    }
    return m;
}

bool DesktopBackend::setExecutable(const QString& id, bool on) {
    const Item* it = find(id);
    if (!it || it->dir) return false;
    QFile f(it->path);
    QFileDevice::Permissions p = f.permissions();
    const QFileDevice::Permissions x = QFileDevice::ExeOwner | QFileDevice::ExeUser;
    p = on ? (p | x) : (p & ~x);
    if (!f.setPermissions(p)) return false;
    reload();
    return true;
}

void DesktopBackend::handleCommand(const QString& cmd, const QString& id) {
    if (!find(id)) return;
    if (!m_selection.contains(id)) { m_selection = {id}; emit selectionChanged(); }
    if (cmd == QLatin1String("rename")) emit renameRequested(id);
    else if (cmd == QLatin1String("properties")) emit propertiesRequested(id);
}

void DesktopBackend::activate(const QString& id) {
    for (const Item& it : m_items) {
        if (it.id == id) {
            if (it.untrusted) { openItemMenu(id); return; }     // nudi „Dozvoli pokretanje“
            QProcess::startDetached(it.program, it.args);
            return;
        }
    }
}

// ── ekrani i prozori ─────────────────────────────────────────────────────────

void DesktopBackend::updateScreens() {
    if (!qGuiApp) return;
    m_screens.clear();
    QScreen* primary = QGuiApplication::primaryScreen();
    for (QScreen* s : QGuiApplication::screens()) {
        const QRect g = s->geometry(), a = s->availableGeometry();
        m_screens.push_back(QVariantMap{{QStringLiteral("name"), s->name()},
                                        {QStringLiteral("x"), g.x()}, {QStringLiteral("y"), g.y()},
                                        {QStringLiteral("w"), g.width()}, {QStringLiteral("h"), g.height()},
                                        {QStringLiteral("ax"), a.x() - g.x()}, {QStringLiteral("ay"), a.y() - g.y()},
                                        {QStringLiteral("aw"), a.width()}, {QStringLiteral("ah"), a.height()},
                                        {QStringLiteral("primary"), s == primary}});
        if (s == primary && m_useScreens) {
            m_areaRect = QRect(a.x() - g.x(), a.y() - g.y(), a.width(), a.height());
            if (m_area != a.size()) {
                m_area = a.size();
                layout();
                emit itemsChanged();
            }
        }
        // WM objavljuje _NET_WORKAREA tek kad panel krene: osluškuj promjenu površine
        if (!m_watchedScreens.contains(s)) {
            m_watchedScreens.insert(s);
            connect(s, &QScreen::availableGeometryChanged, this, [this] { updateScreens(); });
            connect(s, &QScreen::geometryChanged, this, [this] { updateScreens(); });
            connect(s, &QObject::destroyed, this, [this, s] { m_watchedScreens.remove(s); });
        }
    }
    emit screensChanged();
}

void DesktopBackend::prepareWindow(QQuickWindow* w) {
    if (!w) return;
    w->create();
    if (QGuiApplication::platformName() != QLatin1String("xcb")) return;
    // Qt nema vlastitu zastavicu za _NET_WM_WINDOW_TYPE_DESKTOP, pa se postavlja xprop-om prije prikaza.
    QProcess::execute(QStringLiteral("xprop"),
                      {QStringLiteral("-id"), QString::number(w->winId()), QStringLiteral("-f"),
                       QStringLiteral("_NET_WM_WINDOW_TYPE"), QStringLiteral("32a"), QStringLiteral("-set"),
                       QStringLiteral("_NET_WM_WINDOW_TYPE"), QStringLiteral("_NET_WM_WINDOW_TYPE_DESKTOP")});
}

void DesktopBackend::setEditRect(int x, int y, int w, int h) {
    const QRect r = (w > 0 && h > 0) ? QRect(x, y, w, h) : QRect();
    if (r == m_editRect) return;
    m_editRect = r;
    emit draggingChanged();          // QML na to osvježava masku prozora
}

void DesktopBackend::updateMask(QQuickWindow* w, bool primary, bool backdropShown) {
    if (!w) return;
    if (backdropShown || !primary) {       // pozadinu crtamo mi, pa prozor pokriva cijeli ekran
        w->setMask(QRegion());
        return;
    }
    // Bez pozadine: prozor je vidljiv (i prima klikove) samo preko ikonica, da ne prekrije tuđu pozadinu.
    QRegion r;
    if (m_dragging) {
        r = QRect(m_areaRect.topLeft(), m_area);
    } else {
        for (const Item& it : m_items) r += QRect(m_areaRect.topLeft() + it.pos, QSize(cellWidth(), cellHeight()));
        r += widgetRegion().translated(m_areaRect.topLeft());
        if (!m_editRect.isEmpty()) r += m_editRect.translated(m_areaRect.topLeft());   // polje za preimenovanje
        if (r.isEmpty()) r = QRect(0, 0, 1, 1);
    }
    w->setMask(r);
}

// ── widgeti ──────────────────────────────────────────────────────────────────

void DesktopBackend::setWidgetRects(const QVariantList& rects) {
    QList<QRect> list;
    for (const QVariant& v : rects) {
        const QVariantMap m = v.toMap();
        const QRect r(m.value(QStringLiteral("x")).toInt(), m.value(QStringLiteral("y")).toInt(),
                      m.value(QStringLiteral("w")).toInt(), m.value(QStringLiteral("h")).toInt());
        if (r.width() > 0 && r.height() > 0) list << r;
    }
    if (list == m_widgetRects) return;
    m_widgetRects = list;
    emit widgetRectsChanged();      // QML osvježi masku (bez ponovnog pravljenja ikonica)
}

QString DesktopBackend::widgetPositionsPath() const {
    return QFileInfo(m_appearancePath).absolutePath() + QStringLiteral("/widget-positions.json");
}

void DesktopBackend::loadWidgetPositions() {
    QVariantMap next;
    QFile f(widgetPositionsPath());
    if (f.open(QIODevice::ReadOnly)) {
        const QJsonObject o = QJsonDocument::fromJson(f.readAll()).object();
        for (auto it = o.begin(); it != o.end(); ++it) {
            const QJsonArray a = it.value().toArray();
            if (a.size() == 2 && widgetorder::all().contains(it.key()))
                next.insert(it.key(), QVariantMap{{QStringLiteral("x"), a[0].toInt()}, {QStringLiteral("y"), a[1].toInt()}});
        }
    }
    if (next == m_widgetPos) return;
    m_widgetPos = next;
    emit widgetPositionsChanged();
}

void DesktopBackend::setWidgetPosition(const QString& name, int x, int y) {
    if (!widgetorder::all().contains(name)) return;
    m_widgetPos.insert(name, QVariantMap{{QStringLiteral("x"), std::max(0, x)}, {QStringLiteral("y"), std::max(0, y)}});
    QJsonObject o;
    for (auto it = m_widgetPos.cbegin(); it != m_widgetPos.cend(); ++it) {
        const QVariantMap p = it.value().toMap();
        o.insert(it.key(), QJsonArray{p.value(QStringLiteral("x")).toInt(), p.value(QStringLiteral("y")).toInt()});
    }
    QSaveFile f(widgetPositionsPath());
    if (f.open(QIODevice::WriteOnly)) { f.write(QJsonDocument(o).toJson(QJsonDocument::Compact)); f.commit(); }
    emit widgetPositionsChanged();
}

void DesktopBackend::resetWidgetPositions() {
    QFile::remove(widgetPositionsPath());
    if (m_widgetPos.isEmpty()) return;
    m_widgetPos.clear();
    emit widgetPositionsChanged();
}

QRegion DesktopBackend::widgetRegion() const {
    // zaobljeni uglovi: bez pozadine prozor je maskiran, pa maska prati oblik kartice
    QRegion r;
    for (const QRect& rect : m_widgetRects) {
        QPainterPath p;
        p.addRoundedRect(QRectF(rect), 14, 14);
        r += QRegion(p.toFillPolygon().toPolygon());
    }
    return r;
}

void DesktopBackend::setWeatherPath(const QString& p) {
    m_weatherPath = p;
    loadWeather();
}

QVariantMap DesktopBackend::parseWeather(const QByteArray& json, qint64 now) {
    const QJsonDocument doc = QJsonDocument::fromJson(json);
    if (!doc.isObject()) return {};
    QVariantMap m = doc.object().toVariantMap();
    if (!m.contains(QStringLiteral("temp")) || !m.contains(QStringLiteral("city"))) return {};
    const qint64 fetched = m.value(QStringLiteral("fetched")).toLongLong();
    m.insert(QStringLiteral("age"), fetched > 0 ? qMax<qint64>(0, now - fetched) : -1);
    return m;
}

void DesktopBackend::loadWeather() {
    if (m_weatherWatcher) {
        const QStringList old = m_weatherWatcher->files() + m_weatherWatcher->directories();
        if (!old.isEmpty()) m_weatherWatcher->removePaths(old);
        const QString dir = QFileInfo(m_weatherPath).absolutePath();
        QDir().mkpath(dir);
        m_weatherWatcher->addPath(dir);
        if (QFileInfo::exists(m_weatherPath)) m_weatherWatcher->addPath(m_weatherPath);
    }
    QFile f(m_weatherPath);
    QVariantMap w;
    if (f.open(QIODevice::ReadOnly)) w = parseWeather(f.readAll(), QDateTime::currentSecsSinceEpoch());
    if (w == m_weather) return;
    m_weather = w;
    emit weatherChanged();
}

void DesktopBackend::refreshWeather() {
    const QString own = QCoreApplication::applicationDirPath() + QStringLiteral("/wavewm");
    const QString wm = QFileInfo(own).isExecutable() ? own : QStandardPaths::findExecutable(QStringLiteral("wavewm"));
    if (!wm.isEmpty()) QProcess::startDetached(wm, {QStringLiteral("--weather")});
}

void DesktopBackend::loadColors() {
    QString name = m_themeName;
    if (name.isEmpty()) {   // tema iz config.toml ([theme] name)
        QFile cf(QFileInfo(m_appearancePath).absolutePath() + QStringLiteral("/config.toml"));
        if (cf.open(QIODevice::ReadOnly | QIODevice::Text))
            name = minitoml::parse(QString::fromUtf8(cf.readAll())).value(QStringLiteral("theme")).value(QStringLiteral("name")).toString();
    }
    m_colors = polkithelpers::themeColorsNamed(name, m_themeFiles);   // zajedničko sa wavewm-polkit
}

// ── widgeti: sistem, Pomodoro, odbrojavanje ──────────────────────────────────

void DesktopBackend::applyWidgets() {
    m_stats->setActive(m_enabled && m_sysOn);
    m_pomodoro->configure(m_pomoWork, m_pomoBreak, m_pomoLong, m_pomoRounds);
}

QVariantMap DesktopBackend::stats() const { return m_stats->stats(); }
QObject* DesktopBackend::pomodoroObject() const { return m_pomodoro; }
QObject* DesktopBackend::noteObject() const { return m_note; }
QObject* DesktopBackend::todoObject() const { return m_todo; }
QObject* DesktopBackend::teaObject() const { return m_tea; }

QVariantList DesktopBackend::worldTimes() const {
    return worldclock::times(m_worldZones, QDateTime::currentDateTimeUtc());
}

QVariantList DesktopBackend::shiftDays(int count) const {
    QVariantList out;
    const QDate today = QDate::currentDate();
    for (int i = 0; i < std::clamp(count, 1, 31); ++i)
        out << shifts::dayInfo(m_shiftPattern, m_shiftStart, m_shiftOverrides, m_shiftTimes, today.addDays(i), today);
    return out;
}

QVariantMap DesktopBackend::quoteOfDay(int offset) const {
    QStringList list;
    if (m_quoteSource == u"file") {
        QFile f(widgetDataPath(QStringLiteral("quotes.txt")));
        if (f.open(QIODevice::ReadOnly | QIODevice::Text)) list = quotes::parse(QString::fromUtf8(f.readAll()));
    }
    if (list.isEmpty()) list = quotes::builtin();
    return quotes::pick(list, QDate::currentDate(), offset);
}

QStringList DesktopBackend::defaultTeaPresets() {
    // nazivi se upisuju na engleskom i prevode pri prikazu (N_ samo označava tekst za prevod)
    [[maybe_unused]] static const char* const names[] = {N_("Green"), N_("Black"), N_("Herbal"), N_("White"),
                                                         N_("Quote of the day")};
    return {QStringLiteral("Green:3"), QStringLiteral("Black:4"), QStringLiteral("Herbal:6"), QStringLiteral("White:2")};
}

QVariantList DesktopBackend::parseTeaPresets(const QStringList& list) {
    QVariantList out;
    for (const QString& item : list) {
        const int at = item.lastIndexOf(u':');
        if (at <= 0) continue;
        bool ok = false;
        const int min = item.mid(at + 1).trimmed().toInt(&ok);
        const QString name = item.left(at).trimmed();
        if (!ok || min < 1 || min > 240 || name.isEmpty()) continue;
        out << QVariantMap{{QStringLiteral("name"), name}, {QStringLiteral("minutes"), min}};
        if (out.size() == 6) break;
    }
    return out;
}

void DesktopBackend::notifyUser(const QString& title, const QString& body, const QString& app) {
    const QString name = app.isEmpty() ? QStringLiteral("Pomodoro") : app;
    if (name == u"Pomodoro" ? !m_pomoOn : !m_teaOn) return;
    const QStringList args{QStringLiteral("--send"), title, body, QStringLiteral("--icon"), QStringLiteral("alarm-symbolic"),
                           QStringLiteral("--app"), name};
    if (!QProcess::startDetached(QStringLiteral("wavewm-notify"), args))
        QProcess::startDetached(QStringLiteral("notify-send"), {QStringLiteral("-a"), name, title, body});
    // kratak zvuk ako ga sistem ima (libcanberra ili PulseAudio/PipeWire)
    const QString sound = QStringLiteral("/usr/share/sounds/freedesktop/stereo/complete.oga");
    if (!QProcess::startDetached(QStringLiteral("canberra-gtk-play"), {QStringLiteral("-i"), QStringLiteral("complete")})
        && QFileInfo::exists(sound))
        QProcess::startDetached(QStringLiteral("paplay"), {sound});
}

QString DesktopBackend::quoteTitle() const { return wtr(m_quoteTitle.toUtf8().constData()); }

QVariantList DesktopBackend::teaPresets() const {
    QVariantList out;
    for (QVariant v : m_teaPresets) {
        QVariantMap m = v.toMap();
        m[QStringLiteral("name")] = wtr(m.value(QStringLiteral("name")).toString().toUtf8().constData());
        out << m;
    }
    return out;
}
