// Ugrađene stavke menija desnog klika na radnoj površini; dele ih wavewm-menu i wavewm-settings.
// Format stavke: "Naziv|komanda", "-" je separator. Nazivi su engleski i prevode se pri prikazu (N_).
#pragma once
#include <QString>
#include <QStringList>

#include "i18n.h"

namespace menudefaults {

// nazivi ugrađenih stavki, samo da ih tools/i18n/extract.py nađe (prevode se u menuitems.cpp pri prikazu)
[[maybe_unused]] static const char* const kLabels[] = {N_("Terminal"), N_("Files"), N_("Settings"), N_("Reload settings"),
                                                       N_("Log out")};

inline QStringList entries() {
    return {
        QStringLiteral("Terminal|rterm"),
        QStringLiteral("Files|xdg-open \"$HOME\""),
        QStringLiteral("-"),
        QStringLiteral("Settings|wavewm-settings"),
        QStringLiteral("Reload settings|pkill -HUP -x wavewm"),
        QStringLiteral("-"),
        QStringLiteral("Log out|pkill -TERM -x wavewm"),
    };
}

}  // namespace menudefaults
