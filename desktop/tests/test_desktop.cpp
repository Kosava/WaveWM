#include <QSaveFile>
#include <QtTest>

#include "desktopbackend.h"
#include "iconlayout.h"
#include "menuitems.h"
#include "polkithelpers.h"
#include "rootbackdrop.h"
#include "../../common/widget_order.h"
#include <QTimeZone>
#include "../../common/shifts.h"
#include "../../common/world_cities.h"
#include "widgets.h"
#include "../../common/i18n.h"

namespace {
void put(const QString& path, const QByteArray& body) {
    QDir().mkpath(QFileInfo(path).absolutePath());
    QFile f(path);
    QVERIFY(f.open(QIODevice::WriteOnly));
    f.write(body);
    // pokretači koje korisnik napravi/dozvoli su izvršni (kao u GNOME-u i KDE-u)
    if (path.endsWith(QLatin1String(".desktop")))
        f.setPermissions(f.permissions() | QFileDevice::ExeOwner | QFileDevice::ExeUser);
}
QByteArray app(const char* name, const char* exec) {
    return QByteArray("[Desktop Entry]\nType=Application\nName=") + name + "\nExec=" + exec + "\nIcon=x\n";
}
}  // namespace

class DesktopTest : public QObject {
    Q_OBJECT
private slots:
    // prevodi: oznake jezika, redosled izvora, .po parser, srpska množina, ćirilični katalog
    void i18nResolveAndCatalogs() {
        using namespace wavei18n;
        QCOMPARE(normalize("sr_RS.UTF-8@latin"), QString("sr@latin"));
        QCOMPARE(normalize("sr_RS.UTF-8"), QString("sr"));
        QCOMPARE(normalize("sh_BA"), QString("sr@latin"));
        QCOMPARE(normalize("en_GB.UTF-8"), QString("en"));
        QCOMPARE(normalize("de_DE.UTF-8"), QString("de"));
        QCOMPARE(normalize("de-AT"), QString("de"));
        QCOMPARE(normalize("pt_BR.UTF-8"), QString("pt_BR"));
        QCOMPARE(normalize("pt_PT.UTF-8"), QString("pt_BR"));          // isti jezik, drugi region
        QCOMPARE(normalize("uk_UA.UTF-8"), QString("uk"));
        QCOMPARE(normalize("ja_JP.UTF-8"), QString());
        QCOMPARE(normalize("C"), QString());
        // spisak jezika iz :/i18n/LINGUAS: engleski prvi, svaki ima naziv na svom jeziku
        const auto& langs = languages();
        QCOMPARE(langs.first().code, QString("en"));
        QVERIFY(langs.size() >= 10);
        for (const Language& l : langs) {
            QVERIFY2(!l.name.isEmpty() && l.name != l.code, qPrintable(l.code));
            QVERIFY2(qstrlen(englishName(l.code)) > 0, qPrintable(l.code));
            QCOMPARE(normalize(l.code), l.code);
        }
        qunsetenv("WAVEWM_LANG"); qunsetenv("LANGUAGE"); qunsetenv("LC_ALL"); qunsetenv("LC_MESSAGES");
        qputenv("LANG", "ja_JP.UTF-8");
        QCOMPARE(resolve("auto"), QString("en"));                     // nepodržan jezik sistema → engleski
        qputenv("LANG", "de_DE.UTF-8");
        QCOMPARE(resolve("auto"), QString("de"));
        qputenv("LANG", "sr_RS.UTF-8@latin");
        QCOMPARE(resolve("auto"), QString("sr@latin"));
        QCOMPARE(resolve(""), QString("sr@latin"));
        QCOMPARE(resolve("en"), QString("en"));                       // podešavanje ima prednost nad LANG
        qputenv("LANGUAGE", "ja:sr");
        QCOMPARE(resolve("auto"), QString("sr"));                     // LANGUAGE je lista, prvi podržan
        qputenv("WAVEWM_LANG", "en");
        QCOMPARE(resolve("sr"), QString("en"));                       // WAVEWM_LANG pobeđuje sve
        qunsetenv("WAVEWM_LANG"); qunsetenv("LANGUAGE"); qunsetenv("LANG");

        // podešavanje: korisnički fajl, pa sistemski ($XDG_CONFIG_DIRS/wavewm/appearance.toml)
        QTemporaryDir dir;
        QDir().mkpath(dir.filePath("etc/wavewm"));
        auto put = [](const QString& path, const QByteArray& data) { QFile f(path); f.open(QIODevice::WriteOnly); f.write(data); };
        put(dir.filePath("etc/wavewm/appearance.toml"), "language = \"sr\"\n");
        put(dir.filePath("user.toml"), "theme = \"x\"\nlanguage = \"auto\"\n[desktop]\nlanguage = \"en\"\n");
        qputenv("XDG_CONFIG_DIRS", dir.filePath("etc").toUtf8());
        QCOMPARE(settingFrom(dir.filePath("user.toml")), QString("auto"));   // samo vrh fajla, ne [sekcije]
        QCOMPARE(configuredSetting(dir.filePath("user.toml")), QString("sr")); // auto → sistemski podrazumevani
        put(dir.filePath("user.toml"), "language = \"sr@latin\"\n");
        QCOMPARE(configuredSetting(dir.filePath("user.toml")), QString("sr@latin"));
        QCOMPARE(configuredSetting(dir.filePath("nema.toml")), QString("sr"));
        qunsetenv("XDG_CONFIG_DIRS");

        // množina iz Plural-Forms (isti evaluator kao wm_i18n::PluralRule)
        auto idx = [](const char* spec, std::initializer_list<int> ns) {
            bool ok = false;
            const PluralRule r = PluralRule::parse(QString::fromLatin1(spec), &ok);
            QList<int> out;
            if (!ok) return out << -1;
            for (int n : ns) out << r.index(n);
            return out;
        };
        const char* sr = "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
        const char* pl = "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
        QCOMPARE(idx(sr, {1, 21, 11, 3, 24, 13, 5, 0}), (QList<int>{0, 0, 2, 1, 1, 2, 2, 2}));
        QCOMPARE(idx(pl, {1, 21, 22, 25, 12}), (QList<int>{0, 2, 1, 2, 2}));
        QCOMPARE(idx("nplurals=2; plural=(n > 1);", {0, 1, 2}), (QList<int>{0, 0, 1}));
        QCOMPARE(idx("nplurals=2; plural=(n != 1);", {0, 1, 2}), (QList<int>{1, 0, 1}));
        QCOMPARE(idx("nplurals=1; plural=0;", {0, 1, 5}), (QList<int>{0, 0, 0}));
        QCOMPARE(idx("nplurals=2; plural=n*5;", {3}), (QList<int>{1}));           // preko granice → poslednji oblik
        for (const char* bad : {"", "nplurals=2;", "nplurals=2; plural=(n != 1;", "nplurals=2; plural=n !== 1;", "nplurals=2; plural=x;"})
            QCOMPARE(idx(bad, {1}), (QList<int>{-1}));

        // pravi katalozi iz po/ (svi iz LINGUAS se učitavaju i imaju onoliko oblika množine koliko kaže zaglavlje)
        for (const Language& l : langs) {
            if (l.code == u"en") continue;
            QFile f(QStringLiteral(":/i18n/%1.po").arg(l.code));
            QVERIFY2(f.open(QIODevice::ReadOnly), qPrintable(l.code));
            PoTranslator t;
            QVERIFY2(t.loadPo(f.readAll(), l.code), qPrintable(l.code));
            QVERIFY2(t.count() > 800, qPrintable(l.code));
            QCoreApplication::installTranslator(&t);
            QVERIFY2(wtr("Apply") != u"Apply", qPrintable(l.code));
            for (int n : {1, 2, 5, 22})
                QVERIFY2(wtrn("%n open", n).contains(QString::number(n)), qPrintable(l.code));
            QCoreApplication::removeTranslator(&t);
        }
        for (const char* lang : {"sr@latin", "sr"}) {
            QFile f(QStringLiteral(WAVEWM_PO_DIR "/%1.po").arg(QLatin1String(lang)));
            QVERIFY2(f.open(QIODevice::ReadOnly), lang);
            PoTranslator t;
            QVERIFY(t.loadPo(f.readAll(), QLatin1String(lang)));
            QVERIFY(t.count() > 500);
            QCoreApplication::installTranslator(&t);
            const bool cyr = qstrcmp(lang, "sr") == 0;
            QCOMPARE(wtr("Apply"), cyr ? QString("Примени") : QString("Primeni"));
            QCOMPARE(wtr("Night"), cyr ? QString("Ноћна") : QString("Noćna"));
            QCOMPARE(wtrn("%n open", 1), cyr ? QString("1 отворен") : QString("1 otvoren"));
            QCOMPARE(wtrn("%n open", 3), cyr ? QString("3 отворена") : QString("3 otvorena"));
            QCOMPARE(wtrn("%n open", 12), cyr ? QString("12 отворених") : QString("12 otvorenih"));
            QCOMPARE(wtr("Save failed: %1"), cyr ? QString("Грешка при чувању: %1") : QString("Greška pri čuvanju: %1"));
            QCOMPARE(wtr("Not in any catalog"), QString("Not in any catalog"));   // nepoznato ostaje
            QCoreApplication::removeTranslator(&t);
        }
        {   // poljski: 21 je „5+“ oblik (u srpskom je kao 1)
            QFile f(QStringLiteral(":/i18n/pl.po"));
            QVERIFY(f.open(QIODevice::ReadOnly));
            PoTranslator t;
            QVERIFY(t.loadPo(f.readAll(), QStringLiteral("pl")));
            QCOMPARE(t.rule().nplurals(), 3);
            QCOMPARE(t.rule().index(21), 2);
            QCOMPARE(t.rule().index(22), 1);
        }
        QCOMPARE(wtr("Apply"), QString("Apply"));                     // bez prevodioca: engleski izvor
        QCOMPARE(wtrn("%n open", 2), QString("2 open"));
    }

    void polkitIdentityOrderAndPrompts() {
        using polkithelpers::Identity;
        QList<Identity> ids{{"unix-user:root", "root", "root", 0}, {"unix-user:zoran", "zoran", "Zoran", 1002},
                            {"unix-user:alen", "alen", "Alen (alen)", 1000}, {"unix-user:ana", "ana", "ana", 1001}};
        const auto o = polkithelpers::orderIdentities(ids, 1000);
        QStringList users; for (const auto& i : o) users << i.user;
        QCOMPARE(users, QStringList({"alen", "ana", "zoran", "root"}));      // ja prvi, root poslednji
        QCOMPARE(polkithelpers::translatePrompt("Password: "), QString("Password"));
        QCOMPARE(polkithelpers::translatePrompt("pam_authenticate failed: Authentication failure"), QString("Wrong password"));
        QVERIFY(polkithelpers::translatePrompt("The account is locked due to 3 failed logins.").startsWith("The account is temporarily locked"));
        QCOMPARE(polkithelpers::translatePrompt("Unesi PIN"), QString("Unesi PIN"));
    }

    void polkitCallerDescription() {
        QTemporaryDir proc;
        QDir().mkpath(proc.filePath("4242"));
        { QFile f(proc.filePath("4242/cmdline")); QVERIFY(f.open(QIODevice::WriteOnly)); f.write(QByteArray("/usr/bin/gparted\0--opcija\0", 26)); }
        // pkexec šalje komandu: ona ima prednost
        QCOMPARE(polkithelpers::callerDescription({{"command_line", "/usr/bin/touch /x"}, {"polkit.subject-pid", "4242"}}, proc.path()),
                 QString("/usr/bin/touch /x"));
        QCOMPARE(polkithelpers::callerDescription({{"polkit.subject-pid", "4242"}}, proc.path()), QString("[4242] /usr/bin/gparted --opcija"));
        QCOMPARE(polkithelpers::callerDescription({{"polkit.subject-pid", "999999"}, {"polkit.caller-pid", "4242"}}, proc.path()),
                 QString("[4242] /usr/bin/gparted --opcija"));
        QCOMPARE(polkithelpers::callerDescription({{"polkit.subject-pid", "../4242"}}, proc.path()), QString());   // samo broj
        QCOMPARE(polkithelpers::callerDescription({}, proc.path()), QString());
    }

    void polkitDialogUsesThemeColors() {
        QTemporaryDir dir;
        { QFile f(dir.filePath("themes.toml")); QVERIFY(f.open(QIODevice::WriteOnly));
          f.write("[themes.nord_light]\nbg = \"#eceff4\"\nfg = \"#2e3440\"\naccent = \"#5e81ac\"\ndark_mode = false\n"); }
        { QFile f(dir.filePath("appearance.toml")); QVERIFY(f.open(QIODevice::WriteOnly)); f.write("theme = \"nord_light\"\n"); }
        const QVariantMap c = polkithelpers::themeColors(dir.filePath("appearance.toml"), {dir.filePath("themes.toml")});
        QCOMPARE(c["bg"].toString(), QString("#eceff4"));
        QCOMPARE(c["accent"].toString(), QString("#5e81ac"));
        QCOMPARE(c["dark"].toBool(), false);
        QVERIFY(c.contains("border"));                                         // podrazumevana kad tema nema
        const QVariantMap none = polkithelpers::themeColors(dir.filePath("nema.toml"), {});
        QCOMPARE(none["bg"].toString(), QString("#dee3ec"));                  // bez teme: Nordic Light
        QCOMPARE(none["dark"].toBool(), false);
        // slika korisnika kao u wavewm-lock: ~/.face pa AccountsService
        QDir().mkpath(dir.filePath("home")); QDir().mkpath(dir.filePath("accounts"));
        QCOMPARE(polkithelpers::avatarPath("alen", dir.filePath("home"), dir.filePath("accounts")), QString());
        { QFile f(dir.filePath("accounts/alen")); QVERIFY(f.open(QIODevice::WriteOnly)); f.write("png"); }
        QCOMPARE(polkithelpers::avatarPath("alen", dir.filePath("home"), dir.filePath("accounts")), dir.filePath("accounts/alen"));
        { QFile f(dir.filePath("home/.face")); QVERIFY(f.open(QIODevice::WriteOnly)); f.write("png"); }
        QCOMPARE(polkithelpers::avatarPath("alen", dir.filePath("home"), dir.filePath("accounts")), dir.filePath("home/.face"));
    }

    void menuParsesLabelsCommandsAndSeparators() {
        const auto items = menuitems::parse({"Terminal|alacritty", "  ", "bez-komande", "|samo-komanda", "Prazno|", "-", "-",
                                             "Postavke | wavewm-settings --x", "-"});
        QCOMPARE(items.size(), 3);                                   // duplirani i krajnji separator odbačeni
        QCOMPARE(items[0].label, QStringLiteral("Terminal"));
        QCOMPARE(items[0].command, QStringLiteral("alacritty"));
        QVERIFY(items[1].separator);
        QCOMPARE(items[2].command, QStringLiteral("wavewm-settings --x"));   // razmaci oko | se skidaju
        QVERIFY(menuitems::parse({"-", "A|b"}).first().label == QStringLiteral("A"));   // bez vodećeg separatora
    }
    void menuGeneratorBuildsCategoriesLikeOpenbox() {
        auto app = [](const char* name, const char* exec, const char* cats, bool term = false) {
            DesktopEntry e; e.name = QString::fromUtf8(name); e.exec = QString::fromUtf8(exec);
            e.categories = QString::fromUtf8(cats).split(u';', Qt::SkipEmptyParts); e.terminal = term; e.valid = true; e.icon = "x";
            return e;
        };
        const QList<DesktopEntry> apps{app("Firefox", "firefox", "Network;WebBrowser;"), app("GIMP", "gimp", "Graphics;2DGraphics;"),
                                       app("Inkscape", "inkscape", "Graphics;"), app("htop", "htop", "System;Monitor;", true),
                                       app("Čudno", "cudno", ""), app("Abiword", "abiword", "Office;")};
        const auto tree = menuitems::categoryTree(apps);
        QStringList names; for (const auto& c : tree) names << c.label;
        QCOMPARE(names, (QStringList{"Graphics", "Internet", "Office", "System", "Other"}));   // prazne kategorije se ne prikazuju
        QCOMPARE(tree[0].children.size(), 2);
        QCOMPARE(tree[0].children[0].label, QStringLiteral("GIMP"));                              // abecedno
        QVERIFY(!tree[0].icon.isEmpty());
        QVERIFY(tree[3].children[0].command.contains("htop"));
        QVERIFY(tree[3].children[0].command != QStringLiteral("htop"));                           // terminalski program ide kroz terminal
        QCOMPARE(tree[4].children[0].label, QString::fromUtf8("Čudno"));

        const auto parsed = menuitems::parse({"@kategorije", "-", "Terminal|kitty", "@programi", "@nepoznato"});
        QCOMPARE(parsed.size(), 4);                                                                // nepoznata @ stavka odbačena
        QCOMPARE(parsed[0].special, QStringLiteral("kategorije"));
        QCOMPARE(parsed[3].special, QStringLiteral("programi"));
        const auto flat = menuitems::expandSpecials(parsed, apps);
        QCOMPARE(flat[0].label, QStringLiteral("Graphics"));                                       // kategorije direktno na vrhu
        QVERIFY(flat[5].separator);
        QCOMPARE(flat[6].command, QStringLiteral("kitty"));
        QCOMPARE(flat.last().children.size(), tree.size());                                       // podmeni „Programi“
        QVERIFY(flat.last().command.isEmpty());
        const auto none = menuitems::expandSpecials(menuitems::parse({"@kategorije", "-", "A|b"}), {});
        QCOMPARE(none.size(), 1);                                                                  // bez programa nema praznih stavki ni viška separatora
        const auto v = menuitems::toVariant(flat).last().toMap();
        QCOMPARE(v.value("children").toList().size(), tree.size());
    }
    void menuLoadsFileOrFallsBackToDefaults() {
        QTemporaryDir dir;
        QCOMPARE(menuitems::load(dir.filePath("nema.toml")).size(), menuitems::defaults().size());
        put(dir.filePath("menu.toml"), "items = [\"Pretraga|firefox\", \"-\", \"Izlaz|pkill -x wavewm\"]\n");
        const auto items = menuitems::load(dir.filePath("menu.toml"));
        QCOMPARE(items.size(), 3);
        QCOMPARE(items[2].label, QStringLiteral("Izlaz"));
        put(dir.filePath("prazan.toml"), "items = []\n");
        QCOMPARE(menuitems::load(dir.filePath("prazan.toml")).size(), menuitems::defaults().size());
        QVERIFY(menuitems::defaults().size() >= 5);
        for (const auto& i : menuitems::defaults()) QVERIFY(i.separator || (!i.label.isEmpty() && !i.command.isEmpty()));
    }
    void menuFromSettingsBeatsMenuToml() {
        QTemporaryDir dir;
        put(dir.filePath("menu.toml"), "items = [\"Iz fajla|a\"]\n");
        put(dir.filePath("app.toml"), "[menu]\nitems = [\"Iz postavki|b\", \"-\", \"Drugo|c\"]\n");
        const auto fromSettings = menuitems::load(dir.filePath("menu.toml"), dir.filePath("app.toml"));
        QCOMPARE(fromSettings.size(), 3);
        QCOMPARE(fromSettings[0].label, QStringLiteral("Iz postavki"));
        // bez [menu] u postavkama važi menu.toml, a bez njega ugrađene stavke
        put(dir.filePath("app2.toml"), "theme = \"x\"\n");
        QCOMPARE(menuitems::load(dir.filePath("menu.toml"), dir.filePath("app2.toml"))[0].label, QStringLiteral("Iz fajla"));
        QCOMPARE(menuitems::load(dir.filePath("nema.toml"), dir.filePath("app2.toml")).size(), menuitems::defaults().size());
    }

    void gridFlowsTopToBottomThenNextColumn() {
        // visina 400, ćelija 100, margina 10 → (400-10)/100 = 3 reda
        const auto g = iconlayout::grid(7, QSize(90, 100), QSize(1000, 400), 10);
        QCOMPARE(g.size(), 7);
        QCOMPARE(g[0], QPoint(10, 10));
        QCOMPARE(g[1], QPoint(10, 110));
        QCOMPARE(g[2], QPoint(10, 210));
        QCOMPARE(g[3], QPoint(100, 10));      // nova kolona
        QCOMPARE(g[6], QPoint(190, 10));
        QCOMPARE(iconlayout::rowsFor(50, 100, 10), 1);   // uvijek bar jedan red
    }
    void clampKeepsIconInside() {
        const QSize item(90, 100), area(500, 400);
        QCOMPARE(iconlayout::clamp(QPoint(-50, -9), item, area), QPoint(0, 0));
        QCOMPARE(iconlayout::clamp(QPoint(9999, 9999), item, area), QPoint(410, 300));
        QCOMPARE(iconlayout::clamp(QPoint(30, 40), item, area), QPoint(30, 40));
        QCOMPARE(iconlayout::clamp(QPoint(30, 40), QSize(900, 900), area), QPoint(0, 0));   // veća od površine
    }
    void firstFreeSkipsOccupiedAndCascadesWhenFull() {
        const QSize cell(90, 100), area(300, 220);   // 2 reda x 3 kolone (margina 10)
        QCOMPARE(iconlayout::firstFree(cell, area, 10, {}), QPoint(10, 10));
        QCOMPARE(iconlayout::firstFree(cell, area, 10, {QRect(QPoint(10, 10), cell)}), QPoint(10, 110));
        // ikonica koja samo zadire u ćeliju ipak je zauzima (ovdje donji rub prve ćelije)
        QCOMPARE(iconlayout::firstFree(cell, area, 10, {QRect(QPoint(12, 100), QSize(10, 10))}), QPoint(10, 110));
        // a ona koja zadire u prvu i drugu ćeliju zauzima obje
        QCOMPARE(iconlayout::firstFree(cell, area, 10, {QRect(QPoint(12, 100), QSize(10, 30))}), QPoint(100, 10));
        QList<QRect> all;
        for (const QPoint& p : iconlayout::grid(6, cell, area, 10)) all << QRect(p, cell);
        const QPoint p = iconlayout::firstFree(cell, area, 10, all);
        QVERIFY(QRect(QPoint(0, 0), area).contains(QRect(p, cell)));     // i dalje unutar ekrana
    }

    void listsDesktopFilesFoldersAndFiles() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        put(d + "/b-app.desktop", app("Browser", "firefox %u"));
        put(d + "/a-app.desktop", app("Alpha", "alpha"));
        put(d + "/notes.txt", "x");
        put(d + "/.hidden.desktop", app("Skriven", "h"));
        put(d + "/bad.desktop", "[Desktop Entry]\nType=Application\nName=NemaExec\n");
        put(d + "/Docs/inner.txt", "x");
        put(dir.filePath("app.toml"), ("[desktop]\nicons = true\nfolder = \"" + d + "\"\n").toUtf8());
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        QVERIFY(be.enabled());
        QStringList names;
        for (const auto& it : be.itemList()) names << it.name;
        // mape prve, pa po imenu; skriveni i neispravni izostavljeni
        QCOMPARE(names, (QStringList{"Docs", "Alpha", "Browser", "notes.txt"}));
        const auto& docs = be.itemList()[0];
        QVERIFY(docs.dir);
        QCOMPARE(docs.program, QStringLiteral("xdg-open"));
        QCOMPARE(docs.args, (QStringList{d + "/Docs"}));
        QVERIFY(be.itemList()[3].icon.split(',').contains("text-x-generic"));   // txt: specifična pa generička
        QVERIFY(be.itemList()[1].icon.endsWith(",application-x-executable"));   // aplikacija: rezervna ikona
        const auto& browser = be.itemList()[2];
        QCOMPARE(browser.program, QStringLiteral("sh"));
        QCOMPARE(browser.args, (QStringList{"-c", "firefox"}));            // %u uklonjen
    }
    void untrustedDesktopFileIsNotLaunched() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        put(d + "/racun.pdf.desktop", app("Racun.pdf", "touch /tmp/ne-smije"));
        QFile(d + "/racun.pdf.desktop").setPermissions(QFileDevice::ReadOwner | QFileDevice::WriteOwner);   // preuzet fajl: bez +x
        put(d + "/ok.desktop", app("Terminal", "alacritty"));
        put(dir.filePath("app.toml"), ("[desktop]\nicons = true\nfolder = \"" + d + "\"\n").toUtf8());
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        const auto list = be.itemList();
        QCOMPARE(list.size(), 2);
        const auto bad = std::find_if(list.begin(), list.end(), [](const auto& i) { return i.id == QLatin1String("racun.pdf.desktop"); });
        QVERIFY(bad != list.end());
        QVERIFY(bad->untrusted);
        QCOMPARE(bad->name, QStringLiteral("racun.pdf.desktop"));     // pravo ime, ne lažni „Racun.pdf“
        QVERIFY(bad->icon.startsWith(QStringLiteral("dialog-warning")));
        const QStringList e = be.itemMenuEntries(QStringLiteral("racun.pdf.desktop"));
        QVERIFY(e[0].startsWith(QStringLiteral("Allow launching|chmod +x '")));
        QVERIFY(!e.join(u' ').contains(QStringLiteral("ne-smije")));     // komanda iz fajla se ne nudi
        const auto good = std::find_if(list.begin(), list.end(), [](const auto& i) { return i.id == QLatin1String("ok.desktop"); });
        QVERIFY(!good->untrusted);
        QCOMPARE(good->name, QStringLiteral("Terminal"));
        // „Dozvoli pokretanje“: ista komanda koju meni pokreće, pa se ikonica sama osvježi
        const QString allow = e[0].section(u'|', 1);
        QCOMPARE(QProcess::execute(QStringLiteral("sh"), {QStringLiteral("-c"), allow}), 0);
        auto trusted = [&] {
            for (const auto& i : be.itemList()) if (i.id == QLatin1String("racun.pdf.desktop")) return !i.untrusted;
            return false;
        };
        QTRY_VERIFY_WITH_TIMEOUT(trusted(), 3000);
    }

    void ctrlClickSelectionAndMultiMenu() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        put(d + "/a.txt", "a");
        put(d + "/b.txt", "b");
        put(d + "/c.txt", "c");
        put(dir.filePath("app.toml"), ("[desktop]\nicons = true\nfolder = \"" + d + "\"\n").toUtf8());
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        QSignalSpy spy(&be, &DesktopBackend::selectionChanged);
        be.select("a.txt", false);
        be.select("b.txt", true);                     // Ctrl+klik dodaje
        QCOMPARE(be.selection(), (QStringList{"a.txt", "b.txt"}));
        be.select("a.txt", true);                     // Ctrl+klik na izabranu je uklanja
        QCOMPARE(be.selection(), QStringList{"b.txt"});
        be.select("c.txt", false);                    // običan klik: samo ta
        QCOMPARE(be.selection(), QStringList{"c.txt"});
        be.select("nema.txt", true);                  // nepostojeća se ignoriše
        QCOMPARE(be.selection(), QStringList{"c.txt"});
        be.selectAll();
        QCOMPARE(be.selection().size(), 3);
        // meni za više izabranih: otvori sve + smeće za sve, bez preimenovanja i svojstava
        const QStringList e = be.itemMenuEntries("b.txt");
        QCOMPARE(e.size(), 3);
        QVERIFY(e[0].startsWith(QStringLiteral("Open all (3)|")));
        QVERIFY(e[2].startsWith(QStringLiteral("Move to trash (3)|gio trash ")));
        QVERIFY(e[2].contains("a.txt'") && e[2].contains("b.txt'") && e[2].contains("c.txt'"));
        be.clearSelection();
        QVERIFY(be.selection().isEmpty());
        QCOMPARE(be.itemMenuEntries("b.txt").size(), 6);   // opet meni jedne ikonice
        QVERIFY(spy.count() >= 5);
        QFile::remove(d + "/a.txt");                     // obrisana spolja ispada iz izbora
        be.selectAll();
        be.reload();
        QCOMPARE(be.selection().size(), 2);
    }

    void renameFileKeepsPositionAndSelection() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        put(d + "/stari.txt", "x");
        put(d + "/zauzeto.txt", "y");
        put(dir.filePath("app.toml"), ("[desktop]\nicons = true\nmode = \"free\"\nfolder = \"" + d + "\"\n").toUtf8());
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        be.setArea(QSize(800, 600));
        be.moveItem("stari.txt", 300, 200);
        be.select("stari.txt", false);
        QCOMPARE(be.editableName("stari.txt"), QStringLiteral("stari.txt"));
        QVERIFY(!be.rename("stari.txt", "  ").isEmpty());              // prazno
        QVERIFY(!be.rename("stari.txt", "a/b").isEmpty());             // kosa crta
        QVERIFY(!be.rename("stari.txt", "zauzeto.txt").isEmpty());     // postoji
        QVERIFY(QFile::exists(d + "/stari.txt"));
        QCOMPARE(be.rename("stari.txt", " novi.txt "), QString());
        QVERIFY(!QFile::exists(d + "/stari.txt"));
        QVERIFY(QFile::exists(d + "/novi.txt"));
        QCOMPARE(be.selection(), QStringList{"novi.txt"});
        bool found = false;
        for (const auto& i : be.itemList())
            if (i.id == QLatin1String("novi.txt")) { found = true; QCOMPARE(i.pos, QPoint(300, 200)); }   // položaj ostaje
        QVERIFY(found);
        QCOMPARE(be.rename("novi.txt", "Novi.txt"), QString());           // samo velika slova
        QVERIFY(QFile::exists(d + "/Novi.txt"));
    }

    void renameLauncherChangesNameInsideFile() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        put(d + "/term.desktop", "[Desktop Entry]\nType=Application\nName=Terminal\nName[sr]=Terminal sr\nExec=alacritty\nIcon=x\n\n[Desktop Action new]\nName=Novi prozor\nExec=alacritty\n");
        put(dir.filePath("app.toml"), ("[desktop]\nicons = true\nfolder = \"" + d + "\"\n").toUtf8());
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        QCOMPARE(be.rename("term.desktop", "Moj terminal"), QString());
        QFile f(d + "/term.desktop");
        QVERIFY(f.open(QIODevice::ReadOnly));
        const QString t = QString::fromUtf8(f.readAll());
        QVERIFY(t.contains("Name=Moj terminal\n"));
        QVERIFY(!t.contains("Name[sr]"));
        QVERIFY(t.contains("[Desktop Action new]\nName=Novi prozor"));        // akcije netaknute
        QVERIFY(QFileInfo(d + "/term.desktop").isExecutable());              // dozvola ostaje
        QCOMPARE(be.itemList().first().name, QStringLiteral("Moj terminal"));
        QCOMPARE(be.itemList().first().id, QStringLiteral("term.desktop"));
    }

    void propertiesAndExecutableToggle() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        put(d + "/skripta.sh", "#!/bin/sh\necho 1\n");
        put(d + "/Folder/a.bin", QByteArray(1500, 'x'));
        put(d + "/Folder/pod/b.bin", QByteArray(500, 'y'));
        put(d + "/go.desktop", "[Desktop Entry]\nType=Application\nName=Go\nComment=Pokreni go\nExec=go run %U\nTerminal=true\nIcon=x\n");
        put(dir.filePath("app.toml"), ("[desktop]\nicons = true\nfolder = \"" + d + "\"\n").toUtf8());
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        QVariantMap p = be.properties("skripta.sh");
        QCOMPARE(p["fileName"].toString(), QStringLiteral("skripta.sh"));
        QCOMPARE(p["folder"].toString(), QFileInfo(d).absoluteFilePath());
        QCOMPARE(p["size"].toString(), QStringLiteral("17 B"));
        QVERIFY(!p["executable"].toBool());
        QVERIFY(p["permissions"].toString().startsWith("-rw"));
        QVERIFY(be.setExecutable("skripta.sh", true));
        QVERIFY(be.properties("skripta.sh")["executable"].toBool());
        QVERIFY(be.properties("skripta.sh")["permissions"].toString().startsWith("-rwx"));
        QVERIFY(be.setExecutable("skripta.sh", false));
        QVERIFY(!QFileInfo(d + "/skripta.sh").isExecutable());
        p = be.properties("Folder");
        QVERIFY(p["dir"].toBool());
        QCOMPARE(p["type"].toString(), QStringLiteral("Folder"));
        QVERIFY(p["contents"].toString().startsWith("2 files, 1 folders"));
        QVERIFY(!be.setExecutable("Folder", true));
        p = be.properties("go.desktop");
        QVERIFY(p["launcher"].toBool());
        QCOMPARE(p["command"].toString(), QStringLiteral("go run %U"));
        QCOMPARE(p["comment"].toString(), QStringLiteral("Pokreni go"));
        QVERIFY(p["terminal"].toBool());
        QVERIFY(be.properties("nema").isEmpty());
        // zahtjev iz menija (drugi proces): izbor + signal za QML
        QSignalSpy ren(&be, &DesktopBackend::renameRequested);
        QSignalSpy pro(&be, &DesktopBackend::propertiesRequested);
        be.handleCommand("rename", "skripta.sh");
        be.handleCommand("properties", "Folder");
        be.handleCommand("properties", "nema");
        QCOMPARE(ren.count(), 1);
        QCOMPARE(pro.count(), 1);
        QCOMPARE(be.selection(), QStringList{"Folder"});
    }

    void itemMenuOpensAndTrashesWithQuoting() {
        QTemporaryDir dir;
        QVERIFY(dir.isValid());
        QFile f(dir.filePath(QStringLiteral("it's a file.txt")));
        QVERIFY(f.open(QIODevice::WriteOnly));
        f.close();
        const QString app = dir.filePath(QStringLiteral("app.toml"));
        QFile a(app);
        QVERIFY(a.open(QIODevice::WriteOnly));
        a.write(QStringLiteral("[desktop]\nicons = true\nfolder = \"%1\"\n").arg(dir.path()).toUtf8());
        a.close();
        DesktopBackend b(app, dir.filePath(QStringLiteral("pos.json")));
        const QStringList e = b.itemMenuEntries(QStringLiteral("it's a file.txt"));
        QCOMPARE(e.size(), 6);
        QVERIFY(e[0].startsWith(QStringLiteral("Open|'xdg-open' '")));
        QVERIFY(e[0].contains(QStringLiteral("it'\\''s a file.txt")));   // navodnik u imenu je izbjegnut
        QVERIFY(e[1].startsWith(QStringLiteral("Rename")));
        QVERIFY(e[1].endsWith(QStringLiteral("wavewm-desktop --rename 'it'\\''s a file.txt'")));
        QCOMPARE(e[2], QStringLiteral("-"));
        QVERIFY(e[3].startsWith(QStringLiteral("Move to trash|gio trash '")));
        QVERIFY(e[5].startsWith(QStringLiteral("Properties|wavewm-desktop --properties '")));
        QVERIFY(b.itemMenuEntries(QStringLiteral("nema.txt")).isEmpty());
    }

    void lockedGridIgnoresMovesAndIsOrdered() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        for (const char* n : {"a", "b", "c", "d"}) put(d + "/" + n + ".desktop", app(n, n));
        put(dir.filePath("app.toml"), ("[desktop]\nicons = true\nmode = \"grid\"\nsize = 64\nfolder = \"" + d + "\"\n").toUtf8());
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        be.setArea(QSize(1000, 2 * be.cellHeight() + 12));      // dva reda
        QVERIFY(be.locked());
        QCOMPARE(be.itemList()[0].pos, QPoint(12, 12));
        QCOMPARE(be.itemList()[1].pos, QPoint(12, 12 + be.cellHeight()));
        QCOMPARE(be.itemList()[2].pos, QPoint(12 + be.cellWidth(), 12));
        be.moveItem("a.desktop", 500, 300);                     // zaključano: ništa
        QCOMPARE(be.itemList()[0].pos, QPoint(12, 12));
        QVERIFY(!QFileInfo::exists(dir.filePath("pos.json")));  // ni zapisano
    }
    void freeModeRemembersPositionsAcrossRestarts() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        for (const char* n : {"a", "b"}) put(d + "/" + n + ".desktop", app(n, n));
        put(dir.filePath("app.toml"), ("[desktop]\nicons = true\nmode = \"free\"\nfolder = \"" + d + "\"\n").toUtf8());
        {
            DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
            be.setArea(QSize(1200, 800));
            QVERIFY(!be.locked());
            // nove ikonice dobijaju različita mjesta
            QVERIFY(be.itemList()[0].pos != be.itemList()[1].pos);
            be.moveItem("b.desktop", 400, 300);
            be.moveItem("a.desktop", 99999, -50);               // izvan površine: vraća se unutra
            QCOMPARE(be.itemList()[1].pos, QPoint(400, 300));
            QVERIFY(QRect(QPoint(0, 0), be.area()).contains(QRect(be.itemList()[0].pos, QSize(be.cellWidth(), be.cellHeight()))));
        }
        DesktopBackend again(dir.filePath("app.toml"), dir.filePath("pos.json"));
        again.setArea(QSize(1200, 800));
        again.reload();
        QCOMPARE(again.itemList()[1].pos, QPoint(400, 300));    // preživjelo restart
    }
    void newFileInFreeModeDoesNotLandOnExistingIcon() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        put(d + "/a.desktop", app("a", "a"));
        put(dir.filePath("app.toml"), ("[desktop]\nicons = true\nmode = \"free\"\nfolder = \"" + d + "\"\n").toUtf8());
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        be.setArea(QSize(1200, 800));
        be.moveItem("a.desktop", 12, 12);
        put(d + "/b.desktop", app("b", "b"));
        be.reload();
        QCOMPARE(be.itemList().size(), 2);
        const QSize cell(be.cellWidth(), be.cellHeight());
        QVERIFY(!QRect(be.itemList()[0].pos, cell).intersects(QRect(be.itemList()[1].pos, cell)));
    }
    void modeSwitchKeepsFreePositions() {
        QTemporaryDir dir;
        const QString d = dir.filePath("Desktop");
        put(d + "/a.desktop", app("a", "a"));
        put(d + "/b.desktop", app("b", "b"));
        const auto cfg = [&](const char* mode) {
            put(dir.filePath("app.toml"), (QByteArray("[desktop]\nicons = true\nmode = \"") + mode + "\"\nfolder = \"" + d.toUtf8() + "\"\n"));
        };
        cfg("free");
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        be.setArea(QSize(1200, 800));
        be.moveItem("b.desktop", 600, 400);
        cfg("grid");
        be.reload();
        QVERIFY(be.locked());
        QCOMPARE(be.itemList()[1].pos.y(), 12 + be.cellHeight());   // u mreži, ne na 600,400
        cfg("free");
        be.reload();
        QCOMPARE(be.itemList()[1].pos, QPoint(600, 400));           // slobodni položaj je sačuvan
    }
    void systemStatsParsing() {
        // CPU: dva čitanja /proc/stat; idle + iowait
        const auto a = sysstats::parseProcStat("cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 1 2 3\n");
        const auto b = sysstats::parseProcStat("cpu  200 0 200 1300 100 0 0 0 0 0\n");
        QCOMPARE(a.total, quint64(1000));
        QCOMPARE(a.idle, quint64(800));
        QCOMPARE(sysstats::cpuPercent(a, b), 25.0);                    // 200 od 800 zauzeto
        QCOMPARE(sysstats::cpuPercent(b, b), -1.0);
        QCOMPARE(sysstats::parseProcStat("smece").total, quint64(0));
        // RAM: MemAvailable; stari kernel: Free + Buffers + Cached
        auto m = sysstats::parseMeminfo("MemTotal:       16000000 kB\nMemFree:  1000 kB\nMemAvailable:   12000000 kB\n");
        QCOMPARE(m.percent(), 25.0);
        m = sysstats::parseMeminfo("MemTotal: 1000 kB\nMemFree: 300 kB\nBuffers: 100 kB\nCached: 100 kB\n");
        QCOMPARE(m.percent(), 50.0);
        QCOMPARE(sysstats::parseMeminfo("").percent(), -1.0);

        // temperatura: coretemp „Package“ ima prednost nad acpitz i nad jezgrom
        QTemporaryDir root;
        auto put2 = [&](const QString& rel, const QByteArray& v) {
            QDir().mkpath(QFileInfo(root.filePath(rel)).path());
            QFile f(root.filePath(rel)); QVERIFY(f.open(QIODevice::WriteOnly)); f.write(v);
        };
        QCOMPARE(sysstats::cpuTemperature(root.path()), -1.0);         // nema senzora
        put2("sys/class/thermal/thermal_zone0/type", "acpitz\n");
        put2("sys/class/thermal/thermal_zone0/temp", "38000\n");
        QCOMPARE(sysstats::cpuTemperature(root.path()), 38.0);          // samo zona
        put2("sys/class/thermal/thermal_zone1/type", "x86_pkg_temp\n");
        put2("sys/class/thermal/thermal_zone1/temp", "47000\n");
        QCOMPARE(sysstats::cpuTemperature(root.path()), 47.0);          // zona procesora
        put2("sys/class/hwmon/hwmon0/name", "acpitz\n");
        put2("sys/class/hwmon/hwmon0/temp1_input", "40000\n");
        put2("sys/class/hwmon/hwmon1/name", "coretemp\n");
        put2("sys/class/hwmon/hwmon1/temp1_label", "Core 0\n");
        put2("sys/class/hwmon/hwmon1/temp1_input", "50000\n");
        put2("sys/class/hwmon/hwmon1/temp2_label", "Package id 0\n");
        put2("sys/class/hwmon/hwmon1/temp2_input", "55500\n");
        QCOMPARE(sysstats::cpuTemperature(root.path()), 55.5);
        put2("sys/class/hwmon/hwmon2/name", "k10temp\n");                // AMD: Tctl
        put2("proc/stat", "cpu  100 0 100 700 100 0 0 0\n");
        put2("proc/meminfo", "MemTotal: 2097152 kB\nMemAvailable: 1048576 kB\n");
        SystemStats st(nullptr, root.path());
        st.sample();
        QCOMPARE(st.stats().value("ram").toDouble(), 50.0);
        QCOMPARE(st.stats().value("ramTotalGb").toDouble(), 2.0);
        QCOMPARE(st.stats().value("temp").toDouble(), 55.5);
    }

    void pomodoroCycle() {
        QTemporaryDir dir;
        qint64 now = QDateTime(QDate(2026, 11, 26), QTime(9, 0)).toMSecsSinceEpoch();
        auto clock = [&] { return now; };
        const QString state = dir.filePath("pomodoro.json");
        Pomodoro p(nullptr, state, clock);
        p.configure(25, 5, 15, 2);
        QSignalSpy fin(&p, &Pomodoro::finished);
        QCOMPARE(p.phase(), QStringLiteral("work"));
        QVERIFY(!p.running());
        QCOMPARE(p.remaining(), 25 * 60);
        p.start();
        now += 10 * 60 * 1000;
        QCOMPARE(p.remaining(), 15 * 60);
        p.pause();                                          // pauza čuva ostatak
        now += 60 * 60 * 1000;
        QCOMPARE(p.remaining(), 15 * 60);
        p.toggle();                                         // nastavi
        QVERIFY(p.running());
        now += 15 * 60 * 1000;
        p.tick();                                           // rad gotov → pauza kreće sama
        QCOMPARE(p.phase(), QStringLiteral("break"));
        QVERIFY(p.running());
        QCOMPARE(p.doneToday(), 1);
        QCOMPARE(fin.count(), 1);
        QVERIFY(fin.at(0).at(1).toString().contains("Break: 5 min"));
        now += 5 * 60 * 1000;
        p.tick();                                           // pauza gotova → rad čeka korisnika
        QCOMPARE(p.phase(), QStringLiteral("work"));
        QVERIFY(!p.running());
        QCOMPARE(p.round(), 2);
        QCOMPARE(fin.count(), 2);
        p.start();
        now += 25 * 60 * 1000;
        p.tick();                                           // 2. od 2 rada → duga pauza
        QCOMPARE(p.phase(), QStringLiteral("long"));
        QCOMPARE(p.remaining(), 15 * 60);
        QCOMPARE(p.doneToday(), 2);
        // novi program (restart wavewm-desktop-a) nastavlja isto stanje
        {
            Pomodoro q(nullptr, state, clock);
            q.configure(25, 5, 15, 2);
            QCOMPARE(q.phase(), QStringLiteral("long"));
            QVERIFY(q.running());
            QCOMPARE(q.doneToday(), 2);
        }
        p.skip();                                           // preskočena duga pauza: krug 1, bez obaveštenja
        QCOMPARE(p.round(), 1);
        QCOMPARE(fin.count(), 3);                           // preskakanje ne šalje obaveštenje
        p.start();
        p.skip();                                           // preskočen rad se ne broji
        QCOMPARE(p.doneToday(), 2);
        now += 24LL * 3600 * 1000;                          // sutra: „danas“ kreće od nule
        QCOMPARE(p.doneToday(), 0);
        p.reset();
        QCOMPARE(p.phase(), QStringLiteral("work"));
        QVERIFY(!p.running());
        QCOMPARE(p.round(), 1);
    }

    void countdownTargets() {
        QCOMPARE(countdown::parseTarget("2026-12-31 18:00"), QDateTime(QDate(2026, 12, 31), QTime(18, 0)));
        QCOMPARE(countdown::parseTarget("2026-12-31T18:00"), QDateTime(QDate(2026, 12, 31), QTime(18, 0)));
        QCOMPARE(countdown::parseTarget(" 2027-01-07 "), QDateTime(QDate(2027, 1, 7), QTime(0, 0)));
        QCOMPARE(countdown::parseTarget("31.12.2026. 18:30"), QDateTime(QDate(2026, 12, 31), QTime(18, 30)));
        QCOMPARE(countdown::parseTarget("7.1.2027."), QDateTime(QDate(2027, 1, 7), QTime(0, 0)));
        QVERIFY(!countdown::parseTarget("sutra").isValid());
        QVERIFY(!countdown::parseTarget("2026-13-45").isValid());
        QVERIFY(!countdown::parseTarget("").isValid());
        // iz appearance.toml u backend
        QTemporaryDir dir;
        put(dir.filePath("app.toml"), "[widgets]\nsystem = true\npomodoro = true\npomodoro_work = 999\ncountdown = true\n"
                                      "countdown_label = \"Godišnji odmor\"\ncountdown_to = \"2027-07-01 08:00\"\n");
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        QVERIFY(be.enabled());                                       // samo widgeti, bez ikonica
        QVERIFY(be.systemWidget() && be.pomodoroWidget() && be.countdownWidget());
        QCOMPARE(be.countdownLabel(), QStringLiteral("Godišnji odmor"));
        QCOMPARE(be.countdownTarget(), double(QDateTime(QDate(2027, 7, 1), QTime(8, 0)).toMSecsSinceEpoch()));
        QCOMPARE(be.pomodoro()->total(), 180 * 60);                   // ograničeno na 180 min
    }

    void wallpaperFromRootAndConfigParsing() {
        QTemporaryDir dir;
        put(dir.filePath("wall.png"), "x");
        // [wallpaper] više ne čita: pozadinu crta WM na root, a desktop prikazuje to što je na rootu
        put(dir.filePath("app.toml"), ("[wallpaper]\npath = \"" + dir.filePath("wall.png") + "\"\nmode = \"tile\"\n"
                                       "[desktop]\nicons = true\nsize = 500\nfolder = \"" + dir.filePath("none") + "\"\n").toUtf8());
        qunsetenv("DISPLAY");
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        QVERIFY(!be.hasWallpaper());                                // nema X-a/_XROOTPMAP_ID: maska oko ikonica
        QCOMPARE(be.iconSize(), 128);                               // ograničeno na 32..128
        QCOMPARE(be.itemList().size(), 0);                          // folder ne postoji: prazno, bez pada
        QSignalSpy spy(&be, &DesktopBackend::wallpaperChanged);
        QImage img(400, 200, QImage::Format_RGB32);
        img.fill(QColor(10, 20, 30));
        for (int y = 0; y < 200; ++y) for (int x = 200; x < 400; ++x) img.setPixel(x, y, qRgb(200, 100, 50));
        be.backdrop()->setImageForTest(img);                        // kao da je WM postavio pozadinu
        QVERIFY(be.hasWallpaper());
        QCOMPARE(spy.count(), 1);
        const int serial = be.wallpaperSerial();
        // desni „monitor“ dobija svoj deo slike
        RootBackdropProvider prov(be.backdrop());
        QSize sz;
        const QImage right = prov.requestImage(QStringLiteral("200,0,200,200/%1").arg(serial), &sz, QSize());
        QCOMPARE(sz, QSize(200, 200));
        QCOMPARE(right.pixel(0, 0), qRgb(200, 100, 50));
        const QImage left = prov.requestImage(QStringLiteral("0,0,200,200/%1").arg(serial), &sz, QSize());
        QCOMPARE(left.pixel(199, 199), qRgb(10, 20, 30));
        // ekran delom van slike: ostatak crn, bez pada; loš ID: prazno
        const QImage out = prov.requestImage(QStringLiteral("300,100,200,200/1"), &sz, QSize());
        QCOMPARE(out.size(), QSize(200, 200));
        QCOMPARE(out.pixel(0, 0), qRgb(200, 100, 50));
        QCOMPARE(out.pixel(150, 150), qRgb(0, 0, 0));
        QVERIFY(prov.requestImage(QStringLiteral("smece"), &sz, QSize()).isNull());
        QVERIFY(prov.requestImage(QStringLiteral("0,0,99999,10/1"), &sz, QSize()).isNull());
        // ZPixmap sa X-a: BGRX (LSB) i XRGB (MSB)
        const uchar lsb[8] = {30, 20, 10, 0, 3, 2, 1, 0};
        const uchar msb[8] = {0, 10, 20, 30, 0, 1, 2, 3};
        QCOMPARE(RootBackdrop::fromZPixmap(lsb, 2, 1, false).pixel(0, 0), qRgb(10, 20, 30));
        QCOMPARE(RootBackdrop::fromZPixmap(msb, 2, 1, true).pixel(1, 0), qRgb(1, 2, 3));
        QCOMPARE(RootBackdrop::parseId("10,20,30,40/7"), QRect(10, 20, 30, 40));
        put(dir.filePath("app.toml"), "[desktop]\nicons = false\n");
        be.reload();
        QVERIFY(!be.enabled());
    }
    void disabledSignalWhenIconsOff() {
        QTemporaryDir dir;
        put(dir.filePath("app.toml"), "[desktop]\nicons = true\n");
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        QSignalSpy spy(&be, &DesktopBackend::disabled);
        be.reload();
        QCOMPARE(spy.count(), 0);
        put(dir.filePath("app.toml"), "[desktop]\nicons = false\n");
        be.reload();
        QCOMPARE(spy.count(), 1);
    }
    void widgetsKeepProgramRunningWithoutIcons() {
        QTemporaryDir dir;
        put(dir.filePath("Desktop/a.txt"), "x");
        put(dir.filePath("app.toml"), ("theme = \"nordic-light\"\n[desktop]\nicons = false\nfolder = \"" + dir.filePath("Desktop") +
                                       "\"\n[widgets]\nclock = true\nweather = true\nposition = \"bottom-left\"\n").toUtf8());
        put(dir.filePath("themes.toml"), "[themes.nordic-light]\nbg = \"#dee3ec\"\nfg = \"#2e3440\"\naccent = \"#486384\"\ndark_mode = false\n");
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        be.setThemeFiles({dir.filePath("themes.toml")});
        QSignalSpy spy(&be, &DesktopBackend::disabled);
        be.reload();
        QCOMPARE(spy.count(), 0);                                    // widgeti: program radi i bez ikonica
        QVERIFY(be.enabled() && !be.iconsShown() && be.clockWidget() && be.weatherWidget());
        QCOMPARE(be.itemList().size(), 0);                          // ikonice se ne prikazuju
        QCOMPARE(be.widgetCorner(), QStringLiteral("bottom-left"));
        QCOMPARE(be.colors().value("bg").toString(), QStringLiteral("#dee3ec"));   // boje teme
        QCOMPARE(be.colors().value("dark").toBool(), false);
        // pravougaonici widgeta ulaze u masku (zaobljeni)
        be.setWidgetRects({QVariantMap{{"x", 10}, {"y", 20}, {"w", 300}, {"h", 120}}, QVariantMap{{"x", 0}, {"y", 0}, {"w", 0}, {"h", 5}}});
        const QRegion r = be.widgetRegion();
        QVERIFY(r.contains(QPoint(160, 80)));
        QVERIFY(!r.contains(QPoint(10, 20)));                         // ugao je zaobljen
        QVERIFY(!r.contains(QPoint(5, 5)));
        put(dir.filePath("app.toml"), "[widgets]\nposition = \"negdje\"\n");
        be.reload();
        QCOMPARE(spy.count(), 1);                                    // ništa uključeno: gasi se
        QCOMPARE(be.widgetCorner(), QStringLiteral("top-right"));
    }
    void worldClockTimes() {
        const QDateTime now(QDate(2026, 11, 27), QTime(14, 0), QTimeZone::utc());
        const QVariantList rows = worldclock::times({"Asia/Tokyo", "America/New_York", "Nema/Grada", "Asia/Kathmandu", "UTC"}, now);
        QCOMPARE(rows.size(), 4);                                     // nepoznata zona se preskače
        const QVariantMap tokyo = rows[0].toMap(), ny = rows[1].toMap(), ktm = rows[2].toMap(), utc = rows[3].toMap();
        QCOMPARE(tokyo.value("name").toString(), QString("Tokyo"));
        QCOMPARE(tokyo.value("time").toString(), QString("23:00"));
        QCOMPARE(tokyo.value("offset").toString(), QString("UTC+9"));
        QVERIFY(tokyo.value("night").toBool());                       // 23 h
        QCOMPARE(ny.value("name").toString(), QString("New York"));
        QCOMPARE(ny.value("time").toString(), QString("09:00"));
        QCOMPARE(ny.value("offset").toString(), QString("UTC") + QChar(0x2212) + "5");
        QVERIFY(!ny.value("night").toBool());
        QCOMPARE(ktm.value("time").toString(), QString("19:45"));
        QCOMPARE(ktm.value("offset").toString(), QString("UTC+5:45"));
        QCOMPARE(ktm.value("name").toString(), QString("Kathmandu"));   // nije na listi: ime iz zone
        QCOMPARE(utc.value("offset").toString(), QString("UTC"));
        QCOMPARE(worldcities::displayName("America/Argentina/Buenos_Aires"), QString("Buenos Aires"));
        QCOMPARE(worldcities::displayName("America/Port_of_Spain"), QString("Port of Spain"));
    }
    void shiftRotation() {
        const QStringList p = shifts::parsePattern(" d, D;n  N,o,- ");
        QCOMPARE(p, QStringList({"D", "D", "N", "N", "O", "-"}));
        const QDate start(2026, 11, 26);
        QCOMPARE(shifts::tokenFor(p, start, start), QString("D"));
        QCOMPARE(shifts::tokenFor(p, start, start.addDays(2)), QString("N"));
        QCOMPARE(shifts::tokenFor(p, start, start.addDays(6)), QString("D"));       // ukrug
        QCOMPARE(shifts::tokenFor(p, start, start.addDays(-1)), QString("-"));      // i unazad
        QCOMPARE(shifts::tokenFor(p, start, start.addDays(-6)), QString("D"));
        QVERIFY(shifts::tokenFor({}, start, start).isEmpty());
        QVERIFY(shifts::tokenFor(p, QDate(), start).isEmpty());
        QCOMPARE(shifts::parseDate("27.11.2026."), QDate(2026, 11, 27));
        QCOMPARE(shifts::parseDate("2026-11-27"), QDate(2026, 11, 27));
        QVERIFY(!shifts::parseDate("sutra").isValid());
        QCOMPARE(shifts::name("N"), QString("Night"));
        QCOMPARE(shifts::name("-"), QString("Day off"));
        QCOMPARE(shifts::name("12H"), QString("12H"));
        QVERIFY(shifts::isOff("O") && !shifts::isOff("D"));
        QVERIFY(shifts::color("D") != shifts::color("N"));
        QCOMPARE(shifts::shortDay(QDate(2026, 11, 27)), QString("Fri"));
    }
    // oznake smena: u podešavanjima interni kod, korisnik vidi i kuca oznaku na svom jeziku
    void shiftCodesFollowTheLanguage() {
        // engleski (bez prevodioca): J = Morning → "M", S = After night → "R"
        QCOMPARE(shifts::abbr("J"), QString("M"));
        QCOMPARE(shifts::abbr("S"), QString("R"));
        QCOMPARE(shifts::abbr("12H"), QString("12H"));                       // svoja oznaka ostaje
        QCOMPARE(shifts::parseInput("d, n, r, o"), QStringList({"D", "N", "S", "O"}));
        QCOMPARE(shifts::parseInput("D N S O"), QStringList({"D", "N", "S", "O"}));   // stari unos (interni kodovi)
        QCOMPARE(shifts::displayPattern({"D", "J", "P", "GO", "B"}), QString("D, M, A, V, SL"));
        auto load = [](wavei18n::PoTranslator& t, const QString& lang) {
            QFile f(QStringLiteral(":/i18n/%1.po").arg(lang));
            return f.open(QIODevice::ReadOnly) && t.loadPo(f.readAll(), lang);
        };
        {   // nemački: S = Spät (popodnevna), F = Früh; "S" se tumači kao nemačka oznaka, ne kao interni kod
            wavei18n::PoTranslator t;
            QVERIFY(load(t, "de"));
            QCoreApplication::installTranslator(&t);
            QCOMPARE(shifts::abbr("P"), QString("S"));
            QCOMPARE(shifts::abbr("J"), QString("F"));
            QCOMPARE(shifts::tokenFromInput("s"), QString("P"));
            QCOMPARE(shifts::parseInput("T, N, NN, FR"), QStringList({"D", "N", "S", "O"}));
            QCOMPARE(shifts::dayInfo({"P"}, QDate(2026, 1, 1), {}, {}, QDate(2026, 1, 1), QDate(2026, 1, 1)).value("abbr").toString(), QString("S"));
            QCOMPARE(wtr("Apply"), QString("Anwenden"));                       // kontekst ne smeta običnom tekstu
            QCoreApplication::removeTranslator(&t);
        }
        {   // ćirilica: interni kodovi su latinični, a prikaz i unos ćirilični
            wavei18n::PoTranslator t;
            QVERIFY(load(t, "sr"));
            QCoreApplication::installTranslator(&t);
            QCOMPARE(shifts::displayPattern({"D", "N", "S", "O", "GO"}), QString("Д, Н, С, О, ГО"));
            QCOMPARE(shifts::parseInput("Д, Н, С, О"), QStringList({"D", "N", "S", "O"}));
            QCoreApplication::removeTranslator(&t);
        }
        // u svakom jeziku su oznake različite (inače unos ne bi bio jednoznačan)
        for (const wavei18n::Language& l : wavei18n::languages()) {
            wavei18n::PoTranslator t;
            if (l.code != u"en") QVERIFY2(load(t, l.code), qPrintable(l.code));
            if (l.code != u"en") QCoreApplication::installTranslator(&t);
            QStringList seen;
            for (const shifts::Kind& k : shifts::kinds()) {
                const QString a = shifts::abbr(QLatin1String(k.token)).toUpper();
                QVERIFY2(!a.isEmpty() && !seen.contains(a), qPrintable(l.code + QStringLiteral(": ") + a));
                seen << a;
                QCOMPARE(shifts::tokenFromInput(a), QString::fromLatin1(k.token));   // ide u oba smera
            }
            QCoreApplication::removeTranslator(&t);
        }
    }
    void shiftModelsTimesAndChanges() {
        // Alenov raspored: 28. dnevna, 29. noćna (do jutra 30.), 30. posle noćne, 1. slobodan, 2. opet dnevna
        const QStringList p = shifts::parsePattern("D, N, S, O");
        const QDate start(2026, 11, 28);
        const QStringList expect{"D", "N", "S", "O", "D", "N", "S", "O"};
        for (int i = 0; i < expect.size(); ++i) QCOMPARE(shifts::tokenFor(p, start, start.addDays(i)), expect[i]);
        QCOMPARE(shifts::tokenFor(p, start, QDate(2026, 11, 27)), QString("O"));   // dan pre: slobodan
        QCOMPARE(shifts::cycleIndex(4, start, QDate(2026, 11, 27)), 3);
        QCOMPARE(shifts::name("S"), QString("After night"));
        QVERIFY(shifts::isOff("S") && shifts::isOff("GO") && !shifts::isOff("24"));
        // svi gotovi modeli koriste samo poznate oznake
        for (const auto& pr : shifts::presets())
            for (const QString& tok : shifts::parsePattern(QString::fromUtf8(pr.pattern))) QVERIFY2(shifts::kind(tok), pr.id);
        // radno vreme
        const QString dash(QChar(0x2013));
        QCOMPARE(shifts::normalizeTime("7-19"), "07" + dash + "19");
        QCOMPARE(shifts::normalizeTime(" 06:30 - 18:30 "), "06:30" + dash + "18:30");
        QVERIFY(shifts::normalizeTime("25-7").isEmpty());
        QVERIFY(shifts::normalizeTime("sutra").isEmpty());
        auto times = shifts::parseTimes({"D=08-20", "N=", "X=loše"});
        QCOMPARE(times.value("D"), "08" + dash + "20");
        QVERIFY(!times.contains("N"));                                  // prazno = bez vremena
        QCOMPARE(times.value("J"), "06" + dash + "14");                 // podrazumevano
        // izmene pojedinačnih dana
        const auto ov = shifts::parseOverrides({"2026-12-06=go", "loše", "32.1.2026.=D", "29.11.2026.=D"});
        QCOMPARE(ov.size(), 2);
        QCOMPARE(ov.value(QDate(2026, 12, 6)), QString("GO"));
        QCOMPARE(shifts::formatOverrides(ov), QStringList({"2026-11-29=D", "2026-12-06=GO"}));
        const QVariantMap d = shifts::dayInfo(p, start, ov, times, QDate(2026, 11, 29), QDate(2026, 11, 27));
        QCOMPARE(d.value("token").toString(), QString("D"));
        QVERIFY(d.value("override").toBool());
        QCOMPARE(d.value("plannedName").toString(), QString("Night"));
        QCOMPARE(d.value("time").toString(), "08" + dash + "20");
        QVERIFY(!d.value("today").toBool() && !d.value("past").toBool());
    }
    void teaTimerRunsAndSurvivesRestart() {
        QTemporaryDir dir;
        const QString path = dir.filePath("tea.json");
        qint64 now = 1'000'000;
        auto clock = [&] { return now; };
        TeaTimer t(nullptr, path, clock);
        QVERIFY(!t.running());
        QSignalSpy done(&t, &TeaTimer::finished);
        t.start("Green", 180);
        QVERIFY(t.running());
        QCOMPARE(t.remaining(), 180);
        QCOMPARE(t.name(), QString("Green"));
        now += 60'000;
        t.tick();
        QCOMPARE(t.remaining(), 120);
        {
            TeaTimer again(nullptr, path, clock);                       // restart programa
            QVERIFY(again.running());
            QCOMPARE(again.remaining(), 120);
            QCOMPARE(again.total(), 180);
        }
        now += 121'000;
        t.tick();
        QVERIFY(!t.running());
        QCOMPARE(done.count(), 1);
        QCOMPARE(done.at(0).at(0).toString(), QString("Green is ready"));
        t.tick();
        QCOMPARE(done.count(), 1);                                      // samo jednom
        t.start("  ", 5);                                               // bez imena
        QCOMPARE(t.name(), QString("Tea"));
        t.cancel();
        QVERIFY(!t.running());
        now += 10'000; t.tick();
        QCOMPARE(done.count(), 1);                                      // otkazan ne javlja
        TeaTimer after(nullptr, path, clock);
        QVERIFY(!after.running());
    }
    void quoteOfTheDay() {
        const QStringList b = quotes::builtin();
        QVERIFY(b.size() >= 40);
        for (const QString& q : b) QVERIFY2(q.contains(QString::fromUtf8(" — ")), qPrintable(q));
        const QDate d(2026, 11, 27);
        QCOMPARE(quotes::pick(b, d), quotes::pick(b, d));               // ceo dan isti
        QVERIFY(quotes::pick(b, d).value("index") != quotes::pick(b, d.addDays(1)).value("index"));
        QCOMPARE(quotes::pick(b, d, 1).value("index"), quotes::pick(b, d.addDays(1)).value("index"));   // „sledeći“
        const QStringList mine = quotes::parse("# komentar\n\nStrpljen — spašen. — narodna\nserendipity - srećna slučajnost\nbez autora\n");
        QCOMPARE(mine.size(), 3);
        QVariantMap m = quotes::pick({mine[0]}, d);
        QCOMPARE(m.value("text").toString(), QString("Strpljen — spašen."));   // poslednji „ — “ deli autora
        QCOMPARE(m.value("author").toString(), QString("narodna"));
        m = quotes::pick({mine[1]}, d);
        QCOMPARE(m.value("author").toString(), QString("srećna slučajnost"));
        m = quotes::pick({mine[2]}, d);
        QCOMPARE(m.value("text").toString(), QString("bez autora"));
        QVERIFY(m.value("author").toString().isEmpty());
        QVERIFY(quotes::pick({}, d).isEmpty());
    }
    void wave3Config() {
        QTemporaryDir dir;
        qputenv("XDG_DATA_HOME", dir.filePath("data").toUtf8());
        put(dir.filePath("app.toml"), ("[widgets]\nworld_clock = true\nworld_zones = [\"Asia/Tokyo\", \"Asia/Tokyo\", \" \"]\n"
                                       "shifts = true\nshift_pattern = \"D, N, O\"\nshift_start = \"" +
                                       QDate::currentDate().toString(Qt::ISODate) + "\"\n"
                                       "tea = true\ntea_presets = [\"Zeleni:3\", \"loše\", \"Crni:0\", \":5\", \"Mate:7\"]\n"
                                       "quote = true\nquote_title = \"Reč dana\"\nquote_source = \"file\"\n").toUtf8());
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        be.reload();
        QVERIFY(be.enabled() && be.worldWidget() && be.shiftsWidget() && be.teaWidget() && be.quoteWidget());
        QCOMPARE(be.worldZones(), QStringList({"Asia/Tokyo"}));
        QCOMPARE(be.worldTimes().size(), 1);
        QVERIFY(be.shiftsSet());
        const QVariantList days = be.shiftDays(4);
        QCOMPARE(days.size(), 4);
        QCOMPARE(days[0].toMap().value("token").toString(), QString("D"));   // počinje danas
        QVERIFY(days[0].toMap().value("today").toBool());
        QCOMPARE(days[3].toMap().value("token").toString(), QString("D"));
        QCOMPARE(days[2].toMap().value("name").toString(), QString("Day off"));
        QCOMPARE(be.teaPresets().size(), 2);                                  // loši unosi se preskaču
        QCOMPARE(be.teaPresets()[1].toMap().value("name").toString(), QString("Mate"));
        QCOMPARE(be.quoteTitle(), QString("Reč dana"));
        // fajl još ne postoji → ugrađeni; pa iz fajla
        QVERIFY(quotes::builtin().contains(be.quoteOfDay(0).value("text").toString() + " — " + be.quoteOfDay(0).value("author").toString()));
        put(dir.filePath("data/wavewm/quotes.txt"), "der Weg — put\n");
        QCOMPARE(be.quoteOfDay(0).value("text").toString(), QString("der Weg"));
        QCOMPARE(be.quoteOfDay(5).value("author").toString(), QString("put"));
        // bez ključa: podrazumevane vrste čaja; prazan niz: nijedna
        put(dir.filePath("app.toml"), "[widgets]\ntea = true\n");
        be.reload();
        QCOMPARE(be.teaPresets().size(), 4);
        QVERIFY(!be.shiftsSet());
        QCOMPARE(be.quoteTitle(), QString("Quote of the day"));
        put(dir.filePath("app.toml"), "[widgets]\ntea = true\ntea_presets = []\n");
        be.reload();
        QCOMPARE(be.teaPresets().size(), 0);
        QCOMPARE(DesktopBackend::parseTeaPresets({"a:1", "b:2", "c:3", "d:4", "e:5", "f:6", "g:7"}).size(), 6);
        qunsetenv("XDG_DATA_HOME");
    }
    void noteStoreSavesAndFollowsFile() {
        QTemporaryDir dir;
        const QString path = dir.filePath("share/wavewm/note.txt");
        {
            NoteStore n(nullptr, path);
            QCOMPARE(n.text(), QString());
            QSignalSpy spy(&n, &NoteStore::textChanged);
            n.setText("prvi red\ndrugi");
            QCOMPARE(spy.count(), 1);
            QVERIFY(!QFile::exists(path));                 // upis kasni (ne na svaki taster)
            QTRY_VERIFY_WITH_TIMEOUT(QFile::exists(path), 2000);
            QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
            QCOMPARE(QString::fromUtf8(f.readAll()), QString("prvi red\ndrugi"));
            n.setText("poslednje");                        // gašenje pre isteka odlaganja: ipak se upiše
        }
        {
            QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
            QCOMPARE(QString::fromUtf8(f.readAll()), QString("poslednje"));
        }
        NoteStore n(nullptr, path);
        QCOMPARE(n.text(), QString("poslednje"));
        // spoljna izmena (editor) stiže u widget
        { QSaveFile f(path); QVERIFY(f.open(QIODevice::WriteOnly)); f.write("iz editora"); QVERIFY(f.commit()); }
        QTRY_COMPARE_WITH_TIMEOUT(n.text(), QString("iz editora"), 3000);
        // dok ima neupisanih izmena, one imaju prednost
        n.setText("kucam");
        { QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly)); f.write("spolja"); }
        n.reloadFromDisk();
        QCOMPARE(n.text(), QString("kucam"));
        n.flush();
        QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
        QCOMPARE(QString::fromUtf8(f.readAll()), QString("kucam"));
    }
    void todoListOperations() {
        QTemporaryDir dir;
        const QString path = dir.filePath("todo.json");
        TodoList t(nullptr, path);
        QCOMPARE(t.items().size(), 0);
        QVERIFY(!t.add("   "));                               // prazno se ne dodaje
        QVERIFY(t.add("  Kupiti   hleb "));                   // razmaci se sređuju
        QVERIFY(t.add("Pozvati majstora"));
        QVERIFY(t.add("Poslati zip"));
        auto texts = [&] { QStringList out; for (const QVariant& v : t.items()) out << v.toMap().value("text").toString(); return out; };
        QCOMPARE(texts(), QStringList({"Kupiti hleb", "Pozvati majstora", "Poslati zip"}));
        // id = mesto u fajlu (ne u prikazu): uzima se iz items()
        auto idOf = [&](const QString& text) {
            for (const QVariant& v : t.items()) if (v.toMap().value("text").toString() == text) return v.toMap().value("id").toInt();
            return -1;
        };
        t.toggle(idOf("Kupiti hleb"));                          // završen ide ispod otvorenih
        QCOMPARE(texts(), QStringList({"Pozvati majstora", "Poslati zip", "Kupiti hleb"}));
        QCOMPARE(t.openCount(), 2);
        QCOMPARE(t.doneCount(), 1);
        QVERIFY(t.items().last().toMap().value("done").toBool());
        t.move(idOf("Poslati zip"), -1);                        // gore među otvorenima (završen se preskače)
        QCOMPARE(texts(), QStringList({"Poslati zip", "Pozvati majstora", "Kupiti hleb"}));
        t.move(idOf("Kupiti hleb"), -1);                        // završen se ne pomera
        QCOMPARE(texts(), QStringList({"Poslati zip", "Pozvati majstora", "Kupiti hleb"}));
        t.edit(idOf("Pozvati majstora"), "Pozvati majstora u 5");
        QCOMPARE(texts().at(1), QString("Pozvati majstora u 5"));
        t.edit(idOf("Poslati zip"), "  ");                      // prazno = ukloni
        QCOMPARE(texts(), QStringList({"Pozvati majstora u 5", "Kupiti hleb"}));
        t.toggle(99); t.remove(-1); t.edit(7, "x");             // loši id-evi: ništa
        // čuva se u fajlu i čita ponovo
        TodoList again(nullptr, path);
        QCOMPARE(again.items(), t.items());
        t.clearDone();
        QCOMPARE(texts(), QStringList({"Pozvati majstora u 5"}));
        QTRY_COMPARE_WITH_TIMEOUT(again.items().size(), 1, 3000);   // druga instanca prati fajl
        // pokvaren fajl: prazna lista, bez pada
        { QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly)); f.write("nije json"); }
        TodoList broken(nullptr, path);
        QCOMPARE(broken.items().size(), 0);
        QVERIFY(widgetDataPath("todo.json").endsWith("/wavewm/todo.json"));
    }
    void noteAndTodoConfig() {
        QTemporaryDir dir;
        put(dir.filePath("app.toml"), "[widgets]\nnote = true\nnote_color = \"Blue\"\ntodo = true\ntodo_show_done = false\n");
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        be.reload();
        QVERIFY(be.enabled() && be.noteWidget() && be.todoWidget() && !be.todoShowDone());
        QCOMPARE(be.noteColor(), QString("blue"));
        QVERIFY(be.noteObject() && be.todoObject());
        QCOMPARE(be.widgetOrder().mid(5, 2), QStringList({"note", "todo"}));
        put(dir.filePath("app.toml"), "[widgets]\nnote = true\nnote_color = \"ljubicasta\"\n");
        be.reload();
        QCOMPARE(be.noteColor(), QString("yellow"));
        QVERIFY(be.todoShowDone());
    }
    void freeWidgetLayoutPositions() {
        QTemporaryDir dir;
        put(dir.filePath("app.toml"), "[widgets]\nclock = true\nlayout = \"free\"\n");
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        be.reload();
        QCOMPARE(be.widgetLayout(), QString("free"));
        QVERIFY(be.widgetPositions().isEmpty());
        QSignalSpy spy(&be, &DesktopBackend::widgetPositionsChanged);
        be.setWidgetPosition("clock", 744, 248);
        be.setWidgetPosition("nepostoji", 1, 1);                  // nepoznat widget: ništa
        be.setWidgetPosition("todo", -20, 30);                     // ne ide van radne površine
        QCOMPARE(spy.count(), 2);
        QCOMPARE(be.widgetPositions().value("clock").toMap().value("x").toInt(), 744);
        QCOMPARE(be.widgetPositions().value("todo").toMap().value("x").toInt(), 0);
        QCOMPARE(be.widgetPositionsPath(), dir.filePath("widget-positions.json"));
        QVERIFY(QFile::exists(be.widgetPositionsPath()));
        // nova instanca (restart) čita položaje
        DesktopBackend again(dir.filePath("app.toml"), dir.filePath("pos2.json"));
        again.reload();
        QCOMPARE(again.widgetPositions(), be.widgetPositions());
        // „Poređaj ponovo“: fajl se briše
        be.resetWidgetPositions();
        QVERIFY(!QFile::exists(be.widgetPositionsPath()));
        QVERIFY(be.widgetPositions().isEmpty());
        put(dir.filePath("app.toml"), "[widgets]\nclock = true\nlayout = \"cik-cak\"\n");
        be.reload();
        QCOMPARE(be.widgetLayout(), QString("column"));
    }
    void widgetOrderFromConfig() {
        QTemporaryDir dir;
        // podrazumevano: sat, vrijeme, sistem, pomodoro, odbrojavanje
        put(dir.filePath("app.toml"), "[widgets]\nclock = true\n");
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        be.reload();
        QCOMPARE(be.widgetOrder(), QStringList({"clock", "weather", "system", "pomodoro", "countdown", "note", "todo", "world", "shifts", "tea", "quote"}));
        // svoj redosled; nepoznato i duplikati se izbacuju, nedostajući idu na kraj
        put(dir.filePath("app.toml"), "[widgets]\nclock = true\norder = [\"countdown\", \"Pomodoro\", \"nesto\", \"countdown\"]\n");
        QSignalSpy spy(&be, &DesktopBackend::configChanged);
        be.reload();
        QVERIFY(spy.count() >= 1);
        QCOMPARE(be.widgetOrder(), QStringList({"countdown", "pomodoro", "clock", "weather", "system", "note", "todo", "world", "shifts", "tea", "quote"}));
        QCOMPARE(widgetorder::normalize(QVariant()), widgetorder::all());
    }
    void weatherCacheIsReadAndWatched() {
        QTemporaryDir dir;
        put(dir.filePath("app.toml"), "[widgets]\nweather = true\n");
        const QByteArray json = R"({"city":"Novi Sad","lat":45.25,"lon":19.84,"units":"C","fetched":1000,"temp":7.4,"feels":4.2,
            "humidity":81,"wind":12,"code":3,"is_day":true,"description":"Oblačno","icon":"weather-overcast","symbol":"☁",
            "daily":[{"date":"2026-11-19","day":"Čet","code":3,"min":2,"max":9,"description":"Oblačno","icon":"weather-overcast","symbol":"☁"}]})";
        const QVariantMap w = DesktopBackend::parseWeather(json, 1600);
        QCOMPARE(w.value("city").toString(), QStringLiteral("Novi Sad"));
        QCOMPARE(w.value("age").toInt(), 600);
        QCOMPARE(w.value("daily").toList().size(), 1);
        QVERIFY(DesktopBackend::parseWeather("{}", 0).isEmpty());
        QVERIFY(DesktopBackend::parseWeather("nije json", 0).isEmpty());

        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        QSignalSpy spy(&be, &DesktopBackend::weatherChanged);
        be.setWeatherPath(dir.filePath("cache/weather.json"));
        QVERIFY(be.weather().isEmpty());
        // WM upisuje keš atomski (novi fajl + rename): widget ga vidi bez restarta
        put(dir.filePath("cache/weather.json.tmp"), json);
        QFile::rename(dir.filePath("cache/weather.json.tmp"), dir.filePath("cache/weather.json"));
        QTRY_COMPARE_WITH_TIMEOUT(be.weather().value("city").toString(), QStringLiteral("Novi Sad"), 3000);
        QVERIFY(spy.count() >= 1);
    }
    void reloadsWhenConfigFileIsReplaced() {
        QTemporaryDir dir;
        put(dir.filePath("app.toml"), "[desktop]\nicons = true\nsize = 48\n");
        DesktopBackend be(dir.filePath("app.toml"), dir.filePath("pos.json"));
        QCOMPARE(be.iconSize(), 48);
        QSignalSpy spy(&be, &DesktopBackend::configChanged);
        // zamjena fajla (kao što radi QSaveFile u postavkama)
        QFile::remove(dir.filePath("app.toml"));
        put(dir.filePath("app.toml"), "[desktop]\nicons = true\nsize = 96\n");
        QVERIFY(spy.wait(3000));
        QCOMPARE(be.iconSize(), 96);
        put(dir.filePath("app.toml"), "[desktop]\nicons = true\nsize = 40\n");   // i drugi put (nadzor se mora obnoviti)
        QTRY_COMPARE_WITH_TIMEOUT(be.iconSize(), 40, 3000);
    }
};

QTEST_MAIN(DesktopTest)
#include "test_desktop.moc"
