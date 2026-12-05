#include "wallpapers.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QTextStream>
#include <algorithm>

namespace wallpapers {

namespace {
constexpr int kMaxDepth = 4;
const QStringList kExt = {QStringLiteral("jpg"), QStringLiteral("jpeg"), QStringLiteral("png"),
                          QStringLiteral("webp"), QStringLiteral("bmp")};

void walk(const QString& dir, int depth, QStringList& out) {
    const QFileInfoList entries =
        QDir(dir).entryInfoList(QDir::Files | QDir::Dirs | QDir::NoDotAndDotDot);   // bez skrivenih
    for (const QFileInfo& fi : entries) {
        if (fi.isDir()) {
            if (depth < kMaxDepth) walk(fi.filePath(), depth + 1, out);
        } else if (isImage(fi.fileName())) {
            out << fi.filePath();
        }
    }
}

void sortLikeWm(QStringList& l) {
    std::sort(l.begin(), l.end(), [](const QString& a, const QString& b) { return a.toLower() < b.toLower(); });
}

void walkCategories(const QString& dir, const QString& label, int depth, QList<Category>& out) {
    const int count = static_cast<int>(imagesIn(dir).size());
    if (count == 0) return;
    out << Category{label, QDir::cleanPath(dir), count};
    if (depth >= kMaxDepth) return;
    QStringList subs = QDir(dir).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
    std::sort(subs.begin(), subs.end(), [](const QString& a, const QString& b) { return a.toLower() < b.toLower(); });
    for (const QString& s : subs) walkCategories(dir + u'/' + s, label + QStringLiteral(" / ") + s, depth + 1, out);
}
}  // namespace

bool isImage(const QString& path) {
    return kExt.contains(QFileInfo(path).suffix().toLower());
}

QString expandHome(const QString& p) {
    if (p == QLatin1String("~")) return QDir::homePath();
    if (p.startsWith(QLatin1String("~/"))) return QDir::homePath() + p.mid(1);
    return p;
}

QStringList imagesIn(const QString& dir, int limit) {
    QStringList out;
    if (dir.trimmed().isEmpty()) return out;
    walk(expandHome(dir.trimmed()), 0, out);
    sortLikeWm(out);
    if (limit > 0 && out.size() > limit) out = out.mid(0, limit);
    return out;
}

QList<Category> categories(const QStringList& folders) {
    QList<Category> out;
    for (const QString& f0 : folders) {
        const QString f = expandHome(f0.trimmed());
        if (f.isEmpty()) continue;
        const QString name = QFileInfo(QDir::cleanPath(f)).fileName();
        walkCategories(f, name.isEmpty() ? f : name, 0, out);
    }
    return out;
}

QStringList currentImages(const QString& stateFile) {
    QStringList out;
    QFile f(stateFile);
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) return out;
    QTextStream in(&f);
    while (!in.atEnd()) {
        const QString l = in.readLine();
        if (l.startsWith(QLatin1String("current="))) out << l.mid(8);
    }
    return out;
}

}  // namespace wallpapers
