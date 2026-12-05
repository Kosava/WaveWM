#include "iconlayout.h"

#include <algorithm>

namespace iconlayout {

int rowsFor(int areaH, int cellH, int margin) {
    if (cellH <= 0) return 1;
    return std::max(1, (areaH - margin) / cellH);
}

QList<QPoint> grid(int count, QSize cell, QSize area, int margin) {
    QList<QPoint> out;
    const int rows = rowsFor(area.height(), cell.height(), margin);
    for (int i = 0; i < count; ++i) {
        out << QPoint(margin + (i / rows) * cell.width(), margin + (i % rows) * cell.height());
    }
    return out;
}

QPoint clamp(QPoint p, QSize item, QSize area) {
    const int maxX = std::max(0, area.width() - item.width());
    const int maxY = std::max(0, area.height() - item.height());
    return QPoint(std::clamp(p.x(), 0, maxX), std::clamp(p.y(), 0, maxY));
}

QPoint firstFree(QSize cell, QSize area, int margin, const QList<QRect>& occupied) {
    const int rows = rowsFor(area.height(), cell.height(), margin);
    const int cols = std::max(1, (area.width() - margin) / std::max(1, cell.width()));
    for (int i = 0; i < rows * cols; ++i) {
        const QRect r(QPoint(margin + (i / rows) * cell.width(), margin + (i % rows) * cell.height()), cell);
        bool free = true;
        for (const QRect& o : occupied) {
            if (o.intersects(r)) { free = false; break; }
        }
        if (free) return r.topLeft();
    }
    const int n = static_cast<int>(occupied.size());
    return clamp(QPoint(margin + (n % 8) * 24, margin + (n % 8) * 24), cell, area);
}

}  // namespace iconlayout
