#include "polkithelpers.h"
#include "../../common/i18n.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>

#include <algorithm>

#include "minitoml.h"

namespace polkithelpers {

QList<Identity> orderIdentities(QList<Identity> ids, uint currentUid) {
    std::stable_sort(ids.begin(), ids.end(), [currentUid](const Identity& a, const Identity& b) {
        auto rank = [currentUid](const Identity& i) { return i.uid == currentUid ? 0 : (i.uid == 0 ? 2 : 1); };
        if (rank(a) != rank(b)) return rank(a) < rank(b);
        return a.user < b.user;
    });
    return ids;
}

static QString readCmdline(const QString& procRoot, const QString& pid) {
    bool ok = false;
    const qint64 n = pid.toLongLong(&ok);
    if (!ok || n <= 0) return {};
    QFile f(procRoot + u'/' + QString::number(n) + QStringLiteral("/cmdline"));
    if (!f.open(QIODevice::ReadOnly)) return {};
    QByteArray raw = f.read(4096);
    while (raw.endsWith('\0')) raw.chop(1);
    QStringList parts;
    for (const QByteArray& p : raw.split('\0')) parts << QString::fromLocal8Bit(p);
    return parts.join(u' ').trimmed();
}

QString callerDescription(const QMap<QString, QString>& details, const QString& procRoot) {
    // pkexec sam šalje šta pokreće; to je najtačnije
    for (const char* key : {"command_line", "program"}) {
        const QString v = details.value(QString::fromLatin1(key)).trimmed();
        if (!v.isEmpty()) return v;
    }
    for (const char* key : {"polkit.subject-pid", "polkit.caller-pid"}) {
        const QString pid = details.value(QString::fromLatin1(key));
        const QString line = readCmdline(procRoot, pid);
        if (!line.isEmpty()) return QStringLiteral("[%1] %2").arg(pid.trimmed(), line);
    }
    return {};
}

QString translatePrompt(const QString& prompt) {
    const QString p = prompt.trimmed();
    if (p.isEmpty() || p.compare(QLatin1String("Password:"), Qt::CaseInsensitive) == 0
        || p.compare(QLatin1String("Password"), Qt::CaseInsensitive) == 0)
        return wtr("Password");
    if (p.contains(QLatin1String("Authentication failure"), Qt::CaseInsensitive)) return wtr("Wrong password");
    if (p.contains(QLatin1String("account is locked"), Qt::CaseInsensitive) || p.contains(QLatin1String("locked"), Qt::CaseInsensitive))
        return wtr("The account is temporarily locked after too many failed attempts: %1").arg(p);
    return p;
}

QString avatarPath(const QString& user, const QString& home, const QString& accountsDir) {
    // isto kao wavewm-lock: ~/.face, ~/.face.icon, AccountsService
    QStringList paths;
    if (!home.isEmpty()) paths << home + QStringLiteral("/.face") << home + QStringLiteral("/.face.icon");
    if (!user.isEmpty()) paths << accountsDir + u'/' + user;
    for (const QString& p : paths) {
        QFileInfo fi(p);
        if (fi.isFile() && fi.isReadable() && fi.size() > 0) return fi.absoluteFilePath();
    }
    return {};
}

QString defaultAppearancePath() {
    const QString cfg = qEnvironmentVariable("XDG_CONFIG_HOME", QDir::homePath() + QStringLiteral("/.config"));
    return cfg + QStringLiteral("/wavewm/appearance.toml");
}

QStringList defaultThemeFiles() {
    const QString home = QDir::homePath();
    return {QStringLiteral("/usr/share/wavewm/themes.toml"), home + QStringLiteral("/.config/linuxpanel/themes.toml"),
            home + QStringLiteral("/.config/wavewm/themes.toml")};
}

QVariantMap themeColors(const QString& appearancePath, const QStringList& themeFiles) {
    QString name;
    if (QFile f(appearancePath); f.open(QIODevice::ReadOnly | QIODevice::Text))
        name = minitoml::parse(QString::fromUtf8(f.readAll())).value(QString()).value(QStringLiteral("theme")).toString();
    if (name.isEmpty()) {   // tema iz config.toml ([theme] name)
        QFile cf(QFileInfo(appearancePath).absolutePath() + QStringLiteral("/config.toml"));
        if (cf.open(QIODevice::ReadOnly | QIODevice::Text))
            name = minitoml::parse(QString::fromUtf8(cf.readAll())).value(QStringLiteral("theme")).value(QStringLiteral("name")).toString();
    }
    return themeColorsNamed(name, themeFiles);
}

QVariantMap themeColorsNamed(QString name, const QStringList& themeFiles) {
    // podrazumevano: Nordic Light (podrazumevana tema WaveWM-a)
    QVariantMap c{{QStringLiteral("bg"), QStringLiteral("#dee3ec")}, {QStringLiteral("bgAlt"), QStringLiteral("#f7f9fb")},
                  {QStringLiteral("fg"), QStringLiteral("#2e3440")}, {QStringLiteral("dim"), QStringLiteral("#555d6d")},
                  {QStringLiteral("accent"), QStringLiteral("#486384")}, {QStringLiteral("border"), QStringLiteral("#b1c7d3")},
                  {QStringLiteral("danger"), QStringLiteral("#c62839")}, {QStringLiteral("radius"), 10},
                  {QStringLiteral("dark"), false}};
    if (name.isEmpty()) name = QStringLiteral("nordic-light");
    QVariantMap t;
    for (const QString& file : themeFiles) {      // kasniji fajl nadjačava raniji (kao u WM-u)
        QFile f(file);
        if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) continue;
        const auto doc = minitoml::parse(QString::fromUtf8(f.readAll()));
        const QString key = QStringLiteral("themes.") + name;
        if (doc.contains(key)) t = doc.value(key);
    }
    const auto put = [&](const char* from, const char* to) {
        const QString v = t.value(QString::fromLatin1(from)).toString();
        if (v.startsWith(u'#') && (v.size() == 7 || v.size() == 9)) c.insert(QString::fromLatin1(to), v);
    };
    put("bg", "bg"); put("bg_alt", "bgAlt"); put("fg", "fg"); put("fg_dim", "dim"); put("accent", "accent"); put("border", "border");
    put("danger", "danger");
    if (t.contains(QStringLiteral("corner_radius"))) c.insert(QStringLiteral("radius"), qBound(0, t.value(QStringLiteral("corner_radius")).toInt(), 30));
    if (t.contains(QStringLiteral("dark_mode"))) c.insert(QStringLiteral("dark"), t.value(QStringLiteral("dark_mode")).toBool());
    return c;
}

}  // namespace polkithelpers
