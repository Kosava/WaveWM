// Raspored smena ([widgets] shift_pattern, shift_start, shift_times, shift_overrides): ciklus se ponavlja ukrug od
// početnog dana; pojedinačni dani se mogu promeniti (zamena, godišnji odmor, bolovanje).
// Dele ga wavewm-desktop (widget) i wavewm-settings (model rada, kalendar, izuzeci).
//
// Oznaka (`token`) je interni kod koji se čuva u podešavanjima (D, N, J, P, 24, S, O, GO, B) i ne zavisi od
// jezika, pa raspored ostaje isti kad se jezik promeni. Korisnik vidi i kuca prevedenu oznaku (`abbr`):
// engleski D, N, M, A, 24, R, O, V, SL; srpski D, N, J, P, 24, S, O, GO, B; nemački T, N, F, S… (v. po/*.po,
// msgctxt "shift").
#pragma once
#include <QDate>
#include <QList>
#include <QMap>
#include <QRegularExpression>
#include <QString>
#include <QStringList>
#include <QVariantList>
#include <QVariantMap>

#include "i18n.h"

namespace shifts {

struct Kind {
    const char* token;         // interni kod (u podešavanjima)
    const char* abbr;          // engleska oznaka za prikaz, prevodi se sa wtrc("shift", …)
    const char* name;
    const char* color;
    bool work;
    const char* defaultTime;   // "07-19"; prazno = bez vremena
};

/// Vrste dana koje se nude u postavkama (redom u meniju)
inline const QList<Kind>& kinds() {
    static const QList<Kind> k = {
        {"D", NC_("shift", "D"), N_("Day"), "#3f8fd8", true, "07-19"},
        {"N", NC_("shift", "N"), N_("Night"), "#6c5ccf", true, "19-07"},
        {"J", NC_("shift", "M"), N_("Morning"), "#e9a23b", true, "06-14"},
        {"P", NC_("shift", "A"), N_("Afternoon"), "#d9703c", true, "14-22"},
        {"24", "24", N_("24 hours"), "#c2453d", true, "08-08"},
        {"S", NC_("shift", "R"), N_("After night"), "#9b90d8", false, ""},
        {"O", NC_("shift", "O"), N_("Day off"), "#4fa36a", false, ""},
        {"GO", NC_("shift", "V"), N_("Vacation"), "#2a9d8f", false, ""},
        {"B", NC_("shift", "SL"), N_("Sick leave"), "#a0785a", false, ""},
    };
    return k;
}

inline const Kind* kind(const QString& tok) {
    const QString t = tok == u"-" ? QStringLiteral("O") : tok;
    for (const Kind& k : kinds())
        if (t == QLatin1String(k.token)) return &k;
    return nullptr;
}

/// "D, D, N, N, O, O" ili "D D N N O O" → oznake (velika slova)
inline QStringList parsePattern(const QString& text) {
    QStringList out;
    for (const QString& t : text.split(QRegularExpression(QStringLiteral("[,;\\s]+")), Qt::SkipEmptyParts))
        out << t.trimmed().toUpper();
    return out;
}

/// Oznaka za prikaz na trenutnom jeziku ("J" → "M" na engleskom); nepoznata ostaje kako je upisana ("12H")
inline QString abbr(const QString& tok) {
    const Kind* k = kind(tok);
    return k ? wtrc("shift", k->abbr) : tok;
}

/// Ono što je korisnik upisao → interni kod: prvo oznaka na trenutnom jeziku (nemačko "S" = Spät = "P"), pa
/// interni kod (stari unosi, "-"), a nepoznato ostaje kako jeste (svoja oznaka)
inline QString tokenFromInput(const QString& text) {
    const QString t = text.trimmed().toUpper();
    for (const Kind& k : kinds())
        if (wtrc("shift", k.abbr).toUpper() == t) return QLatin1String(k.token);
    if (const Kind* k = kind(t)) return QLatin1String(k->token);
    return t;
}

/// Ciklus kako ga korisnik kuca na svom jeziku ("T, N, S, F") → interni kodovi
inline QStringList parseInput(const QString& text) {
    QStringList out;
    for (const QString& t : parsePattern(text)) out << tokenFromInput(t);
    return out;
}

/// Interni kodovi → tekst za prikaz/izmenu na trenutnom jeziku ("D, N, S, O" → "D, N, R, O")
inline QString displayPattern(const QStringList& tokens) {
    QStringList out;
    for (const QString& t : tokens) out << abbr(t);
    return out.join(QStringLiteral(", "));
}

/// "2026-11-27", "27.11.2026." ili "27.11.2026"
inline QDate parseDate(const QString& text) {
    const QString t = text.trimmed();
    for (const char* f : {"yyyy-MM-dd", "d.M.yyyy.", "d.M.yyyy"}) {
        const QDate d = QDate::fromString(t, QLatin1String(f));
        if (d.isValid()) return d;
    }
    return {};
}

/// ["2026-12-05=GO", …] → datum → oznaka (loši unosi se preskaču)
inline QMap<QDate, QString> parseOverrides(const QStringList& list) {
    QMap<QDate, QString> out;
    for (const QString& item : list) {
        const int eq = item.indexOf(u'=');
        if (eq <= 0) continue;
        const QDate d = parseDate(item.left(eq));
        const QString tok = item.mid(eq + 1).trimmed().toUpper();
        if (d.isValid() && !tok.isEmpty()) out.insert(d, tok);
    }
    return out;
}

inline QStringList formatOverrides(const QMap<QDate, QString>& m) {
    QStringList out;
    for (auto it = m.cbegin(); it != m.cend(); ++it) out << it.key().toString(Qt::ISODate) + u'=' + it.value();
    return out;
}

/// "07-19", "7-19", "07:30-19:30" → "07–19" / "07:30–19:30"; prazno ako ne valja
inline QString normalizeTime(const QString& text) {
    static const QRegularExpression re(QStringLiteral("^\\s*(\\d{1,2})(?::(\\d{2}))?\\s*[-–]\\s*(\\d{1,2})(?::(\\d{2}))?\\s*$"));
    const auto m = re.match(text);
    if (!m.hasMatch()) return {};
    const int h1 = m.captured(1).toInt(), h2 = m.captured(3).toInt();
    const int m1 = m.captured(2).toInt(), m2 = m.captured(4).toInt();
    if (h1 > 24 || h2 > 24 || m1 > 59 || m2 > 59) return {};
    auto part = [](int h, int mm, bool hasMin) {
        QString s = QString::number(h).rightJustified(2, u'0');
        if (hasMin) s += u':' + QString::number(mm).rightJustified(2, u'0');
        return s;
    };
    const bool mins = !m.captured(2).isEmpty() || !m.captured(4).isEmpty();
    return part(h1, m1, mins) + QChar(0x2013) + part(h2, m2, mins);
}

/// ["D=07-19", …] → oznaka → "07–19"; vrste bez upisa dobijaju podrazumevano vreme
inline QMap<QString, QString> parseTimes(const QStringList& list) {
    QMap<QString, QString> out;
    for (const Kind& k : kinds())
        if (*k.defaultTime) out.insert(QLatin1String(k.token), normalizeTime(QLatin1String(k.defaultTime)));
    for (const QString& item : list) {
        const int eq = item.indexOf(u'=');
        if (eq <= 0) continue;
        const QString tok = item.left(eq).trimmed().toUpper();
        const QString val = item.mid(eq + 1).trimmed();
        if (val.isEmpty()) out.remove(tok);
        else if (const QString t = normalizeTime(val); !t.isEmpty()) out.insert(tok, t);
    }
    return out;
}

/// Oznaka po rasporedu (bez izuzetaka), i za dane pre početnog; prazno ako raspored nije zadat.
inline QString tokenFor(const QStringList& pattern, const QDate& start, const QDate& day) {
    if (pattern.isEmpty() || !start.isValid() || !day.isValid()) return {};
    const qint64 n = pattern.size();
    const qint64 i = ((start.daysTo(day) % n) + n) % n;
    return pattern.at(int(i));
}

/// Mesto dana u ciklusu (0 = prvi dan rasporeda); -1 bez rasporeda
inline int cycleIndex(int length, const QDate& start, const QDate& day) {
    if (length <= 0 || !start.isValid() || !day.isValid()) return -1;
    return int(((start.daysTo(day) % length) + length) % length);
}

inline bool isOff(const QString& tok) {
    const Kind* k = kind(tok);
    return k && !k->work;
}

/// Ime za prikaz; nepoznata oznaka se prikazuje kako je upisana (npr. "12H").
inline QString name(const QString& tok) {
    const Kind* k = kind(tok);
    return k ? wtr(k->name) : tok;
}

inline QString color(const QString& tok) {
    const Kind* k = kind(tok);
    return k ? QLatin1String(k->color) : QStringLiteral("#8a8f98");
}

inline QString shortDay(const QDate& d) {
    static const char* names[] = {N_("Mon"), N_("Tue"), N_("Wed"), N_("Thu"), N_("Fri"), N_("Sat"), N_("Sun")};
    return wtr(names[d.dayOfWeek() - 1]);
}

/// Opis dana za widget i postavke
inline QVariantMap dayInfo(const QStringList& pattern, const QDate& start, const QMap<QDate, QString>& overrides,
                           const QMap<QString, QString>& times, const QDate& d, const QDate& today) {
    const QString planned = tokenFor(pattern, start, d);
    const bool changed = overrides.contains(d);
    const QString tok = changed ? overrides.value(d) : planned;
    return {{QStringLiteral("iso"), d.toString(Qt::ISODate)}, {QStringLiteral("day"), shortDay(d)},
            {QStringLiteral("num"), d.day()}, {QStringLiteral("month"), d.month()},
            {QStringLiteral("date"), shortDay(d) + u' ' + QString::number(d.day()) + u'.'},
            {QStringLiteral("token"), tok}, {QStringLiteral("abbr"), abbr(tok)},
            {QStringLiteral("name"), name(tok)}, {QStringLiteral("color"), color(tok)},
            {QStringLiteral("time"), times.value(tok)}, {QStringLiteral("off"), isOff(tok)},
            {QStringLiteral("today"), d == today}, {QStringLiteral("past"), d < today},
            {QStringLiteral("override"), changed}, {QStringLiteral("planned"), planned},
            {QStringLiteral("plannedName"), name(planned)}, {QStringLiteral("plannedAbbr"), abbr(planned)}};
}

/// Česti modeli rada. `monday` = početak ciklusa je ponedeljak ove nedelje (nedeljni rasporedi).
struct Preset {
    const char* id;
    const char* name;
    const char* pattern;
    const char* note;
    bool monday;
};

inline const QList<Preset>& presets() {
    static const QList<Preset> p = {
        {"12-24-12-48", N_("12-24-12-48 (day, night, after night, day off)"), "D, N, S, O",
         N_("12 h day, 24 h off, 12 h night, 48 h off — a 4-day cycle."), false},
        {"12-24-12-72", N_("12-24-12-72 (day, night, after night, 2 days off)"), "D, N, S, O, O",
         N_("Like 12-24-12-48 with one more day off — a 5-day cycle."), false},
        {"2-2-4", N_("2 days, 2 nights, 4 off"), "D, D, N, N, S, O, O, O",
         N_("An 8-day cycle; the first day after the second night is “after night”."), false},
        {"4-4", N_("4 days on, 4 off"), "D, D, D, D, O, O, O, O", N_("An 8-day cycle."), false},
        {"24-48", N_("24 hours on, 48 off"), "24, S, O", N_("A 24-hour duty (e.g. 08–08), then two days off."), false},
        {"24-72", N_("24 hours on, 72 off"), "24, S, O, O", N_("A 24-hour duty, then three days off."), false},
        {"3-smene", N_("Three shifts, rotating weekly"), "J, J, J, J, J, O, O, P, P, P, P, P, O, O, N, N, N, N, N, O, O",
         N_("A week of mornings, a week of afternoons, a week of nights (Mon–Fri) — a 3-week cycle."), true},
        {"2-smene", N_("Two shifts, rotating weekly"), "J, J, J, J, J, O, O, P, P, P, P, P, O, O",
         N_("A week of mornings, a week of afternoons (Mon–Fri)."), true},
        {"radni-dani", N_("Weekdays (Mon–Fri)"), "D, D, D, D, D, O, O", N_("Monday to Friday, weekends off."), true},
    };
    return p;
}

}  // namespace shifts
