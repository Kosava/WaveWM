// Redosled widgeta u koloni na radnoj površini ([widgets] order); dele ga wavewm-desktop i wavewm-settings.
#pragma once
#include <QString>
#include <QStringList>
#include <QVariant>

namespace widgetorder {

/// Svi widgeti, podrazumevanim redom.
inline QStringList all() {
    return {QStringLiteral("clock"), QStringLiteral("weather"), QStringLiteral("system"),
            QStringLiteral("pomodoro"), QStringLiteral("countdown"), QStringLiteral("note"), QStringLiteral("todo"),
            QStringLiteral("world"), QStringLiteral("shifts"), QStringLiteral("tea"), QStringLiteral("quote")};
}

/// Lista iz fajla → svih pet tačno jednom: nepoznati i duplikati se izbacuju, oni kojih nema dodaju se na kraj
/// (novi widget iz kasnije verzije se tako pojavi i kod starog `order`).
inline QStringList normalize(const QVariant& v) {
    QStringList out;
    const QStringList known = all();
    for (const QString& s : v.toStringList()) {
        const QString k = s.trimmed().toLower();
        if (known.contains(k) && !out.contains(k)) out << k;
    }
    for (const QString& k : known)
        if (!out.contains(k)) out << k;
    return out;
}

}  // namespace widgetorder
