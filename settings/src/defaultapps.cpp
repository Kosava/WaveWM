#include "defaultapps.h"

#include <QDir>
#include <QSet>
#include <QStandardPaths>
#include "../../common/i18n.h"

namespace defaultapps {

QList<Category> categories() {
    QList<Category> c;
    c << Category{QStringLiteral("terminal"), wtr("Terminal"), QStringLiteral("utilities-terminal"), {}, {}, true};
    c << Category{QStringLiteral("browser"), wtr("Web browser"), QStringLiteral("web-browser"),
                  {QStringLiteral("x-scheme-handler/https"), QStringLiteral("x-scheme-handler/http"),
                   QStringLiteral("text/html"), QStringLiteral("application/xhtml+xml")}, {}};
    c << Category{QStringLiteral("files"), wtr("File manager"), QStringLiteral("system-file-manager"),
                  {QStringLiteral("inode/directory")}, {}};
    c << Category{QStringLiteral("mail"), wtr("Email"), QStringLiteral("internet-mail"),
                  {QStringLiteral("x-scheme-handler/mailto")}, {}};
    c << Category{QStringLiteral("torrent"), wtr("Torrent"), QStringLiteral("application-x-bittorrent"),
                  {QStringLiteral("application/x-bittorrent"), QStringLiteral("x-scheme-handler/magnet")}, {}};
    c << Category{QStringLiteral("audio"), wtr("Music (audio files)"), QStringLiteral("audio-x-generic"),
                  {QStringLiteral("audio/mpeg"), QStringLiteral("audio/flac"), QStringLiteral("audio/ogg"),
                   QStringLiteral("audio/x-vorbis+ogg"), QStringLiteral("audio/x-opus+ogg"), QStringLiteral("audio/x-wav"),
                   QStringLiteral("audio/mp4"), QStringLiteral("audio/aac"), QStringLiteral("audio/x-m4a"),
                   QStringLiteral("audio/x-mpegurl")}, QStringLiteral("audio/")};
    c << Category{QStringLiteral("video"), wtr("Video"), QStringLiteral("video-x-generic"),
                  {QStringLiteral("video/mp4"), QStringLiteral("video/x-matroska"), QStringLiteral("video/webm"),
                   QStringLiteral("video/x-msvideo"), QStringLiteral("video/quicktime"), QStringLiteral("video/mpeg"),
                   QStringLiteral("video/ogg"), QStringLiteral("video/x-flv")}, QStringLiteral("video/")};
    c << Category{QStringLiteral("image"), wtr("Images"), QStringLiteral("image-x-generic"),
                  {QStringLiteral("image/jpeg"), QStringLiteral("image/png"), QStringLiteral("image/gif"),
                   QStringLiteral("image/webp"), QStringLiteral("image/bmp"), QStringLiteral("image/svg+xml"),
                   QStringLiteral("image/tiff")}, QStringLiteral("image/")};
    c << Category{QStringLiteral("text"), wtr("Text editor"), QStringLiteral("accessories-text-editor"),
                  {QStringLiteral("text/plain"), QStringLiteral("text/markdown"), QStringLiteral("application/x-shellscript"),
                   QStringLiteral("text/x-python"), QStringLiteral("application/json"), QStringLiteral("application/toml")}, {}};
    c << Category{QStringLiteral("pdf"), wtr("PDF documents"), QStringLiteral("application-pdf"),
                  {QStringLiteral("application/pdf")}, {}};
    c << Category{QStringLiteral("archive"), wtr("Archives (zip, tar, 7z…)"), QStringLiteral("package-x-generic"),
                  {QStringLiteral("application/zip"), QStringLiteral("application/x-tar"),
                   QStringLiteral("application/x-compressed-tar"), QStringLiteral("application/x-xz-compressed-tar"),
                   QStringLiteral("application/x-bzip2-compressed-tar"), QStringLiteral("application/x-zstd-compressed-tar"),
                   QStringLiteral("application/x-7z-compressed"), QStringLiteral("application/vnd.rar"),
                   QStringLiteral("application/x-rar"), QStringLiteral("application/gzip")}, {}};
    return c;
}

const Category* find(const QString& key) {
    static const QList<Category> all = categories();
    for (const Category& c : all)
        if (c.key == key) return &c;
    return nullptr;
}

static bool handles(const Category& c, const DesktopEntry& e) {
    if (c.terminal) return e.categories.contains(QLatin1String("TerminalEmulator"));
    for (const QString& m : e.mimeTypes) {
        if (c.mimes.contains(m)) return true;
        if (!c.prefix.isEmpty() && m.startsWith(c.prefix)) return true;
    }
    return false;
}

QList<DesktopEntry> candidates(const Category& c, const QList<DesktopEntry>& all) {
    QList<DesktopEntry> out;
    for (const DesktopEntry& e : all)
        if (handles(c, e)) out << e;
    return out;
}

QStringList typesToSet(const Category& c, const DesktopEntry& app) {
    if (c.terminal) return {};
    if (c.prefix.isEmpty()) return c.mimes;     // pretraživač, fajlovi, torrent…: sve vrste te uloge
    // audio/video/slike: glavni tip, poznati tipovi koje program prijavi i svi ostali njegovi tipovi te vrste
    QStringList out{c.mimes.first()};
    for (const QString& m : c.mimes)
        if (app.mimeTypes.contains(m) && !out.contains(m)) out << m;
    for (const QString& m : app.mimeTypes)
        if (m.startsWith(c.prefix) && !out.contains(m)) out << m;
    return out;
}

QStringList defaultsIn(const QString& text, const QString& mime) {
    bool in = false;
    for (const QString& raw : text.split(u'\n')) {
        const QString t = raw.trimmed();
        if (t.startsWith(u'[')) { in = t == QLatin1String("[Default Applications]"); continue; }
        if (!in) continue;
        const int eq = t.indexOf(u'=');
        if (eq > 0 && t.left(eq).trimmed() == mime) {
            QStringList ids;
            for (const QString& id : t.mid(eq + 1).split(u';'))
                if (!id.trimmed().isEmpty()) ids << id.trimmed();
            return ids;
        }
    }
    return {};
}

QString current(const Category& c, const QStringList& texts, const QStringList& installedIds) {
    for (const QString& mime : c.mimes)
        for (const QString& text : texts)
            for (const QString& id : defaultsIn(text, mime))
                if (installedIds.contains(id)) return id;
    return {};
}

QString mergeMimeapps(const QString& original, const QMap<QString, QString>& choices) {
    if (choices.isEmpty()) return original;
    QStringList lines = original.split(u'\n');
    if (!lines.isEmpty() && lines.last().isEmpty()) lines.removeLast();

    // jedan prolaz po odeljku: postojeći ključevi se menjaju na mestu, novi idu na kraj odeljka
    auto apply = [&](const QString& section, bool replace) {
        QSet<QString> done;
        int start = -1, end = lines.size();
        for (int i = 0; i < lines.size(); ++i) {
            const QString t = lines[i].trimmed();
            if (t.startsWith(u'[')) {
                if (start >= 0) { end = i; break; }
                if (t == section) start = i;
            }
        }
        if (start < 0) {                         // odeljka nema: dodaje se na kraj
            if (!lines.isEmpty() && !lines.last().trimmed().isEmpty()) lines << QString();
            lines << section;
            start = lines.size() - 1;
            end = lines.size();
        }
        for (int i = start + 1; i < end; ++i) {
            const QString t = lines[i].trimmed();
            const int eq = t.indexOf(u'=');
            if (t.startsWith(u'#') || eq <= 0) continue;
            const QString mime = t.left(eq).trimmed();
            if (!choices.contains(mime)) continue;
            const QString id = choices.value(mime);
            if (replace) {
                lines[i] = mime + u'=' + id + u';';
            } else {
                QStringList ids{id};
                for (const QString& x : t.mid(eq + 1).split(u';'))
                    if (!x.trimmed().isEmpty() && !ids.contains(x.trimmed())) ids << x.trimmed();
                lines[i] = mime + u'=' + ids.join(u';') + u';';
            }
            done.insert(mime);
        }
        int at = end;                            // iza zadnjeg nepraznog reda odeljka
        while (at - 1 > start && lines[at - 1].trimmed().isEmpty()) --at;
        for (auto it = choices.begin(); it != choices.end(); ++it)
            if (!done.contains(it.key())) lines.insert(at++, it.key() + u'=' + it.value() + u';');
    };
    apply(QStringLiteral("[Default Applications]"), true);
    apply(QStringLiteral("[Added Associations]"), false);
    return lines.join(u'\n') + u'\n';
}

QString firstTerminal(const QString& listText) {
    for (const QString& raw : listText.split(u'\n')) {
        QString t = raw.trimmed();
        if (t.isEmpty() || t.startsWith(u'#') || t.startsWith(u'-')) continue;
        if (t.startsWith(u'+')) t = t.mid(1);
        return t;
    }
    return {};
}

QString withTerminal(const QString& listText, const QString& id) {
    QStringList out{id};
    for (const QString& raw : listText.split(u'\n')) {
        const QString t = raw.trimmed();
        if (t.isEmpty()) continue;
        const QString bare = t.startsWith(u'+') ? t.mid(1) : t;
        if (bare == id) continue;
        out << raw;
    }
    return out.join(u'\n') + u'\n';
}

QString configHome() {
    const QString x = qEnvironmentVariable("XDG_CONFIG_HOME");
    return x.isEmpty() ? QDir::homePath() + QStringLiteral("/.config") : x;
}

QStringList mimeappsFiles() {
    QStringList files{configHome() + QStringLiteral("/mimeapps.list")};
    QString dirs = qEnvironmentVariable("XDG_CONFIG_DIRS");
    if (dirs.isEmpty()) dirs = QStringLiteral("/etc/xdg");
    for (const QString& d : dirs.split(u':', Qt::SkipEmptyParts)) files << d + QStringLiteral("/mimeapps.list");
    for (const QString& d : QStandardPaths::standardLocations(QStandardPaths::ApplicationsLocation))
        files << d + QStringLiteral("/mimeapps.list");
    return files;
}

}  // namespace defaultapps
