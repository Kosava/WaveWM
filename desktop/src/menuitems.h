// desktop/src/menuitems.h — stavke menija desnog klika na radnoj površini.
#pragma once

#include <QList>
#include <QString>
#include <QStringList>
#include <QVariantMap>

#include "desktopentry.h"

namespace menuitems {

struct Item {
    QString label;
    QString command;     // prazno za separator i podmeni
    bool separator = false;
    QString icon;        // ime ikone iz teme (programi u kategorijama)
    /// "kategorije" (iz reda "@kategorije": kategorije direktno u meniju) ili "programi" (iz "@programi": podmeni „Programi“)
    QString special;
    QList<Item> children;   // podmeni
};

/// "Naziv|komanda" → stavka; "-" → separator. Neispravni redovi (bez naziva ili komande) se preskaču.
QList<Item> parse(const QStringList& lines);

/// Ugrađene stavke (terminal, fajlovi, postavke, reload, izlaz).
QList<Item> defaults();

/// ~/.config/wavewm/menu.toml (`items = ["Terminal|alacritty", "-", …]`); ako fajla nema ili je prazan, ugrađene.
QList<Item> load(const QString& path, const QString& appearance = {});

QString defaultPath();

/// ~/.config/wavewm/appearance.toml (tamo postavke čuvaju stavke menija).
QString appearancePath();

/// Za QML: lista {label, command, separator, icon, children}.
QVariantList toVariant(const QList<Item>& items);

/// Programi po kategorijama (kao Openbox): Grafika, Internet, Kancelarija… sa programima unutra.
QList<Item> categoryTree(const QList<DesktopEntry>& apps);

/// Zamijeni posebne stavke (@kategorije, @programi) stvarnim programima.
QList<Item> expandSpecials(const QList<Item>& items, const QList<DesktopEntry>& apps);

}  // namespace menuitems
