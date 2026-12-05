#include "shortcuts.h"

#include <tuple>

#include <QCoreApplication>
#include <QRegularExpression>
#include <QSet>
#include <QStringList>
#include <Qt>
#include "../../common/i18n.h"

namespace shortcuts {

namespace {

const QStringList kModOrder = {QStringLiteral("super"), QStringLiteral("ctrl"), QStringLiteral("alt"), QStringLiteral("shift")};

QString modName(const QString& p) {
    if (p == u"super" || p == u"win" || p == u"mod4" || p == u"meta") return QStringLiteral("super");
    if (p == u"ctrl" || p == u"control") return QStringLiteral("ctrl");
    if (p == u"alt" || p == u"mod1") return QStringLiteral("alt");
    if (p == u"shift") return QStringLiteral("shift");
    return {};
}

const QSet<QString>& specialKeys() {
    static const QSet<QString> s = {
        "return", "enter", "space", "tab", "escape", "esc", "backspace", "delete", "del",
        "left", "right", "up", "down", "home", "end", "pageup", "pagedown", "print",
        "xf86audiolowervolume", "xf86audiomute", "xf86audioraisevolume", "xf86audioplay", "xf86audiostop",
        "xf86audioprev", "xf86audionext", "xf86audiomicmute", "xf86monbrightnessup", "xf86monbrightnessdown",
        "xf86audiopause", "minus", "-", "plus", "=", "comma", ",", "period", ".", "grave", "`"};
    return s;
}

bool isFKey(const QString& k) {
    static const QRegularExpression re(QStringLiteral("^f([1-9]|1[0-2])$"));
    return re.match(k).hasMatch();
}

// tasteri koji smeju bez modifikatora (ne kradu kucanje)
bool allowedBare(const QString& k) { return isFKey(k) || k == u"print" || k.startsWith(u"xf86"); }

const QStringList kBuiltin = {"close", "minimize", "maximize", "sticky", "fullscreen", "switcher", "switcher_app", "show_desktop", "lock", "runner", "reload_theme", "wallpaper:next", "quit",
                              "snap:left", "snap:right", "snap:up", "snap:down",
                              "snap:topleft", "snap:topright", "snap:bottomleft", "snap:bottomright",
                              "workspace:next", "workspace:prev",
                              "screenshot:dialog", "screenshot:full", "screenshot:window", "screenshot:area",
                              "record:full", "record:window", "record:area",
                              "app:terminal", "app:browser", "app:files"};

}  // namespace

QString canonicalCombo(const QString& combo) {
    QStringList parts = combo.trimmed().toLower().split(u'+');
    for (QString& p : parts) p = p.trimmed();
    QString key = parts.isEmpty() ? QString() : parts.takeLast();
    if (key.isEmpty()) key = QStringLiteral("+");     // "super++" = Super i taster plus
    bool on[4] = {false, false, false, false};
    QStringList unknown;
    for (const QString& p : parts) {
        if (p.isEmpty()) continue;
        const QString m = modName(p);
        if (m.isEmpty()) { unknown << p; continue; }
        on[kModOrder.indexOf(m)] = true;
    }
    QStringList out;
    for (int i = 0; i < 4; ++i) if (on[i]) out << kModOrder[i];
    out += unknown;
    out << key;
    return out.join(u'+');
}

bool knownKey(const QString& key) {
    const QString k = key.toLower();
    if (k.size() == 1 && ((k[0] >= u'a' && k[0] <= u'z') || (k[0] >= u'0' && k[0] <= u'9'))) return true;
    return isFKey(k) || specialKeys().contains(k);
}

QString validate(const QString& combo, const QString& action) {
    const QString c = canonicalCombo(combo);
    const QStringList parts = c.split(u'+');
    const QString key = c.endsWith(u"++") ? QStringLiteral("+") : parts.last();
    if (combo.trimmed().isEmpty()) return wtr("Type or record a key combination.");
    for (int i = 0; i + 1 < parts.size(); ++i) {
        if (parts[i].isEmpty()) continue;
        if (modName(parts[i]).isEmpty())
            return wtr("Unknown modifier “%1” (allowed: Super, Ctrl, Alt, Shift).").arg(parts[i]);
    }
    if (!knownKey(key))
        return wtr("The WM does not support the key “%1” in shortcuts.").arg(key);
    const bool hasMod = parts.size() > 1;
    if (!hasMod && !allowedBare(key))
        return wtr("Add at least one modifier (Super, Ctrl or Alt); a bare key would block typing.");
    const QString a = action.trimmed();
    if (a.compare(QLatin1String("none"), Qt::CaseInsensitive) == 0) return {};
    if (a.startsWith(u"exec:")) {
        return a.mid(5).trimmed().isEmpty() ? wtr("Enter the command to run.") : QString();
    }
    static const QRegularExpression num(QStringLiteral("^(workspace|moveto):([1-9][0-9]?)$"));
    if (num.match(a).hasMatch() || kBuiltin.contains(a)) return {};
    return wtr("Unknown action “%1”.").arg(a);
}

QString comboFromKey(int key, int mods) {
    QString name;
    if (key >= Qt::Key_A && key <= Qt::Key_Z) name = QString(QChar(u'a' + (key - Qt::Key_A)));
    else if (key >= Qt::Key_0 && key <= Qt::Key_9) name = QString(QChar(u'0' + (key - Qt::Key_0)));
    else if (key >= Qt::Key_F1 && key <= Qt::Key_F12) name = QStringLiteral("f%1").arg(key - Qt::Key_F1 + 1);
    else {
        // Shift+cifra daje simbol (US raspored); vraća se na cifru da bi kombinacija bila "super+shift+1"
        static const QString shifted = QStringLiteral(")!@#$%^&*(");
        static const QList<int> shiftedKeys = {Qt::Key_ParenRight, Qt::Key_Exclam, Qt::Key_At, Qt::Key_NumberSign,
                                               Qt::Key_Dollar, Qt::Key_Percent, Qt::Key_AsciiCircum, Qt::Key_Ampersand,
                                               Qt::Key_Asterisk, Qt::Key_ParenLeft};
        const int si = shiftedKeys.indexOf(key);
        if (si >= 0) {
            name = QString(QChar(u'0' + si));
        } else {
            switch (key) {
            case Qt::Key_Return: case Qt::Key_Enter: name = "return"; break;
            case Qt::Key_Space: name = "space"; break;
            case Qt::Key_Tab: case Qt::Key_Backtab: name = "tab"; break;
            case Qt::Key_Escape: name = "escape"; break;
            case Qt::Key_Backspace: name = "backspace"; break;
            case Qt::Key_Delete: name = "delete"; break;
            case Qt::Key_Left: name = "left"; break;
            case Qt::Key_Right: name = "right"; break;
            case Qt::Key_Up: name = "up"; break;
            case Qt::Key_Down: name = "down"; break;
            case Qt::Key_Home: name = "home"; break;
            case Qt::Key_End: name = "end"; break;
            case Qt::Key_PageUp: name = "pageup"; break;
            case Qt::Key_PageDown: name = "pagedown"; break;
            case Qt::Key_Print: name = "print"; break;
            case Qt::Key_Minus: case Qt::Key_Underscore: name = "minus"; break;
            case Qt::Key_QuoteLeft: case Qt::Key_AsciiTilde: name = "grave"; break;
            case Qt::Key_Equal: case Qt::Key_Plus: name = "plus"; break;
            case Qt::Key_Comma: case Qt::Key_Less: name = "comma"; break;
            case Qt::Key_Period: case Qt::Key_Greater: name = "period"; break;
            case Qt::Key_VolumeUp: name = "xf86audioraisevolume"; break;
            case Qt::Key_VolumeDown: name = "xf86audiolowervolume"; break;
            case Qt::Key_VolumeMute: name = "xf86audiomute"; break;
            case Qt::Key_MediaPlay: name = "xf86audioplay"; break;
            case Qt::Key_MediaPause: name = "xf86audiopause"; break;
            case Qt::Key_MediaStop: name = "xf86audiostop"; break;
            case Qt::Key_MediaPrevious: name = "xf86audioprev"; break;
            case Qt::Key_MediaNext: name = "xf86audionext"; break;
            case Qt::Key_MicMute: name = "xf86audiomicmute"; break;
            case Qt::Key_MonBrightnessUp: name = "xf86monbrightnessup"; break;
            case Qt::Key_MonBrightnessDown: name = "xf86monbrightnessdown"; break;
            default: return {};     // samo modifikator ili nepoznat taster
            }
        }
    }
    QStringList parts;
    if (mods & Qt::MetaModifier) parts << "super";
    if (mods & Qt::ControlModifier) parts << "ctrl";
    if (mods & Qt::AltModifier) parts << "alt";
    if (mods & Qt::ShiftModifier) parts << "shift";
    parts << name;
    return parts.join(u'+');
}

QVariantMap actionParts(const QString& action) {
    const QString a = action.trimmed();
    if (kBuiltin.contains(a)) return {{"kind", a}, {"arg", QString()}};     // i oblika „snap:left“ i „workspace:next“
    for (const QString& kind : {QStringLiteral("exec"), QStringLiteral("workspace"), QStringLiteral("moveto")}) {
        if (a.startsWith(kind + u':')) return {{"kind", kind}, {"arg", a.mid(kind.size() + 1).trimmed()}};
    }
    return {{"kind", a}, {"arg", QString()}};
}

QString actionLabel(const QString& action) {
    const QVariantMap p = actionParts(action);
    const QString kind = p["kind"].toString(), arg = p["arg"].toString();
    if (kind == u"exec") return wtr("Run: %1").arg(arg);
    if (kind == u"workspace") return wtr("Workspace %1").arg(arg);
    if (kind == u"moveto") return wtr("Move window to workspace %1").arg(arg);
    if (kind == u"app:terminal") return wtr("Default terminal");
    if (kind == u"app:browser") return wtr("Default web browser");
    if (kind == u"app:files") return wtr("Default file manager");
    if (kind == u"close") return wtr("Close window");
    if (kind == u"minimize") return wtr("Minimize window");
    if (kind == u"maximize") return wtr("Maximize window");
    if (kind == u"sticky") return wtr("On all workspaces (toggle)");
    if (kind == u"fullscreen") return wtr("Fullscreen");
    if (kind == u"switcher") return wtr("Window switcher");
    if (kind == u"switcher_app") return wtr("Windows of the same application (Alt+`)");
    if (kind == u"show_desktop") return wtr("Show desktop (hide/restore all windows)");
    if (kind == u"lock") return wtr("Lock screen");
    if (kind == u"runner") return wtr("Application launcher");
    if (kind == u"reload_theme") return wtr("Reload theme");
    if (kind == u"wallpaper:next") return wtr("Next wallpaper");
    if (kind == u"quit") return wtr("Log out");
    if (kind == u"snap:left") return wtr("Window to the left half");
    if (kind == u"snap:right") return wtr("Window to the right half");
    if (kind == u"snap:up") return wtr("Maximize (Super+Up)");
    if (kind == u"snap:down") return wtr("Restore / minimize (Super+Down)");
    if (kind == u"snap:topleft") return wtr("Window to the top-left corner");
    if (kind == u"snap:topright") return wtr("Window to the top-right corner");
    if (kind == u"snap:bottomleft") return wtr("Window to the bottom-left corner");
    if (kind == u"snap:bottomright") return wtr("Window to the bottom-right corner");
    if (kind == u"workspace:next") return wtr("Next workspace");
    if (kind == u"workspace:prev") return wtr("Previous workspace");
    if (kind == u"screenshot:dialog") return wtr("Screenshot: choose in a dialog");
    if (kind == u"screenshot:full") return wtr("Screenshot of the whole screen");
    if (kind == u"screenshot:window") return wtr("Screenshot of the active window");
    if (kind == u"screenshot:area") return wtr("Screenshot of an area (select with the mouse)");
    if (kind == u"record:full") return wtr("Screen recording: whole screen (toggle)");
    if (kind == u"record:window") return wtr("Screen recording: active window (toggle)");
    if (kind == u"record:area") return wtr("Screen recording: area (toggle)");
    return action;
}

QString displayCombo(const QString& combo) {
    QStringList out;
    const QString c = canonicalCombo(combo);
    const bool plusKey = c.endsWith(u"++");
    QStringList parts = c.split(u'+');
    if (plusKey) { parts.removeLast(); parts.removeLast(); parts << QStringLiteral("+"); }
    for (QString p : parts) {
        if (p.startsWith(u"xf86")) p = p.mid(4);
        out << (p.size() <= 1 ? p.toUpper() : p.left(1).toUpper() + p.mid(1));
    }
    return out.join(QStringLiteral(" + "));
}

QString legacyDefaultApp(const QString& canonical, const QString& action) {
    // isto kao legacy_default_app u wm-config: stari fiksni programi iz config.toml prate izbor u postavkama
    static const QList<std::tuple<QString, QString, QString>> legacy = {
        {QStringLiteral("super+return"), QStringLiteral("exec:alacritty"), QStringLiteral("app:terminal")},
        {QStringLiteral("super+w"), QStringLiteral("exec:firefox"), QStringLiteral("app:browser")},
        {QStringLiteral("super+e"), QStringLiteral("exec:thunar"), QStringLiteral("app:files")}};
    for (const auto& [combo, old, now] : legacy)
        if (canonicalCombo(combo) == canonical && action.trimmed() == old) return now;
    return action;
}

QList<QPair<QString, QString>> featureDefaults() {
    return {{"super+t", "exec:rterm"}, {"f12", "exec:rterm --dropdown"},
            {"super+left", "snap:left"},   {"super+right", "snap:right"},
            {"super+s", "sticky"},         {"super+up", "snap:up"},       {"super+down", "snap:down"},
            {"ctrl+alt+right", "workspace:next"}, {"ctrl+alt+left", "workspace:prev"},
            {"print", "screenshot:dialog"}, {"alt+print", "screenshot:window"},
            {"shift+print", "screenshot:area"}, {"ctrl+print", "record:full"},
            {"alt+grave", "switcher_app"}, {"super+d", "show_desktop"}, {"super+l", "lock"},
            {"alt+f4", "close"}};
}

QList<QPair<QString, QString>> defaultBindings() {
    QList<QPair<QString, QString>> d = {
        {"super+return", "app:terminal"}, {"super+w", "app:browser"}, {"super+a", "exec:pavucontrol"},
        {"super+e", "app:files"}, {"alt+f2", "runner"}, {"alt+tab", "switcher"},
        {"super+q", "close"}, {"super+f", "fullscreen"}, {"super+h", "minimize"}, {"super+shift+q", "quit"},
        {"xf86audioraisevolume", "exec:pactl set-sink-volume @DEFAULT_SINK@ +5%"},
        {"xf86audiolowervolume", "exec:pactl set-sink-volume @DEFAULT_SINK@ -5%"},
        {"xf86audiomute", "exec:pactl set-sink-mute @DEFAULT_SINK@ toggle"},
        {"xf86monbrightnessup", "exec:brightnessctl set +10%"},
        {"xf86monbrightnessdown", "exec:brightnessctl set 10%-"}};
    for (int n = 1; n <= 4; ++n) {
        d << qMakePair(QStringLiteral("super+%1").arg(n), QStringLiteral("workspace:%1").arg(n));
        d << qMakePair(QStringLiteral("super+shift+%1").arg(n), QStringLiteral("moveto:%1").arg(n));
    }
    d << featureDefaults();
    return d;
}

}  // namespace shortcuts
