// settings/src/defaultapps.h — podrazumevani programi (terminal, pretraživač, fajlovi, muzika…).
//
// Sve osim terminala ide u standardni ~/.config/mimeapps.list (XDG MIME Applications): to čitaju
// xdg-open, GTK/GIO, Qt, Firefox, menadžeri fajlova, pa i WaveWM (prečice Super+W / Super+E).
// Terminal nema MIME tip: čuva se u [apps] terminal (appearance.toml) i u ~/.config/xdg-terminals.list.
#pragma once

#include <QList>
#include <QMap>
#include <QString>
#include <QStringList>

#include "desktopentry.h"

namespace defaultapps {

struct Category {
    QString key;          // "browser", "audio"…
    QString label;        // „Web pretraživač“
    QString icon;         // ikona iz teme
    QStringList mimes;    // tipovi koji se uvek postavljaju (prvi je glavni)
    QString prefix;       // "audio/": i svi ostali tipovi te vrste koje program prijavi
    bool terminal = false;
};

QList<Category> categories();
const Category* find(const QString& key);

/// Programi koji otvaraju ovu vrstu (MimeType), za terminal Categories=TerminalEmulator.
QList<DesktopEntry> candidates(const Category& c, const QList<DesktopEntry>& all);

/// Koje tipove upisati za izabrani program.
QStringList typesToSet(const Category& c, const DesktopEntry& app);

/// Programi iz [Default Applications] za tip (redom).
QStringList defaultsIn(const QString& mimeappsText, const QString& mime);

/// Trenutni izbor: prvi program iz mimeapps.list (po prioritetu fajlova) koji je instaliran.
QString current(const Category& c, const QStringList& mimeappsTexts, const QStringList& installedIds);

/// Upiši izbore (tip → ID programa) u postojeći mimeapps.list: [Default Applications] se menja,
/// u [Added Associations] se program dodaje na početak; ostalo (i komentari) ostaje.
QString mergeMimeapps(const QString& original, const QMap<QString, QString>& choices);

/// Prvi terminal iz xdg-terminals.list; `withTerminal` stavlja izabrani na vrh, ostale zadržava.
QString firstTerminal(const QString& listText);
QString withTerminal(const QString& listText, const QString& id);

/// ~/.config (ili $XDG_CONFIG_HOME) i fajlovi mimeapps.list po prioritetu (XDG spec).
QString configHome();
QStringList mimeappsFiles();

}  // namespace defaultapps
