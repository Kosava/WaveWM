#include "iconprovider.h"

#include <QColor>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QFont>
#include <QIcon>
#include <QPainter>
#include <QSettings>
#include <QUrl>

QPixmap IconProvider::requestPixmap(const QString& rawId, QSize* size, const QSize& requestedSize) {
    QString id = QUrl::fromPercentEncoding(rawId.toUtf8());
    const int px = requestedSize.width() > 0 ? requestedSize.width() : 64;
    // "strict:ime" — bez zamjene: ako tema nema ikonu, slika je prazna (QML tada crta svoj simbol)
    const bool strict = id.startsWith(QLatin1String("strict:"));
    if (strict) {
        id = id.mid(7);
        QIcon icon = QIcon::fromTheme(id);
        QPixmap pm = icon.isNull() ? QPixmap() : icon.pixmap(QSize(px, px));
        if (size) *size = pm.size();
        return pm;
    }
    QIcon icon;
    if (id.startsWith(u'/')) {
        if (QFileInfo::exists(id)) icon = QIcon(id);
    } else {
        // "specifična,generička,…": prva koju tema ima
        for (const QString& name : id.split(u',', Qt::SkipEmptyParts)) {
            icon = QIcon::fromTheme(name.trimmed());
            if (!icon.isNull()) break;
        }
    }
    if (icon.isNull()) icon = QIcon::fromTheme(QStringLiteral("application-x-executable"));
    QPixmap pm = icon.isNull() ? QPixmap() : icon.pixmap(QSize(px, px));
    if (pm.isNull()) {
        // nema ikonice nigdje: obojeni kvadrat s prvim slovom, da ikonica nikad ne bude prazna
        pm = QPixmap(px, px);
        pm.fill(Qt::transparent);
        QPainter p(&pm);
        p.setRenderHint(QPainter::Antialiasing);
        const QString first = id.split(u',').value(0);
        const QString base = QFileInfo(first).completeBaseName().isEmpty() ? first : QFileInfo(first).completeBaseName();
        p.setBrush(QColor::fromHsv(static_cast<int>(qHash(base) % 360), 120, 200));
        p.setPen(Qt::NoPen);
        p.drawRoundedRect(QRectF(px * 0.08, px * 0.08, px * 0.84, px * 0.84), px * 0.2, px * 0.2);
        p.setPen(Qt::white);
        QFont f;
        f.setPixelSize(px / 2);
        f.setBold(true);
        p.setFont(f);
        p.drawText(QRect(0, 0, px, px), Qt::AlignCenter, base.left(1).toUpper());
    }
    if (size) *size = pm.size();
    return pm;
}

void IconProvider::pickIconTheme() {
    QString name = QIcon::themeName();
    const QString envTheme = qEnvironmentVariable("WAVEWM_ICON_THEME");
    if (!envTheme.isEmpty()) {
        QIcon::setThemeName(envTheme);
        return;
    }
    // GTK postavka je najčešće ono što korisnik zaista koristi na Arch/X11
    for (const QString& f : {QDir::homePath() + QStringLiteral("/.config/gtk-3.0/settings.ini"),
                             QDir::homePath() + QStringLiteral("/.config/gtk-4.0/settings.ini")}) {
        QSettings s(f, QSettings::IniFormat);
        const QString t = s.value(QStringLiteral("Settings/gtk-icon-theme-name")).toString().trimmed();
        if (!t.isEmpty()) { QIcon::setThemeName(t); return; }
    }
    if (!name.isEmpty() && name != QLatin1String("hicolor")) return;
    for (const QString& t : {QStringLiteral("Adwaita"), QStringLiteral("Papirus"), QStringLiteral("breeze"),
                             QStringLiteral("gnome"), QStringLiteral("Humanity")}) {
        for (const QString& root : QIcon::themeSearchPaths()) {
            if (QDir(root + u'/' + t).exists()) { QIcon::setThemeName(t); return; }
        }
    }
}
