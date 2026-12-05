#include "menuitems.h"

#include <QDir>
#include <QFile>
#include <QStandardPaths>

#include <algorithm>

#include "desktopentry.h"
#include "minitoml.h"
#include "../../common/menu_defaults.h"
#include "../../common/i18n.h"

namespace menuitems {

QList<Item> parse(const QStringList& lines) {
    QList<Item> out;
    for (const QString& raw : lines) {
        const QString line = raw.trimmed();
        if (line == QLatin1String("@kategorije") || line == QLatin1String("@programi")) {
            Item it;
            it.special = line.mid(1);
            it.label = it.special == QLatin1String("programi") ? wtr("Applications") : wtr("Application categories");
            out.push_back(it);
            continue;
        }
        if (line == QLatin1String("-")) {
            if (!out.isEmpty() && !out.last().separator) out.push_back(Item{QString(), QString(), true, {}, {}, {}});   // bez dupliranih i vodećih
            continue;
        }
        const int bar = line.indexOf(u'|');
        if (bar <= 0) continue;
        const QString label = line.left(bar).trimmed(), cmd = line.mid(bar + 1).trimmed();
        if (label.isEmpty() || cmd.isEmpty()) continue;
        out.push_back(Item{wtr(label.toUtf8().constData()), cmd, false, {}, {}, {}});   // ugrađeni nazivi su engleski, prevode se
    }
    while (!out.isEmpty() && out.last().separator) out.removeLast();    // bez separatora na kraju
    return out;
}

QList<Item> defaults() {
    return parse(menudefaults::entries());
}

QString defaultPath() {
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/wavewm/menu.toml");
}

QString appearancePath() {
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/wavewm/appearance.toml");
}

QList<Item> load(const QString& path, const QString& appearance) {
    // stavke iz postavki (appearance.toml `[menu] items`) imaju prednost nad menu.toml
    QFile a(appearance);
    if (!appearance.isEmpty() && a.open(QIODevice::ReadOnly)) {
        const auto adoc = minitoml::parse(QString::fromUtf8(a.readAll()));
        const QList<Item> custom = parse(adoc.value(QStringLiteral("menu")).value(QStringLiteral("items")).toStringList());
        if (!custom.isEmpty()) return custom;
    }
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly)) return defaults();
    const auto doc = minitoml::parse(QString::fromUtf8(f.readAll()));
    const QStringList lines = doc.value(QString()).value(QStringLiteral("items")).toStringList();
    const QList<Item> items = parse(lines);
    return items.isEmpty() ? defaults() : items;
}

QVariantList toVariant(const QList<Item>& items) {
    QVariantList out;
    for (const Item& i : items)
        out.push_back(QVariantMap{{QStringLiteral("label"), i.label}, {QStringLiteral("command"), i.command},
                                  {QStringLiteral("separator"), i.separator}, {QStringLiteral("icon"), i.icon},
                                  {QStringLiteral("special"), i.special},
                                  {QStringLiteral("children"), toVariant(i.children)}});
    return out;
}

namespace {

struct Category { const char* key; const char* name; const char* icon; };
// glavne freedesktop kategorije → naziv u meniju (prevodi se; u meniju idu abecedno po prevedenom nazivu)
const Category kCategories[] = {
    {"Graphics", N_("Graphics"), "applications-graphics"},
    {"Game", N_("Games"), "applications-games"},
    {"Network", N_("Internet"), "applications-internet"},
    {"Office", N_("Office"), "applications-office"},
    {"AudioVideo", N_("Multimedia"), "applications-multimedia"},
    {"Science", N_("Science"), "applications-science"},
    {"Education", N_("Education"), "applications-education"},
    {"Settings", N_("Preferences"), "preferences-desktop"},
    {"Utility", N_("Accessories"), "applications-utilities"},
    {"Development", N_("Development"), "applications-development"},
    {"System", N_("System"), "applications-system"},
};

/// Prva glavna kategorija programa (Audio/Video idu u Multimediju), inače "Ostalo".
QString categoryOf(const DesktopEntry& e) {
    for (const QString& c : e.categories) {
        const QString k = (c == QLatin1String("Audio") || c == QLatin1String("Video")) ? QStringLiteral("AudioVideo") : c;
        for (const Category& cat : kCategories)
            if (k == QLatin1String(cat.key)) return QLatin1String(cat.key);
    }
    return QStringLiteral("Other");
}

}  // namespace

QList<Item> categoryTree(const QList<DesktopEntry>& apps) {
    QList<Item> out;
    const auto fill = [&](const QString& key, const QString& name, const QString& icon) {
        Item cat;
        cat.label = name;
        cat.icon = icon;
        for (const DesktopEntry& e : apps) {
            if (categoryOf(e) != key) continue;
            Item a;
            a.label = e.name;
            a.command = desktopentry::launchCommand(e);
            a.icon = e.icon;
            cat.children.push_back(a);
        }
        std::sort(cat.children.begin(), cat.children.end(), [](const Item& x, const Item& y) {
            return QString::localeAwareCompare(x.label, y.label) < 0;
        });
        if (!cat.children.isEmpty()) out.push_back(cat);
    };
    QList<const Category*> order;
    for (const Category& c : kCategories) order << &c;
    std::sort(order.begin(), order.end(), [](const Category* a, const Category* b) {
        return QString::localeAwareCompare(wtr(a->name), wtr(b->name)) < 0;
    });
    for (const Category* c : order) fill(QLatin1String(c->key), wtr(c->name), QLatin1String(c->icon));
    fill(QStringLiteral("Other"), wtr("Other"), QStringLiteral("applications-other"));
    return out;
}

QList<Item> expandSpecials(const QList<Item>& items, const QList<DesktopEntry>& apps) {
    QList<Item> out;
    for (const Item& i : items) {
        if (i.special == QLatin1String("kategorije")) {
            out += categoryTree(apps);
        } else if (i.special == QLatin1String("programi")) {
            Item p;
            p.label = QStringLiteral("Programi");
            p.icon = QStringLiteral("applications-all");
            p.children = categoryTree(apps);
            if (!p.children.isEmpty()) out.push_back(p);
        } else {
            if (i.separator && (out.isEmpty() || out.last().separator)) continue;   // bez vodećih/dupliranih separatora
            out.push_back(i);
        }
    }
    while (!out.isEmpty() && out.last().separator) out.removeLast();
    return out;
}

}  // namespace menuitems
