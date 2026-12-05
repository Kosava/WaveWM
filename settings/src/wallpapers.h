// settings/src/wallpapers.h — folderi sa pozadinama: slike i kategorije (ista pravila kao crates/wm-core/src/wallpaper.rs).
#pragma once

#include <QList>
#include <QString>
#include <QStringList>

namespace wallpapers {

/// Ekstenzije koje WM ume da učita (JPEG, PNG, WebP, BMP).
bool isImage(const QString& path);

/// `~/…` → $HOME/…
QString expandHome(const QString& p);

/// Sve slike u folderu i podfolderima (do 4 nivoa), bez skrivenih, sortirano kao u WM-u.
/// `limit` > 0: najviše toliko (za sličice).
QStringList imagesIn(const QString& dir, int limit = 0);

struct Category {
    QString label;   // „Priroda / Planine“
    QString path;    // apsolutna putanja foldera
    int count = 0;   // slike, i iz podfoldera
};

/// Kategorije: svaki folder, pa njegovi podfolderi koji imaju slike.
QList<Category> categories(const QStringList& folders);

/// Trenutne slike pozadine iz stanja WM-a (`$XDG_STATE_HOME/wavewm/wallpaper-state`).
QStringList currentImages(const QString& stateFile);

}  // namespace wallpapers
