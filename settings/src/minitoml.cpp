#include "minitoml.h"

#include <QSet>
#include <algorithm>

namespace minitoml {

namespace {

// Niz stringova: ["a", "b, c"] (zarez unutar navodnika je dio stringa).
QStringList parseStringArray(const QString& v) {
    QStringList out;
    int i = v.indexOf(u'[') + 1;
    while (i < v.size()) {
        const QChar c = v[i];
        if (c == u']') break;
        if (c == u'"') {
            QString item;
            for (++i; i < v.size() && v[i] != u'"'; ++i) {
                if (v[i] == u'\\' && i + 1 < v.size()) {
                    const QChar n = v[++i];
                    item += (n == u'n') ? QChar(u'\n') : n;
                } else {
                    item += v[i];
                }
            }
            out << item;
        }
        ++i;
    }
    return out;
}

// Red bez komentara na kraju (# izvan navodnika).
QString stripComment(const QString& v) {
    bool inStr = false;
    for (int i = 0; i < v.size(); ++i) {
        const QChar c = v[i];
        if (inStr) {
            if (c == u'\\') ++i;
            else if (c == u'"') inStr = false;
        } else if (c == u'"') inStr = true;
        else if (c == u'#') return v.left(i);
    }
    return v;
}

// Je li `[` otvoren a nije zatvoren (izvan navodnika)? Tada se vrijednost nastavlja u sljedećem redu.
bool arrayOpen(const QString& v) {
    int depth = 0;
    bool inStr = false;
    for (int i = 0; i < v.size(); ++i) {
        const QChar c = v[i];
        if (inStr) {
            if (c == u'\\') ++i;
            else if (c == u'"') inStr = false;
        } else if (c == u'"') inStr = true;
        else if (c == u'#') break;
        else if (c == u'[') ++depth;
        else if (c == u']') --depth;
    }
    return depth > 0;
}

QVariant parseValue(const QString& raw) {
    const QString v = raw.trimmed();
    if (v.startsWith(u'[')) return parseStringArray(v);
    if (v.startsWith(u'"')) {
        QString out;
        for (int i = 1; i < v.size(); ++i) {
            const QChar c = v[i];
            if (c == u'\\' && i + 1 < v.size()) {
                const QChar n = v[++i];
                out += (n == u'n') ? QChar(u'\n') : n;
            } else if (c == u'"') {
                break;
            } else {
                out += c;
            }
        }
        return out;
    }
    // bez navodnika: odsijeci komentar
    const int hash = v.indexOf(u'#');
    const QString bare = (hash >= 0 ? v.left(hash) : v).trimmed();
    if (bare == QLatin1String("true")) return true;
    if (bare == QLatin1String("false")) return false;
    bool ok = false;
    const double d = bare.toDouble(&ok);
    if (ok) return d;
    return bare;
}

}  // namespace

Document parse(const QString& text) {
    Document doc;
    QString table;
    QMap<QString, int> counts;
    const auto lines = text.split(u'\n');
    for (int li = 0; li < lines.size(); ++li) {
        QString line = lines[li].trimmed();
        // višeredni niz: spoji redove dok se `]` ne zatvori
        const int eqPos = line.indexOf(u'=');
        if (eqPos > 0 && line.mid(eqPos + 1).trimmed().startsWith(u'[')) {
            // komentar u redu niza („"a",  # opis“) ne smije progutati ostatak fajla
            line = stripComment(line).trimmed();
            while (arrayOpen(line.mid(eqPos + 1)) && li + 1 < lines.size())
                line += u' ' + stripComment(lines[++li]).trimmed();
        }
        if (line.isEmpty() || line.startsWith(u'#')) continue;
        if (line.startsWith(QLatin1String("[["))) {
            const int end = line.indexOf(QLatin1String("]]"));
            if (end > 1) {
                const QString name = line.mid(2, end - 2).trimmed();
                table = name + u'#' + QString::number(counts[name]++);
                doc[table];
            }
            continue;
        }
        if (line.startsWith(u'[') ) {
            const int end = line.indexOf(u']');
            if (end > 0) table = line.mid(1, end - 1).trimmed();
            doc[table];  // tabela postoji i kad je prazna
            continue;
        }
        const int eq = line.indexOf(u'=');
        if (eq <= 0) continue;
        QString key = line.left(eq).trimmed();
        // ključ u navodnicima: "super+b" = ... (znak = unutar navodnika nije separator)
        int sep = eq;
        if (line.startsWith(u'"')) {
            const int close = line.indexOf(u'"', 1);
            const int eq2 = close > 0 ? line.indexOf(u'=', close) : -1;
            if (close > 0 && eq2 > 0) {
                key = line.mid(1, close - 1);
                sep = eq2;
            }
        }
        doc[table].insert(key, parseValue(line.mid(sep + 1)));
    }
    return doc;
}

QList<QMap<QString, QVariant>> arrayTables(const Document& doc, const QString& name) {
    QList<QMap<QString, QVariant>> out;
    for (int i = 0; doc.contains(name + u'#' + QString::number(i)); ++i)
        out << doc.value(name + u'#' + QString::number(i));
    return out;
}

namespace {

struct Entry { QString key; QString text; };          // key prazan = komentar ili prazan red
struct Section {
    QString header;                                    // doslovni red zaglavlja ("" za korijen)
    QString name;                                      // "windows", "themes.x", "rules"…
    bool array = false;
    QList<Entry> entries;
};

QString headerName(const QString& t, bool* array) {
    *array = t.startsWith(QLatin1String("[["));
    const int open = *array ? 2 : 1;
    const int end = t.indexOf(*array ? QStringLiteral("]]") : QStringLiteral("]"), open);
    return (end > open ? t.mid(open, end - open) : t.mid(open)).trimmed();
}

QString keyOf(const QString& t) {
    if (t.isEmpty() || t.startsWith(u'#') || t.startsWith(u'[')) return {};
    if (t.startsWith(u'"')) {
        const int close = t.indexOf(u'"', 1);
        if (close > 0 && t.indexOf(u'=', close) > 0) return t.mid(1, close - 1);
        return {};
    }
    const int eq = t.indexOf(u'=');
    return eq > 0 ? t.left(eq).trimmed() : QString();
}

QList<Section> sections(const QString& text) {
    QList<Section> out{Section{}};
    QStringList lines = text.split(u'\n');
    if (!lines.isEmpty() && lines.last().isEmpty()) lines.removeLast();
    for (int i = 0; i < lines.size(); ++i) {
        const QString t = lines[i].trimmed();
        if (t.startsWith(u'[')) {
            Section sec;
            sec.header = lines[i];
            sec.name = headerName(t, &sec.array);
            out << sec;
            continue;
        }
        Entry e{keyOf(t), lines[i]};
        if (!e.key.isEmpty()) {
            const int eq = t.indexOf(u'=', t.startsWith(u'"') ? t.indexOf(u'"', 1) : 0);
            QString value = stripComment(t.mid(eq + 1));
            while (value.trimmed().startsWith(u'[') && arrayOpen(value) && i + 1 < lines.size()) {
                e.text += u'\n' + lines[++i];
                value += u' ' + stripComment(lines[i]).trimmed();
            }
        }
        out.last().entries << e;
    }
    return out;
}

bool sameValue(const QString& a, const QString& b) {
    const auto pa = parse(a).value(QString()), pb = parse(b).value(QString());
    return !pa.isEmpty() && pa == pb;
}

QString sectionText(const Section& s) {
    QString out = s.header.isEmpty() ? QString() : s.header + u'\n';
    for (const Entry& e : s.entries) out += e.text + u'\n';
    return out;
}

}  // namespace

QString merge(const QString& original, const QString& generated, const Ownership& own) {
    if (original.trimmed().isEmpty()) return generated;
    const QList<Section> orig = sections(original), gen = sections(generated);
    auto top = [](const QString& name) { return name.section(u'.', 0, 0); };
    auto managed = [&](const Section& s) { return s.header.isEmpty() || own.managed.contains(top(s.name)); };
    QStringList arrays = own.arrays;
    for (const Section& g : gen) if (g.array && !arrays.contains(g.name)) arrays << g.name;

    QString out;
    bool arraysWritten = false;
    QSet<QString> done;                           // odeljci već upisani (duplikati zaglavlja)
    auto writeArrays = [&] {
        for (const Section& g : gen)
            if (g.array && arrays.contains(g.name)) {
                if (!out.isEmpty() && !out.endsWith(QLatin1String("\n\n"))) out += u'\n';
                out += sectionText(g);
            }
        arraysWritten = true;
    };
    auto findGen = [&](const QString& name) -> const Section* {
        for (const Section& g : gen) if (!g.array && (g.header.isEmpty() ? QString() : g.name) == name) return &g;
        return nullptr;
    };

    for (const Section& s : orig) {
        if (s.array && arrays.contains(s.name)) {      // stari [[rules]] blokovi se zamjenjuju novima
            if (!arraysWritten) writeArrays();
            continue;
        }
        if (s.array || !managed(s)) { out += sectionText(s); continue; }
        const QString name = s.header.isEmpty() ? QString() : s.name;
        const Section* g = findGen(name);
        const bool first = !done.contains(name);
        done.insert(name);
        const bool owned = own.fullyOwned.contains(name);
        const QStringList optional = own.optional.value(name);
        QSet<QString> genKeys;
        if (g) for (const Entry& e : g->entries) if (!e.key.isEmpty()) genKeys.insert(e.key);

        QList<Entry> kept;
        QSet<QString> seen;
        int lastKey = -1;
        for (const Entry& e : s.entries) {
            if (e.key.isEmpty()) { kept << e; continue; }
            if (seen.contains(e.key)) continue;            // ključ dva puta: ostaje prvi
            if (genKeys.contains(e.key) && first) {
                const Entry* ge = nullptr;
                for (const Entry& x : g->entries) if (x.key == e.key) { ge = &x; break; }
                kept << (sameValue(e.text, ge->text) ? e : *ge);
            } else if (owned || optional.contains(e.key) || (genKeys.contains(e.key) && !first)) {
                continue;                                  // program ga više ne piše → briše se
            } else {
                kept << e;                                 // ključ koji program ne poznaje ostaje
            }
            seen.insert(e.key);
            lastKey = kept.size() - 1;
        }
        if (g && first) {                                  // novi ključevi idu iza zadnjeg postojećeg
            QList<Entry> added;
            for (const Entry& x : g->entries) if (!x.key.isEmpty() && !seen.contains(x.key)) added << x;
            int at = lastKey + 1;
            if (lastKey < 0) {                             // bez ključeva: iza komentara na početku
                at = 0;
                while (at < kept.size() && kept[at].text.trimmed().startsWith(u'#')) ++at;
            }
            for (int i = 0; i < added.size(); ++i) kept.insert(at + i, added[i]);
        }
        Section result = s;
        result.entries = kept;
        const bool empty = std::all_of(kept.begin(), kept.end(), [](const Entry& e) { return e.text.trimmed().isEmpty(); });
        if (!s.header.isEmpty() && empty && !g) continue;   // odeljak koji program više ne piše, bez ičeg ručnog
        out += sectionText(result);
    }
    for (const Section& g : gen) {                         // odeljci kojih u fajlu još nema
        if (g.array || g.header.isEmpty() || !managed(g) || done.contains(g.name)) continue;
        if (!out.endsWith(QLatin1String("\n\n"))) out += u'\n';
        out += sectionText(g);
    }
    if (!arraysWritten) writeArrays();
    return out;
}

QString quote(const QString& s) {
    QString out = QStringLiteral("\"");
    for (const QChar c : s) {
        if (c == u'\\' || c == u'"') out += u'\\';
        out += (c == u'\n') ? QStringLiteral("\\n") : QString(c);
    }
    out += u'"';
    return out;
}

QString quoteList(const QStringList& l) {
    QStringList q;
    for (const QString& s : l) q << quote(s);
    return QStringLiteral("[") + q.join(QStringLiteral(", ")) + QStringLiteral("]");
}

}  // namespace minitoml
