// Gradovi za svetski sat: IANA zona → ime za prikaz. Lista je za izbor u postavkama; u config ide samo zona,
// a zona koje nema ovde dobija ime iz poslednjeg dela ("America/Sao_Paulo" → "Sao Paulo").
#pragma once
#include <QList>
#include <QPair>
#include <QString>

#include "i18n.h"

namespace worldcities {

inline const QList<QPair<QString, const char*>>& list() {
    static const QList<QPair<QString, const char*>> l = {
        {"Europe/Belgrade", N_("Belgrade")}, {"Europe/London", N_("London")}, {"Europe/Dublin", N_("Dublin")},
        {"Europe/Lisbon", N_("Lisbon")}, {"Europe/Paris", N_("Paris")}, {"Europe/Berlin", N_("Berlin")},
        {"Europe/Vienna", N_("Vienna")}, {"Europe/Zurich", N_("Zurich")}, {"Europe/Rome", N_("Rome")}, {"Europe/Madrid", N_("Madrid")},
        {"Europe/Amsterdam", N_("Amsterdam")}, {"Europe/Stockholm", N_("Stockholm")}, {"Europe/Oslo", N_("Oslo")},
        {"Europe/Warsaw", N_("Warsaw")}, {"Europe/Prague", N_("Prague")}, {"Europe/Budapest", N_("Budapest")},
        {"Europe/Zagreb", N_("Zagreb")}, {"Europe/Ljubljana", N_("Ljubljana")}, {"Europe/Sarajevo", N_("Sarajevo")},
        {"Europe/Podgorica", N_("Podgorica")}, {"Europe/Skopje", N_("Skopje")}, {"Europe/Sofia", N_("Sofia")},
        {"Europe/Bucharest", N_("Bucharest")}, {"Europe/Athens", N_("Athens")}, {"Europe/Istanbul", N_("Istanbul")},
        {"Europe/Kyiv", N_("Kyiv")}, {"Europe/Moscow", N_("Moscow")}, {"Asia/Dubai", N_("Dubai")}, {"Asia/Kolkata", N_("Delhi")},
        {"Asia/Bangkok", N_("Bangkok")}, {"Asia/Singapore", N_("Singapore")}, {"Asia/Shanghai", N_("Beijing")},
        {"Asia/Hong_Kong", N_("Hong Kong")}, {"Asia/Tokyo", N_("Tokyo")}, {"Asia/Seoul", N_("Seoul")},
        {"Australia/Sydney", N_("Sydney")}, {"Australia/Perth", N_("Perth")}, {"Pacific/Auckland", N_("Auckland")},
        {"Africa/Cairo", N_("Cairo")}, {"Africa/Johannesburg", N_("Johannesburg")}, {"America/New_York", N_("New York")},
        {"America/Toronto", N_("Toronto")}, {"America/Chicago", N_("Chicago")}, {"America/Denver", N_("Denver")},
        {"America/Los_Angeles", N_("Los Angeles")}, {"America/Vancouver", N_("Vancouver")}, {"America/Mexico_City", N_("Mexico City")},
        {"America/Sao_Paulo", N_("Sao Paulo")}, {"America/Argentina/Buenos_Aires", N_("Buenos Aires")}, {"UTC", "UTC"},
    };
    return l;
}

inline QString displayName(const QString& zone) {
    for (const auto& p : list())
        if (p.first == zone) return wtr(p.second);
    QString n = zone.section(u'/', -1);
    n.replace(u'_', u' ');
    return n.isEmpty() ? zone : n;
}

}  // namespace worldcities
