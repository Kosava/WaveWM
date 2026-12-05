#include "desktopentry.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QHash>
#include <QLocale>

#include "../../common/i18n.h"
#include <QStandardPaths>
#include <algorithm>

namespace desktopentry {

QString cleanExec(const QString& exec) {
    QString out;
    for (int i = 0; i < exec.size(); ++i) {
        if (exec[i] == u'%' && i + 1 < exec.size()) {
            const QChar n = exec[++i];
            if (n == u'%') out += u'%';
            // sva ostala polja (%f %F %u %U %i %c %k %d…) se izbacuju
        } else {
            out += exec[i];
        }
    }
    return out.simplified();
}

DesktopEntry parse(const QString& text, const QString& lang) {
    QHash<QString, QString> kv;
    bool inEntry = false;
    for (const QString& raw : text.split(u'\n')) {
        const QString line = raw.trimmed();
        if (line.isEmpty() || line.startsWith(u'#')) continue;
        if (line.startsWith(u'[')) {
            inEntry = (line == QLatin1String("[Desktop Entry]"));
            continue;
        }
        if (!inEntry) continue;
        const int eq = line.indexOf(u'=');
        if (eq <= 0) continue;
        kv.insert(line.left(eq).trimmed(), line.mid(eq + 1).trimmed());
    }
    DesktopEntry e;
    e.name = kv.value(QStringLiteral("Name"));
    if (!lang.isEmpty()) {
        // "sr_RS@latin" → sr_RS@latin, sr_RS, sr@latin, sr; "pt_BR" → pt_BR, pt (kao Name[..] u specifikaciji)
        const QString base = lang.section(u'@', 0, 0), mod = lang.contains(u'@') ? lang.section(u'@', 1) : QString();
        const QString shortLang = base.section(u'_', 0, 0);
        QStringList keys{lang, base};
        if (!mod.isEmpty()) keys << shortLang + u'@' + mod;
        keys << shortLang;
        keys.removeDuplicates();
        for (const QString& l : std::as_const(keys)) {
            const QString loc = kv.value(QStringLiteral("Name[%1]").arg(l));
            if (!loc.isEmpty()) { e.name = loc; break; }
        }
    }
    const auto list = [&](const char* key) {
        QStringList v = kv.value(QLatin1String(key)).split(u';', Qt::SkipEmptyParts);
        for (QString& s : v) s = s.trimmed();
        v.removeAll(QString());
        return v;
    };
    e.categories = list("Categories");
    e.mimeTypes = list("MimeType");
    e.onlyShowIn = list("OnlyShowIn");
    e.exec = cleanExec(kv.value(QStringLiteral("Exec")));
    e.icon = kv.value(QStringLiteral("Icon"));
    e.terminal = kv.value(QStringLiteral("Terminal")).toLower() == QLatin1String("true");
    e.hidden = kv.value(QStringLiteral("NoDisplay")).toLower() == QLatin1String("true") ||
               kv.value(QStringLiteral("Hidden")).toLower() == QLatin1String("true");
    e.valid = kv.value(QStringLiteral("Type")) == QLatin1String("Application") &&
              !e.name.isEmpty() && !e.exec.isEmpty();
    return e;
}

DesktopEntry parseFile(const QString& path, const QString& lang) {
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) return {};
    DesktopEntry e = parse(QString::fromUtf8(f.readAll()), lang);
    e.file = path;
    e.id = QFileInfo(path).fileName();
    return e;
}

QList<DesktopEntry> installed(const QStringList& dirsIn) {
    QStringList dirs = dirsIn;
    if (dirs.isEmpty()) {
        for (const QString& d : QStandardPaths::standardLocations(QStandardPaths::ApplicationsLocation))
            dirs << d;
    }
    // "sr" ili "sr@latin" (LANG=sr_RS.UTF-8@latin): latinični prevod ima prednost
    QString lang = QLocale().name().section(u'_', 0, 0);
    const QByteArray envLang = qgetenv("LC_ALL").isEmpty() ? (qgetenv("LC_MESSAGES").isEmpty() ? qgetenv("LANG") : qgetenv("LC_MESSAGES")) : qgetenv("LC_ALL");
    if (envLang.contains("@")) lang += u'@' + QString::fromLatin1(envLang.mid(envLang.indexOf('@') + 1));
    // jezik izabran u WaveWM postavkama ima prednost nad sistemskim („Automatski“ = sistemski)
    const QString chosen = wavei18n::explicitLanguage();
    if (!chosen.isEmpty() && wavei18n::normalize(lang) != chosen) lang = chosen;
    QList<DesktopEntry> out;
    QHash<QString, bool> seen;   // isti ID iz bližeg foldera ima prednost
    for (const QString& dir : dirs) {
        const auto files = QDir(dir).entryInfoList({QStringLiteral("*.desktop")}, QDir::Files);
        for (const QFileInfo& fi : files) {
            if (seen.contains(fi.fileName())) continue;
            seen.insert(fi.fileName(), true);
            const DesktopEntry e = parseFile(fi.absoluteFilePath(), lang);
            // OnlyShowIn=GNOME; i slično: nije za WaveWM
            if (!e.onlyShowIn.isEmpty() && !e.onlyShowIn.contains(QLatin1String("WaveWM"))) continue;
            if (e.valid && !e.hidden) out << e;
        }
    }
    std::sort(out.begin(), out.end(), [](const DesktopEntry& a, const DesktopEntry& b) {
        return a.name.compare(b.name, Qt::CaseInsensitive) < 0;
    });
    return out;
}

QString launchCommand(const DesktopEntry& e) {
    if (e.exec.isEmpty()) return {};
    if (!e.terminal) return e.exec;
    QString quoted = e.exec;
    quoted.replace(u'\'', QStringLiteral("'\\''"));
    return QStringLiteral("for t in \"$TERMINAL\" alacritty kitty foot xterm; do "
                          "[ -n \"$t\" ] && command -v \"$t\" >/dev/null 2>&1 && exec \"$t\" -e sh -c '%1'; done")
        .arg(quoted);
}

}  // namespace desktopentry
