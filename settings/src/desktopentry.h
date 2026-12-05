// settings/src/desktopentry.h — čitanje freedesktop .desktop fajlova (dijele ga postavke i ikonice).
#pragma once

#include <QList>
#include <QString>
#include <QStringList>

struct DesktopEntry {
    QString file;       // putanja do .desktop fajla
    QString name;
    QString exec;       // Exec sa već uklonjenim %f, %U… poljima
    QString icon;       // ime iz teme ili apsolutna putanja
    bool terminal = false;
    QStringList categories;   // Categories=AudioVideo;Player; …
    QStringList mimeTypes;    // MimeType=audio/mpeg;audio/flac; … (koje fajlove program otvara)
    QString id;               // ime .desktop fajla (npr. "firefox.desktop") — ključ u mimeapps.list
    QStringList onlyShowIn;   // OnlyShowIn=GNOME; … (prazno = svuda)
    bool hidden = false;   // NoDisplay=true ili Hidden=true
    bool valid = false;    // ima Name i Exec i Type=Application
};

namespace desktopentry {

/// Čita [Desktop Entry] iz teksta. `lang` je npr. "sr" (za Name[sr]); prazno = samo Name.
DesktopEntry parse(const QString& text, const QString& lang = {});
DesktopEntry parseFile(const QString& path, const QString& lang = {});

/// "firefox %u" → "firefox"; "%%" ostaje "%".
QString cleanExec(const QString& exec);

/// Svi instalirani programi (XDG_DATA_DIRS/applications), bez skrivenih, sortirani po imenu.
QList<DesktopEntry> installed(const QStringList& dirs = {});

/// Komanda za pokretanje (uz terminal ako je Terminal=true). Prazno ako nema Exec.
QString launchCommand(const DesktopEntry& e);

}  // namespace desktopentry
