// desktop/src/iconlayout.h — čist raspored ikonica (bez Qt Quick-a, pa se može testirati).
#pragma once

#include <QList>
#include <QPoint>
#include <QRect>
#include <QSize>

namespace iconlayout {

/// Koliko redova staje u visinu `areaH` (najmanje 1).
int rowsFor(int areaH, int cellH, int margin);

/// Mreža: puni se odozgo prema dolje, pa sljedeća kolona (kao na klasičnim desktopima).
/// Vraća gornji lijevi ugao svake ćelije.
QList<QPoint> grid(int count, QSize cell, QSize area, int margin);

/// Drži ikonicu unutar površine (ako je veća od površine, ostaje uz gornji lijevi ugao).
QPoint clamp(QPoint p, QSize item, QSize area);

/// Prva slobodna ćelija mreže koja ne dodiruje nijedan zauzeti pravougaonik.
/// Kad je sve puno, ćelije se slažu kaskadno da ikonice ostanu vidljive.
QPoint firstFree(QSize cell, QSize area, int margin, const QList<QRect>& occupied);

}  // namespace iconlayout
