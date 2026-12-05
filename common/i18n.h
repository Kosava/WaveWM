// Prevodi za Qt programe WaveWM-a (postavke, radna površina, meni, polkit).
//
// Izvorni tekst u kodu je engleski (qsTr / QCoreApplication::translate). Prevodi su standardni gettext .po
// katalozi iz po/ (isti koje koriste i Rust delovi), ugrađeni kao Qt resursi (:/i18n/<jezik>.po), pa nije
// potreban lrelease ni .qm. Kontekst (ime QML fajla, klase) se ne koristi: jedan tekst = jedan prevod — osim za
// unose sa msgctxt (NC_/wtrc), npr. jednoslovne oznake smena.
//
// Jezik (prvo što je zadato):
//   1. WAVEWM_LANG (za testove i probu)
//   2. `language = "…"` u ~/.config/wavewm/appearance.toml (Postavke → Sistem → Jezik), osim "auto"
//   3. isto u sistemskom podrazumevanom fajlu $XDG_CONFIG_DIRS/wavewm/appearance.toml (obično
//      /etc/xdg/wavewm/appearance.toml; tu ga upisuje instaler ili distribucija)
//   4. LANGUAGE, LC_ALL, LC_MESSAGES, LANG (to podešava i instaler, npr. Calamares, u /etc/locale.conf)
//   5. engleski
// Jezici su oni iz po/LINGUAS (CMake od njega pravi i18n.qrc): :/i18n/LINGUAS i :/i18n/<oznaka>.po.
// Množina se računa po Plural-Forms iz zaglavlja kataloga. sr_RS@latin → sr@latin, sr_RS → sr, de_AT → de.
#pragma once

#include <algorithm>
#include <cctype>
#include <cstring>

#include <QCoreApplication>
#include <QFile>
#include <QHash>
#include <QRegularExpression>
#include <QStandardPaths>
#include <QStringList>
#include <QTranslator>

/// Označava tekst za tools/i18n/extract.py bez prevođenja (tabele, podrazumevane vrednosti); prevodi se kasnije sa wtr().
#ifndef N_
#define N_(s) s
#endif

/// Isto, sa kontekstom (gettext msgctxt): NC_(kontekst, tekst) — kratki tekst koji bi se bez konteksta pomešao sa drugim
#ifndef NC_
#define NC_(c, s) s
#endif

/// Prevod teksta izvan QObject klasa (izvorni tekst je engleski; nepoznat tekst se vraća nepromenjen)
inline QString wtr(const char* s) { return QCoreApplication::translate("wavewm", s); }
/// Isto, sa množinom: %n se menja brojem, a oblik bira Plural-Forms kataloga (srpski: 1 / 2–4 / 5+)
inline QString wtrn(const char* s, int n) { return QCoreApplication::translate("wavewm", s, nullptr, n); }
/// Prevod sa kontekstom (unos u .po ima `msgctxt "<ctx>"`), za tekst označen sa NC_(ctx, s)
inline QString wtrc(const char* ctx, const char* s) { return QCoreApplication::translate(ctx, s); }

namespace wavei18n {

/// Polje iz zaglavlja .po kataloga ("Plural-Forms", "X-Language-Name"); "" ako ga nema
inline QString headerField(const QByteArray& po, const char* key) {
    const QByteArray prefix = QByteArray("\"") + key + ':';
    for (const QByteArray& raw : po.split('\n')) {
        const QByteArray line = raw.trimmed();
        if (line.isEmpty()) break;                        // kraj zaglavlja
        if (!line.startsWith(prefix)) continue;
        QByteArray v = line.mid(prefix.size());
        if (v.endsWith('"')) v.chop(1);
        if (v.endsWith("\\n")) v.chop(2);
        return QString::fromUtf8(v).trimmed();
    }
    return {};
}

struct Language {
    QString code;   // "de", "pt_BR", "sr@latin"
    QString name;   // na tom jeziku: "Deutsch"
};

/// Jezici koje program ima (engleski prvi, pa redom iz po/LINGUAS); čita se jednom iz Qt resursa
inline const QList<Language>& languages() {
    static const QList<Language> list = [] {
        QList<Language> out{{QStringLiteral("en"), QStringLiteral("English")}};
        QFile lf(QStringLiteral(":/i18n/LINGUAS"));
        if (!lf.open(QIODevice::ReadOnly)) return out;
        for (const QByteArray& raw : lf.readAll().split('\n')) {
            for (const QByteArray& c : raw.left(raw.indexOf('#') < 0 ? raw.size() : raw.indexOf('#')).simplified().split(' ')) {
                if (c.isEmpty()) continue;
                QFile f(QStringLiteral(":/i18n/%1.po").arg(QString::fromUtf8(c)));
                if (!f.open(QIODevice::ReadOnly)) continue;
                const QString name = headerField(f.read(4096), "X-Language-Name");
                out.append({QString::fromUtf8(c), name.isEmpty() ? QString::fromUtf8(c) : name});
            }
        }
        return out;
    }();
    return list;
}

inline bool isKnown(const QString& code) {
    for (const Language& l : languages())
        if (l.code == code) return true;
    return false;
}

/// Naziv jezika na engleskom, za prevod u trenutni jezik („Deutsch — nemački“); nepoznat → ""
inline const char* englishName(const QString& code) {
    static const QHash<QString, const char*> names{
        {QStringLiteral("en"), N_("English")}, {QStringLiteral("de"), N_("German")},
        {QStringLiteral("es"), N_("Spanish")}, {QStringLiteral("fr"), N_("French")},
        {QStringLiteral("pl"), N_("Polish")}, {QStringLiteral("pt_BR"), N_("Portuguese (Brazil)")},
        {QStringLiteral("ru"), N_("Russian")}, {QStringLiteral("sr@latin"), N_("Serbian (Latin script)")},
        {QStringLiteral("sr"), N_("Serbian (Cyrillic script)")}, {QStringLiteral("uk"), N_("Ukrainian")},
    };
    return names.value(code, "");
}

/// Oznaka iz okruženja ili podešavanja → podržan jezik (isto kao wm_i18n::normalize):
/// "de_AT.UTF-8" → "de", "pt_PT" → "pt_BR" (isti jezik, drugi region), "sr_RS.UTF-8@latin" → "sr@latin",
/// "sr_RS" → "sr", "sh" → "sr@latin", "en_US" → "en"; nepodržano → "".
inline QString normalize(const QString& tag) {
    const QString t = tag.trimmed();
    if (t.isEmpty() || t == u"C" || t == u"POSIX") return {};
    QString base = t.section(u'@', 0, 0).section(u'.', 0, 0);
    const QString modifier = t.contains(u'@') ? t.section(u'@', 1).section(u'.', 0, 0).toLower() : QString();
    base.replace(u'-', u'_');
    const QString lang = base.section(u'_', 0, 0).toLower();
    const QString region = base.contains(u'_') ? base.section(u'_', 1).toUpper() : QString();
    if (lang == u"sh") return isKnown(QStringLiteral("sr@latin")) ? QStringLiteral("sr@latin") : QString();
    QStringList candidates;
    if (!region.isEmpty() && !modifier.isEmpty()) candidates << lang + u'_' + region + u'@' + modifier;
    if (!modifier.isEmpty()) candidates << lang + u'@' + modifier;
    if (!region.isEmpty()) candidates << lang + u'_' + region;
    candidates << lang;
    for (const QString& c : candidates)
        if (isKnown(c)) return c;
    for (const Language& l : languages())          // pt_PT → pt_BR; varijanta sa @ samo uz isti modifikator
        if (!l.code.contains(u'@') && l.code.section(u'_', 0, 0) == lang) return l.code;
    return {};
}

/// Vrednost `language` sa vrha appearance.toml (pre prve [sekcije]); "" ako je nema.
inline QString settingFrom(const QString& appearancePath) {
    QFile f(appearancePath);
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) return {};
    static const QRegularExpression re(QStringLiteral("^\\s*language\\s*=\\s*\"([^\"]*)\""));
    while (!f.atEnd()) {
        const QString line = QString::fromUtf8(f.readLine());
        if (line.trimmed().startsWith(u'[')) break;
        const auto m = re.match(line);
        if (m.hasMatch()) return m.captured(1).trimmed();
    }
    return {};
}

/// ~/.config/wavewm/appearance.toml (poštuje XDG_CONFIG_HOME)
inline QString userAppearancePath() {
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/wavewm/appearance.toml");
}

/// `language` iz korisničkog fajla, a ako ga tamo nema (ili je "auto" / nema fajla) iz sistemskog
/// $XDG_CONFIG_DIRS/wavewm/appearance.toml (podrazumevano /etc/xdg)
inline QString configuredSetting(const QString& userPath = userAppearancePath()) {
    const QString user = settingFrom(userPath);
    if (!user.isEmpty() && user != u"auto") return user;
    QString dirs = qEnvironmentVariable("XDG_CONFIG_DIRS");
    if (dirs.isEmpty()) dirs = QStringLiteral("/etc/xdg");
    for (const QString& d : dirs.split(u':', Qt::SkipEmptyParts)) {
        const QString sys = settingFrom(d + QStringLiteral("/wavewm/appearance.toml"));
        if (!sys.isEmpty()) return sys;
    }
    return user;
}

/// Izričito zadat jezik (WAVEWM_LANG ili podešavanje ≠ "auto"), inače "" — tada nazivi programa iz .desktop
/// fajlova prate sistemski LANG kakav jeste (i kad WaveWM taj jezik nema).
inline QString explicitLanguage(const QString& userPath = userAppearancePath()) {
    const QString forced = normalize(qEnvironmentVariable("WAVEWM_LANG"));
    if (!forced.isEmpty()) return forced;
    const QString s = configuredSetting(userPath);
    return s == u"auto" ? QString() : normalize(s);
}

/// Jezik iz sistema (LANGUAGE je lista „sr@latin:en“, uzima se prvi podržan)
inline QString fromEnvironment() {
    for (const char* var : {"LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"}) {
        const QString v = qEnvironmentVariable(var);
        if (v.isEmpty()) continue;
        for (const QString& part : v.split(u':', Qt::SkipEmptyParts)) {
            const QString n = normalize(part);
            if (!n.isEmpty()) return n;
        }
        if (qstrcmp(var, "LANGUAGE") != 0) return QStringLiteral("en");   // zadato, ali nepodržano
    }
    return QStringLiteral("en");
}

/// Konačni jezik prema redosledu iz zaglavlja
inline QString resolve(const QString& setting) {
    const QString forced = normalize(qEnvironmentVariable("WAVEWM_LANG"));
    if (!forced.isEmpty()) return forced;
    if (!setting.isEmpty() && setting != u"auto") {
        const QString n = normalize(setting);
        if (!n.isEmpty()) return n;
    }
    return fromEnvironment();
}

/// Pravilo za množinu iz Plural-Forms ("nplurals=3; plural=(n%10==1 && … ? 0 : …);") — isti podskup C izraza
/// kao u gettext-u (n, brojevi, ! * / % + - < > <= >= == != && || ?: i zagrade). Pogrešan izraz → engleski.
class PluralRule {
public:
    static PluralRule parse(const QString& spec, bool* ok = nullptr) {
        PluralRule r;
        bool good = false;
        const auto np = QRegularExpression(QStringLiteral("nplurals\\s*=\\s*(\\d+)")).match(spec);
        const int pos = spec.indexOf(QRegularExpression(QStringLiteral("plural\\s*=")));
        if (np.hasMatch() && pos >= 0) {
            QString e = spec.mid(spec.indexOf(u'=', pos) + 1);
            if (e.contains(u';')) e = e.left(e.indexOf(u';'));
            Parser p{e.toLatin1(), 0, {}};
            const int root = p.cond();
            p.ws();
            const int n = np.captured(1).toInt();
            if (root >= 0 && p.i == p.s.size() && n >= 1 && n <= 6) {
                r.m_nodes = p.nodes; r.m_root = root; r.m_n = n; good = true;
            }
        }
        if (ok) *ok = good;
        return good ? r : PluralRule();
    }
    int nplurals() const { return m_n; }
    int index(qint64 n) const {
        const quint64 v = m_root < 0 ? quint64(n != 1 && n != -1) : eval(m_root, quint64(n < 0 ? -n : n));
        return int(std::min<quint64>(v, quint64(m_n - 1)));
    }

private:
    struct Node { char op; quint64 num; int a, b, c; };   // op: 'n', '#', '!', '?', ili kod operatora
    QList<Node> m_nodes;
    int m_root = -1, m_n = 2;

    quint64 eval(int i, quint64 n) const {
        const Node& x = m_nodes[i];
        switch (x.op) {
        case 'n': return n;
        case '#': return x.num;
        case '!': return eval(x.a, n) == 0;
        case '?': return eval(x.a, n) ? eval(x.b, n) : eval(x.c, n);
        case '&': return eval(x.a, n) && eval(x.b, n);
        case '|': return eval(x.a, n) || eval(x.b, n);
        }
        const quint64 l = eval(x.a, n), r = eval(x.b, n);
        switch (x.op) {
        case '*': return l * r;
        case '/': return r ? l / r : 0;
        case '%': return r ? l % r : 0;
        case '+': return l + r;
        case '-': return l - r;
        case '<': return l < r;
        case '>': return l > r;
        case 'l': return l <= r;
        case 'g': return l >= r;
        case '=': return l == r;
        case 'x': return l != r;
        }
        return 0;
    }

    struct Parser {
        QByteArray s;
        int i;
        QList<Node> nodes;
        void ws() { while (i < s.size() && isspace(uchar(s[i]))) ++i; }
        bool eat(const char* tok) {
            ws();
            const int len = int(qstrlen(tok));
            if (s.mid(i, len) != tok) return false;
            if (len == 1 && strchr("<>!=", tok[0]) && i + 1 < s.size() && s[i + 1] == '=') return false;
            i += len;
            return true;
        }
        int add(Node n) { nodes.append(n); return int(nodes.size()) - 1; }
        int bin(char op, int a, int b) { return a < 0 || b < 0 ? -1 : add({op, 0, a, b, -1}); }
        int cond() {
            const int c = orr();
            if (c < 0 || !eat("?")) return c;
            const int a = cond();
            if (a < 0 || !eat(":")) return -1;
            const int b = cond();
            return b < 0 ? -1 : add({'?', 0, c, a, b});
        }
        int orr() { int l = andd(); while (l >= 0 && eat("||")) l = bin('|', l, andd()); return l; }
        int andd() { int l = eq(); while (l >= 0 && eat("&&")) l = bin('&', l, eq()); return l; }
        int eq() {
            int l = rel();
            for (;;) {
                if (l < 0) return l;
                if (eat("==")) l = bin('=', l, rel());
                else if (eat("!=")) l = bin('x', l, rel());
                else return l;
            }
        }
        int rel() {
            int l = sum();
            for (;;) {
                if (l < 0) return l;
                if (eat("<=")) l = bin('l', l, sum());
                else if (eat(">=")) l = bin('g', l, sum());
                else if (eat("<")) l = bin('<', l, sum());
                else if (eat(">")) l = bin('>', l, sum());
                else return l;
            }
        }
        int sum() {
            int l = mul();
            for (;;) {
                if (l < 0) return l;
                if (eat("+")) l = bin('+', l, mul());
                else if (eat("-")) l = bin('-', l, mul());
                else return l;
            }
        }
        int mul() {
            int l = unary();
            for (;;) {
                if (l < 0) return l;
                if (eat("*")) l = bin('*', l, unary());
                else if (eat("/")) l = bin('/', l, unary());
                else if (eat("%")) l = bin('%', l, unary());
                else return l;
            }
        }
        int unary() {
            if (eat("!")) { const int a = unary(); return a < 0 ? -1 : add({'!', 0, a, -1, -1}); }
            if (eat("(")) { const int e = cond(); return e >= 0 && eat(")") ? e : -1; }
            if (eat("n")) return add({'n', 0, -1, -1, -1});
            ws();
            const int start = i;
            while (i < s.size() && isdigit(uchar(s[i]))) ++i;
            if (i == start) return -1;
            return add({'#', s.mid(start, i - start).toULongLong(), -1, -1, -1});
        }
    };
};

/// QTranslator koji čita gettext .po (msgid → msgstr, i množina msgid_plural / msgstr[N])
class PoTranslator : public QTranslator {
public:
    bool loadPo(const QByteArray& data, const QString& lang) {
        m_lang = lang;
        m_map.clear();
        m_rule = PluralRule::parse(headerField(data, "Plural-Forms"));
        QString msgid, msgidPlural, key, ctx;
        QStringList forms;
        QString* target = nullptr;
        int formIndex = -1;
        auto flush = [&] {
            if (!msgid.isEmpty() && !forms.isEmpty() && !forms.join(QString()).isEmpty())
                m_map.insert(ctx.isEmpty() ? msgid : ctx + QChar(4) + msgid, forms);   // kao gettext: ctx \x04 msgid
            msgid.clear(); msgidPlural.clear(); forms.clear(); ctx.clear(); target = nullptr; formIndex = -1;
        };
        auto unquote = [](const QString& s) {
            QString in = s.trimmed();
            if (in.size() < 2 || !in.startsWith(u'"') || !in.endsWith(u'"')) return QString();
            in = in.mid(1, in.size() - 2);
            QString out;
            out.reserve(in.size());
            for (int i = 0; i < in.size(); ++i) {
                if (in[i] == u'\\' && i + 1 < in.size()) {
                    const QChar c = in[++i];
                    out += c == u'n' ? QChar(u'\n') : c == u't' ? QChar(u'\t') : c;
                } else {
                    out += in[i];
                }
            }
            return out;
        };
        const QStringList lines = QString::fromUtf8(data).split(u'\n');
        for (const QString& raw : lines) {
            const QString line = raw.trimmed();
            if (line.isEmpty()) { flush(); continue; }
            if (line.startsWith(u'#')) continue;
            if (line.startsWith(QLatin1String("msgctxt "))) {
                flush();
                ctx = unquote(line.mid(8)); target = &ctx; continue;
            }
            if (line.startsWith(QLatin1String("msgid_plural "))) {
                msgidPlural = unquote(line.mid(13)); target = &msgidPlural; continue;
            }
            if (line.startsWith(QLatin1String("msgid "))) {
                if (!forms.isEmpty()) flush();      // (msgctxt pre ovog msgid-a je već postavio ctx)
                msgid = unquote(line.mid(6)); target = &msgid; continue;
            }
            if (line.startsWith(QLatin1String("msgstr"))) {
                static const QRegularExpression re(QStringLiteral("^msgstr(?:\\[(\\d+)\\])?\\s+(\".*\")$"));
                const auto m = re.match(line);
                if (!m.hasMatch()) continue;
                formIndex = m.captured(1).isEmpty() ? 0 : m.captured(1).toInt();
                while (forms.size() <= formIndex) forms << QString();
                forms[formIndex] = unquote(m.captured(2));
                target = nullptr;
                continue;
            }
            if (line.startsWith(u'"')) {        // nastavak prethodnog reda
                if (target) *target += unquote(line);
                else if (formIndex >= 0) forms[formIndex] += unquote(line);
            }
        }
        flush();
        m_map.remove(QString());                 // zaglavlje
        return !m_map.isEmpty();
    }

    QString translate(const char* context, const char* sourceText, const char* = nullptr, int n = -1) const override {
        // kontekst se koristi samo kad katalog ima taj unos sa msgctxt (QML šalje ime fajla kao kontekst)
        const QString src = QString::fromUtf8(sourceText);
        auto it = m_map.constEnd();
        if (context && *context) it = m_map.constFind(QString::fromUtf8(context) + QChar(4) + src);
        if (it == m_map.constEnd()) it = m_map.constFind(src);
        if (it == m_map.constEnd()) return {};
        const QStringList& f = it.value();
        if (n < 0 || f.size() == 1) return f.value(0);
        return f.value(std::min<int>(m_rule.index(n), int(f.size()) - 1));
    }
    bool isEmpty() const override { return m_map.isEmpty(); }
    int count() const { return int(m_map.size()); }
    const PluralRule& rule() const { return m_rule; }

private:
    QHash<QString, QStringList> m_map;
    QString m_lang;
    PluralRule m_rule;
};

/// Postavi prevod za zadati jezik (oznaka iz languages()); vraća jezik koji je stvarno učitan.
/// `translator` mora da živi dok i program (obično objekat u main-u). Posle promene u radu pozvati
/// QQmlEngine::retranslate().
inline QString installLanguage(QCoreApplication& app, PoTranslator& translator, const QString& lang) {
    app.removeTranslator(&translator);
    if (lang != u"en") {
        QFile f(QStringLiteral(":/i18n/%1.po").arg(lang));
        if (f.open(QIODevice::ReadOnly) && translator.loadPo(f.readAll(), lang)) {
            app.installTranslator(&translator);
            return lang;
        }
    }
    return QStringLiteral("en");
}

/// Jezik prema podešavanjima i okruženju (v. redosled na vrhu) — za main() svakog programa
inline QString install(QCoreApplication& app, PoTranslator& translator, const QString& appearancePath = userAppearancePath()) {
    return installLanguage(app, translator, resolve(configuredSetting(appearancePath)));
}

}  // namespace wavei18n
