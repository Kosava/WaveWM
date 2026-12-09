#include <QDir>
#include <QtTest>

#include "../../common/shifts.h"
#include "backend.h"
#include "defaultapps.h"
#include "desktopentry.h"
#include "minitoml.h"
#include "shortcuts.h"
#include "wallpapers.h"

class BackendTest : public QObject {
    Q_OBJECT
private slots:
    void parsesTablesCommentsAndTypes() {
        const auto d = minitoml::parse(QStringLiteral(
            "# komentar\n[meta]\ndefault = \"dark\"\n[themes.a]\nbg = \"#1a1b26\"  # boja\ncorner_radius = 8\ndark_mode = false\n"));
        QCOMPARE(d["meta"]["default"].toString(), QStringLiteral("dark"));
        QCOMPARE(d["themes.a"]["bg"].toString(), QStringLiteral("#1a1b26"));   // # u navodnicima nije komentar
        QCOMPARE(d["themes.a"]["corner_radius"].toDouble(), 8.0);
        QCOMPARE(d["themes.a"]["dark_mode"].toBool(), false);
    }
    void quoteRoundTrip() {
        const QString s = QStringLiteral("a \"b\" \\ c");
        const auto d = minitoml::parse(QStringLiteral("k = ") + minitoml::quote(s));
        QCOMPARE(d[""]["k"].toString(), s);
    }
    void themesMergeAndOverride() {
        QTemporaryDir dir;
        QFile a(dir.filePath("a.toml")), b(dir.filePath("b.toml"));
        QVERIFY(a.open(QIODevice::WriteOnly));
        a.write("[meta]\ndefault=\"x\"\n[themes.x]\ndisplay_name=\"X\"\nbg=\"#000000\"\ntitlebar_top=\"#111111\"\ntitlebar_bottom=\"#222222\"\nbutton_style=\"icons\"\n[themes.y]\ndisplay_name=\"Y\"\nbg=\"#ffffff\"\n");
        a.close();
        QVERIFY(b.open(QIODevice::WriteOnly));
        b.write("[themes.y]\ndisplay_name=\"Y2\"\nbg=\"#eeeeee\"\n[themes.z]\ndisplay_name=\"Z\"\n");
        b.close();
        Backend be(dir.filePath("app.toml"), {a.fileName(), b.fileName()});
        QCOMPARE(be.themes().size(), 3);
        QCOMPARE(be.currentTheme(), QStringLiteral("x"));
        QCOMPARE(be.theme()["top"].toString(), QStringLiteral("#111111"));
        QCOMPARE(be.theme()["icons"].toBool(), true);
        QStringList names;
        for (const auto& t : be.themes()) names << t.toMap()["name"].toString();
        QVERIFY(names.contains("Y2") && !names.contains("Y"));
    }
    void saveAndReloadRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("sub/appearance.toml");
        {
            Backend be(path, {dir.filePath("nema.toml")});
            QVERIFY(!be.dirty());
            be.setCurrentTheme("dracula");
            be.setWallpaperPath("/home/a/moja \"slika\".jpg");
            be.setWallpaperMode("tile");
            be.setFontFamily("Inter");
            be.setFontSize(11.5);
            be.setMouseApply(true);
            be.setMouseSpeed(-0.35);
            be.setNaturalScroll(true);
            be.setTapToClick(false);
            be.setCursorTheme("Adwaita");
            be.setCursorSize(32);
            QVERIFY(be.dirty());
            QVERIFY(be.save());
            QVERIFY(!be.dirty());
        }
        Backend again(path, {dir.filePath("nema.toml")});
        QCOMPARE(again.currentTheme(), QStringLiteral("dracula"));
        QCOMPARE(again.wallpaperPath(), QStringLiteral("/home/a/moja \"slika\".jpg"));
        QCOMPARE(again.wallpaperMode(), QStringLiteral("tile"));
        QCOMPARE(again.fontFamily(), QStringLiteral("Inter"));
        QCOMPARE(again.fontSize(), 11.5);
        QVERIFY(again.mouseApply() && again.naturalScroll() && !again.tapToClick());
        QCOMPARE(again.mouseSpeed(), -0.35);
        QCOMPARE(again.cursorTheme(), QStringLiteral("Adwaita"));
        QCOMPARE(again.cursorSize(), 32);
    }
    void arraysParseAndRoundTrip() {
        const QStringList in = {QStringLiteral("nm-applet"), QStringLiteral("sh -c 'a, b]'"), QStringLiteral("x \"q\" y")};
        const auto d = minitoml::parse(QStringLiteral("[autostart]\napps = ") + minitoml::quoteList(in) + QStringLiteral(" # k\nnext = 1\n"));
        QCOMPARE(d["autostart"]["apps"].toStringList(), in);
        QCOMPARE(d["autostart"]["next"].toDouble(), 1.0);
        // višeredni niz kakav piše toml serijalizator u WM-u
        const auto m = minitoml::parse(QStringLiteral("[autostart]\napps = [\n    \"a\",\n    \"b c\",\n]\n[x]\nk = 2\n"));
        QCOMPARE(m["autostart"]["apps"].toStringList(), (QStringList{"a", "b c"}));
        QCOMPARE(m["x"]["k"].toDouble(), 2.0);
        QCOMPARE(minitoml::parse(QStringLiteral("a = []"))[""]["a"].toStringList(), QStringList());
    }
    void unknownSectionsAndQtSyncSurviveSave() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("theme = \"nord\"\n[toolkit]\nqt_sync = false\n\n# moj komentar\n[buducnost]\nkljuc = 1 # x\n\n[[plugini]]\nime = \"a\"\n[mouse]\napply = true\n");
        }
        {
            Backend be(path, {});
            be.setShotDelay(2);
            QVERIFY(be.save());
        }
        QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
        const QString out = QString::fromUtf8(f.readAll());
        QVERIFY(out.contains(QStringLiteral("qt_sync = false")));
        QVERIFY(out.contains(QStringLiteral("[buducnost]\nkljuc = 1 # x")));
        QVERIFY(out.contains(QStringLiteral("[[plugini]]\nime = \"a\"")));
        QCOMPARE(out.count(QStringLiteral("[mouse]")), 1);          // poznati odeljak se ne duplira
        QVERIFY(!out.contains(QStringLiteral("# moj komentar\n[buducnost]\n[buducnost]")));
        Backend again(path, {});                                       // i dalje se čita kao prije
        QCOMPARE(again.shotDelay(), 2);
        QVERIFY(again.toToml().contains(QStringLiteral("[buducnost]")));
    }

    void switcherOptionsRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("[windows]\ntitlebar_height = 30\nswitcher_previews = false\nswitcher_group_apps = true\n");
        }
        Backend be(path, {});
        QVERIFY(!be.switcherPreviews());
        QVERIFY(be.switcherGroupApps());
        QVERIFY(!be.switcherAllWorkspaces());
        QVERIFY(be.animations());                         // podrazumijevano uključeno
        be.setSwitcherAllWorkspaces(true);
        be.setAnimations(false);
        QVERIFY(be.save());
        Backend again(path, {});
        QVERIFY(again.switcherAllWorkspaces());
        QVERIFY(!again.animations());
        QVERIFY(!again.switcherPreviews());
        QCOMPARE(again.titlebarHeight(), 30);
    }

    void screenshotSettingsRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("[screenshot]\ndir = \"/tmp/s\"\ndelay = 5\ncopy = true\nnotify = false\nfps = 100\n");
        }
        Backend be(path, {});
        QCOMPARE(be.shotDir(), QStringLiteral("/tmp/s"));
        QCOMPARE(be.shotDelay(), 5);
        QVERIFY(be.shotCopy());
        QVERIFY(!be.shotNotify());
        QCOMPARE(be.shotFps(), 60);                       // ograničeno
        be.setShotDelay(999); QCOMPARE(be.shotDelay(), 60);
        be.setShotFps(15); be.setShotNotify(true);
        QVERIFY(be.save());
        Backend again(path, {});
        QCOMPARE(again.shotFps(), 15);
        QVERIFY(again.shotNotify());
        QCOMPARE(again.shotDir(), QStringLiteral("/tmp/s"));
    }

    void notificationSettingsRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            Backend fresh(path, {});
            QVERIFY(fresh.notifyEnabled());
            QCOMPARE(fresh.notifyPosition(), QStringLiteral("bottom-right"));
            QCOMPARE(fresh.notifyTimeout(), 6);
            QCOMPARE(fresh.notifyMax(), 5);
            QVERIFY(!fresh.notifyDnd());
        }
        {
            QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("[notifications]\nenabled = false\nposition = \"bottom_left\"\ntimeout = 500\nmax_visible = 0\ndnd = true\n");
        }
        Backend be(path, {});
        QVERIFY(!be.notifyEnabled());
        QCOMPARE(be.notifyPosition(), QStringLiteral("bottom-left"));
        QCOMPARE(be.notifyTimeout(), 120);                 // ograničeno
        QCOMPARE(be.notifyMax(), 1);
        QVERIFY(be.notifyDnd());
        be.setNotifyPosition("negdje");                     // nepoznato se ignoriše
        QCOMPARE(be.notifyPosition(), QStringLiteral("bottom-left"));
        be.setNotifyPosition("top-left");
        be.setNotifyEnabled(true);
        be.setNotifyTimeout(0);
        QVERIFY(be.save());
        Backend again(path, {});
        QCOMPARE(again.notifyPosition(), QStringLiteral("top-left"));
        QVERIFY(again.notifyEnabled());
        QCOMPARE(again.notifyTimeout(), 0);
        QVERIFY(again.notifyDnd());
        QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
        QCOMPARE(QString::fromUtf8(f.readAll()).count("[notifications]"), 1);   // nije udvostručeno
    }

    void applyKeepsCommentsAndUnknownKeys() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        const QByteArray original =
            "# moj appearance.toml — ručne napomene\n"
            "theme = \"nord\"   # tamna tema\n"
            "\n"
            "[windows]\n"
            "# visina naslova u pikselima\n"
            "titlebar_height = 30\n"
            "border_width = 2      # tanak rub\n"
            "buduca_opcija = 7     # ključ koji postavke ne znaju\n"
            "\n"
            "[autostart]\n"
            "# programi pri prijavi\n"
            "apps = [\n"
            "    \"nm-applet\",   # mreža\n"
            "    \"wavepanel-qt\",\n"
            "]\n"
            "\n"
            "[[rules]]\n"
            "class = \"Gimp\"\n"
            "workspace = 2\n"
            "\n"
            "[shortcuts]\n"
            "\"super+b\" = \"exec:firefox\"  # browser\n"
            "\"super+x\" = \"exec:xterm\"\n"
            "\n"
            "[moje]\n"
            "# strani odeljak\n"
            "x = 1\n";
        { QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly)); f.write(original); }
        Backend be(path, {});
        QCOMPARE(be.titlebarHeight(), 30);
        QCOMPARE(be.autostartApps(), QStringList({"nm-applet", "wavepanel-qt"}));   // komentar u nizu ne smeta
        be.setTitlebarHeight(34);                                 // promijenjena vrijednost
        be.removeShortcut(QStringLiteral("super+x"));             // obrisana prečica
        QVERIFY(be.save());
        QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
        const QString text = QString::fromUtf8(f.readAll());
        QVERIFY2(text.startsWith("# moj appearance.toml — ručne napomene\ntheme = \"nord\"   # tamna tema\n"), qPrintable(text));
        QVERIFY(text.contains("# visina naslova u pikselima\ntitlebar_height = 34\n"));
        QVERIFY(text.contains("border_width = 2      # tanak rub\n"));     // nepromijenjeno: doslovno
        QVERIFY(text.contains("buduca_opcija = 7     # ključ koji postavke ne znaju\n"));
        QVERIFY(text.contains("osd = true\n"));                              // novi ključ u [windows]
        QVERIFY(text.indexOf("osd = true") < text.indexOf("[autostart]"));
        QVERIFY(text.contains("# programi pri prijavi\napps = [\n    \"nm-applet\",   # mreža\n"));  // višeredni niz netaknut
        QCOMPARE(text.count("[[rules]]"), 1);
        QVERIFY(text.contains("class = \"Gimp\""));
        QVERIFY(text.contains("\"super+b\" = \"exec:firefox\"  # browser\n"));
        QVERIFY2(!text.contains("super+x"), qPrintable(text));
        QVERIFY(text.contains("[moje]\n# strani odeljak\nx = 1\n"));
        QCOMPARE(text.count("[windows]"), 1);
        QCOMPARE(text.count("[moje]"), 1);
        QVERIFY(text.contains("[notifications]"));                           // novi odeljak dodat
        // drugo snimanje bez izmjena ne mijenja ništa
        QVERIFY(be.save());
        QFile g(path); QVERIFY(g.open(QIODevice::ReadOnly));
        QCOMPARE(QString::fromUtf8(g.readAll()), text);
        Backend again(path, {});
        QCOMPARE(again.titlebarHeight(), 34);
    }

    void defaultAppCandidatesAndTypes() {
        DesktopEntry vlc; vlc.id = "vlc.desktop";
        vlc.mimeTypes = {"audio/mpeg", "audio/x-ape", "video/mp4", "application/ogg"};
        DesktopEntry ff; ff.id = "firefox.desktop"; ff.mimeTypes = {"text/html", "x-scheme-handler/https"};
        DesktopEntry kitty; kitty.id = "kitty.desktop"; kitty.categories = {"System", "TerminalEmulator"};
        const QList<DesktopEntry> all{vlc, ff, kitty};
        auto ids = [](const QList<DesktopEntry>& l) { QStringList o; for (const auto& e : l) o << e.id; return o; };
        QCOMPARE(ids(defaultapps::candidates(*defaultapps::find("audio"), all)), QStringList{"vlc.desktop"});
        QCOMPARE(ids(defaultapps::candidates(*defaultapps::find("browser"), all)), QStringList{"firefox.desktop"});
        QCOMPARE(ids(defaultapps::candidates(*defaultapps::find("terminal"), all)), QStringList{"kitty.desktop"});
        QVERIFY(defaultapps::candidates(*defaultapps::find("torrent"), all).isEmpty());
        // audio: glavni tip, poznati koje program prijavi i ostali njegovi audio tipovi — video ne
        const QStringList a = defaultapps::typesToSet(*defaultapps::find("audio"), vlc);
        QVERIFY(a.contains("audio/mpeg") && a.contains("audio/x-ape"));
        QVERIFY(!a.contains("video/mp4") && !a.contains("audio/flac"));
        // pretraživač: sve vrste linkova, i one koje program ne navodi
        const QStringList b = defaultapps::typesToSet(*defaultapps::find("browser"), ff);
        QVERIFY(b.contains("x-scheme-handler/http") && b.contains("application/xhtml+xml"));
    }

    void mimeappsMergeKeepsEverythingElse() {
        const QString original =
            "# moje napomene\n"
            "[Added Associations]\n"
            "x-scheme-handler/https=brave.desktop;\n"
            "\n"
            "[Default Applications]\n"
            "x-scheme-handler/https=firefox.desktop;\n"
            "image/png=gwenview.desktop;\n"
            "\n"
            "[Removed Associations]\n"
            "text/plain=vim.desktop;\n";
        const QString out = defaultapps::mergeMimeapps(original, {{"x-scheme-handler/https", "chromium.desktop"},
                                                                   {"x-scheme-handler/magnet", "qbittorrent.desktop"}});
        QVERIFY2(out.startsWith("# moje napomene\n[Added Associations]\n"), qPrintable(out));
        QVERIFY(out.contains("[Default Applications]\nx-scheme-handler/https=chromium.desktop;\nimage/png=gwenview.desktop;\n"
                             "x-scheme-handler/magnet=qbittorrent.desktop;\n\n[Removed Associations]"));
        QVERIFY(out.contains("x-scheme-handler/https=chromium.desktop;brave.desktop;\n"));    // Added: novi na vrhu
        QVERIFY(out.contains("[Removed Associations]\ntext/plain=vim.desktop;\n"));
        QCOMPARE(defaultapps::defaultsIn(out, "x-scheme-handler/https"), QStringList{"chromium.desktop"});
        // prazan fajl: oba odeljka nastaju
        const QString fresh = defaultapps::mergeMimeapps(QString(), {{"inode/directory", "thunar.desktop"}});
        QVERIFY(fresh.contains("[Default Applications]\ninode/directory=thunar.desktop;\n"));
        QVERIFY(fresh.contains("[Added Associations]\ninode/directory=thunar.desktop;\n"));
        // xdg-terminals.list
        QCOMPARE(defaultapps::withTerminal("foot.desktop\n# komentar\n+kitty.desktop\n", "kitty.desktop"),
                 QString("kitty.desktop\nfoot.desktop\n# komentar\n"));
        QCOMPARE(defaultapps::firstTerminal("# x\n-xterm.desktop\n+foot.desktop\n"), QString("foot.desktop"));
    }

    void defaultAppsPageWritesStandardFiles() {
        QTemporaryDir dir;
        const QByteArray oldCfg = qgetenv("XDG_CONFIG_HOME"), oldData = qgetenv("XDG_DATA_HOME"), oldDirs = qgetenv("XDG_DATA_DIRS"),
                         oldCfgDirs = qgetenv("XDG_CONFIG_DIRS");
        qputenv("XDG_CONFIG_HOME", dir.filePath("cfg").toUtf8());
        qputenv("XDG_DATA_HOME", dir.filePath("data").toUtf8());
        qputenv("XDG_DATA_DIRS", dir.filePath("nema").toUtf8());
        qputenv("XDG_CONFIG_DIRS", dir.filePath("nema").toUtf8());
        QDir().mkpath(dir.filePath("data/applications"));
        QDir().mkpath(dir.filePath("cfg"));
        auto app = [&](const char* id, const char* body) {
            QFile f(dir.filePath(QStringLiteral("data/applications/") + id)); QVERIFY(f.open(QIODevice::WriteOnly));
            f.write(QByteArray("[Desktop Entry]\nType=Application\n") + body);
        };
        app("firefox.desktop", "Name=Firefox\nExec=firefox %u\nMimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;\n");
        app("chromium.desktop", "Name=Chromium\nExec=chromium %U\nMimeType=text/html;x-scheme-handler/https;\n");
        app("vlc.desktop", "Name=VLC\nExec=vlc %U\nMimeType=audio/mpeg;audio/flac;video/mp4;\n");
        app("kitty.desktop", "Name=kitty\nExec=kitty\nCategories=System;TerminalEmulator;\n");
        { QFile f(dir.filePath("cfg/mimeapps.list")); QVERIFY(f.open(QIODevice::WriteOnly));
          f.write("# ručno\n[Default Applications]\nx-scheme-handler/https=firefox.desktop;\nvideo/mp4=nema.desktop;\n"); }

        {
            Backend be(dir.filePath("app.toml"), {});
            auto row = [&](const QString& key) {
                for (const QVariant& v : be.defaultApps()) if (v.toMap()["key"] == key) return v.toMap();
                return QVariantMap();
            };
            QCOMPARE(row("browser")["current"].toString(), QString("firefox.desktop"));
            QCOMPARE(row("browser")["candidates"].toList().size(), 2);
            QCOMPARE(row("video")["current"].toString(), QString());          // nema.desktop nije instaliran
            QCOMPARE(row("terminal")["candidates"].toList().size(), 1);
            QVERIFY(!be.dirty());
            be.setDefaultApp("browser", "chromium.desktop");
            be.setDefaultApp("audio", "vlc.desktop");
            be.setDefaultApp("terminal", "kitty.desktop");
            QVERIFY(be.dirty());
            QVERIFY(be.save());
        }
        QFile m(dir.filePath("cfg/mimeapps.list")); QVERIFY(m.open(QIODevice::ReadOnly));
        const QString text = QString::fromUtf8(m.readAll());
        QVERIFY2(text.startsWith("# ručno\n[Default Applications]\nx-scheme-handler/https=chromium.desktop;\n"), qPrintable(text));
        QVERIFY(text.contains("video/mp4=nema.desktop;"));                    // nepromenjena vrsta se ne dira
        QVERIFY(text.contains("audio/mpeg=vlc.desktop;") && text.contains("audio/flac=vlc.desktop;"));
        QVERIFY(text.contains("x-scheme-handler/http=chromium.desktop;"));
        QFile t(dir.filePath("cfg/xdg-terminals.list")); QVERIFY(t.open(QIODevice::ReadOnly));
        QCOMPARE(QString::fromUtf8(t.readAll()), QString("kitty.desktop\n"));
        QFile a(dir.filePath("app.toml")); QVERIFY(a.open(QIODevice::ReadOnly));
        QVERIFY(QString::fromUtf8(a.readAll()).contains("[apps]\nterminal = \"kitty.desktop\""));
        {
            Backend again(dir.filePath("app.toml"), {});
            for (const QVariant& v : again.defaultApps()) {
                const QVariantMap r = v.toMap();
                if (r["key"] == "browser") QCOMPARE(r["current"].toString(), QString("chromium.desktop"));
                if (r["key"] == "audio") QCOMPARE(r["current"].toString(), QString("vlc.desktop"));
                if (r["key"] == "terminal") QCOMPARE(r["current"].toString(), QString("kitty.desktop"));
            }
        }
        auto restore = [](const char* k, const QByteArray& v) { if (v.isEmpty()) qunsetenv(k); else qputenv(k, v); };
        restore("XDG_CONFIG_HOME", oldCfg); restore("XDG_DATA_HOME", oldData);
        restore("XDG_DATA_DIRS", oldDirs); restore("XDG_CONFIG_DIRS", oldCfgDirs);
    }

    void osdSettingRoundTrip() {
        QTemporaryDir dir;
        Backend be(dir.filePath("app.toml"), {});
        QVERIFY(be.osd());
        QVERIFY(be.focusStealing());
        be.setOsd(false);
        be.setFocusStealing(false);
        QVERIFY(be.argbFrames());
        be.setArgbFrames(false);
        QVERIFY(be.polkitAgent());
        be.setPolkitAgent(false);
        QVERIFY(be.save());
        Backend again(dir.filePath("app.toml"), {});
        QVERIFY(!again.osd());
        QVERIFY(!again.focusStealing());
        QVERIFY(!again.argbFrames());
        QVERIFY(!again.polkitAgent());
    }

    void weatherAndWidgetsRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("[weather]\nsource = \"own\"\ncity = \"Novi Sad\"\nlatitude = 45.25\nlongitude = 19.84\nunits = \"F\"\nrunner = false\n"
                    "[widgets]\nclock = true\nweather = true\nposition = \"bottom_left\"\n");
        }
        Backend be(path, {});
        QCOMPARE(be.weatherSource(), QStringLiteral("own"));
        QCOMPARE(be.weatherCity(), QStringLiteral("Novi Sad"));
        QCOMPARE(be.weatherUnits(), QStringLiteral("f"));
        QVERIFY(!be.weatherRunner());
        QVERIFY(be.widgetClock() && be.widgetWeather());
        QCOMPARE(be.widgetPosition(), QStringLiteral("bottom-left"));
        QVERIFY(be.save());
        {
            QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
            const QString text = QString::fromUtf8(f.readAll());
            QVERIFY(text.contains("latitude = 45.25\n"));          // ručne koordinate ostaju (doslovno) dok je grad isti
            QCOMPARE(text.count("[weather]"), 1);
            QCOMPARE(text.count("[widgets]"), 1);
        }
        be.setWeatherCity("Belgrade");                              // novi grad: koordinate se brišu
        be.setWeatherSource("bilo šta");                           // nepoznato se ignoriše
        be.setWidgetPosition("sredina");
        QVERIFY(be.save());
        Backend again(path, {});
        QCOMPARE(again.weatherCity(), QStringLiteral("Belgrade"));
        QCOMPARE(again.weatherSource(), QStringLiteral("own"));
        QCOMPARE(again.widgetPosition(), QStringLiteral("bottom-left"));
        QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
        QVERIFY(!QString::fromUtf8(f.readAll()).contains("latitude"));
        Backend fresh(dir.filePath("nema.toml"), {});
        QCOMPARE(fresh.weatherSource(), QStringLiteral("wavepanel"));
        QVERIFY(fresh.weatherRunner() && !fresh.widgetClock() && !fresh.widgetWeather());
    }

    void menuEditInPlaceAndStyles() {
        QTemporaryDir dir;
        Backend be(dir.filePath("app.toml"), {});
        QCOMPARE(be.menuStyle(), 0);
        QVERIFY(!be.menuCustom());
        // izmjena prve stavke (Terminal) bez brisanja: meni postaje prilagođen
        QVERIFY(be.updateMenuItem(0, "Terminal", "kitty"));
        QVERIFY(be.menuCustom());
        QCOMPARE(be.menuItems()[0].toMap()["command"].toString(), QStringLiteral("kitty"));
        QVERIFY(!be.updateMenuItem(2, "x", "y"));            // separator se ne uređuje
        QVERIFY(!be.updateMenuItem(0, "", "y"));
        QVERIFY(!be.updateMenuItem(99, "x", "y"));
        // Openbox stil: kategorije na vrhu, pa moje stavke
        be.setMenuStyle(1);
        QCOMPARE(be.menuStyle(), 1);
        QCOMPARE(be.menuEntries().first(), QStringLiteral("@kategorije"));
        QCOMPARE(be.menuEntries().at(1), QStringLiteral("-"));
        QCOMPARE(be.menuItems()[0].toMap()["special"].toString(), QStringLiteral("kategorije"));
        QVERIFY(!be.updateMenuItem(0, "x", "y"));            // automatska stavka se ne uređuje
        be.setMenuStyle(2);
        QCOMPARE(be.menuEntries().first(), QStringLiteral("@programi"));
        QCOMPARE(be.menuEntries().count(QStringLiteral("@kategorije")), 0);
        be.setMenuStyle(0);
        QCOMPARE(be.menuEntries().first(), QStringLiteral("Terminal|kitty"));
        QVERIFY(be.save());
        Backend again(dir.filePath("app.toml"), {});
        QCOMPARE(again.menuItems()[0].toMap()["command"].toString(), QStringLiteral("kitty"));
        // podrazumijevani + stil pa nazad = opet podrazumijevani (nije „prilagođen“)
        Backend fresh(dir.filePath("nema.toml"), {});
        fresh.setMenuStyle(1);
        fresh.setMenuStyle(0);
        QVERIFY(!fresh.menuCustom());
    }

    void menuCustomizeEditAndRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            Backend be(path, {});
            QVERIFY(!be.menuCustom());
            QCOMPARE(be.menuItems().size(), 7);                          // podrazumijevane stavke se vide
            QVERIFY(!be.toToml().contains(QStringLiteral("[menu]")));    // ali se ne upisuju
            QVERIFY(!be.addMenuItem(QStringLiteral("a|b"), QStringLiteral("x")));   // '|' u nazivu nije dozvoljen
            QVERIFY(!be.addMenuItem(QStringLiteral(" "), QStringLiteral("x")));
            QVERIFY(be.addMenuItem(QStringLiteral(" Firefox "), QStringLiteral(" firefox --new-window ")));
            QVERIFY(be.menuCustom());
            QCOMPARE(be.menuItems().size(), 8);                          // prvo se kopiraju podrazumijevane
            be.addMenuSeparator();
            be.addMenuSeparator();                                       // dva separatora zaredom se ne dodaju
            QCOMPARE(be.menuItems().size(), 9);
            be.moveMenuItem(7, -7);                                      // Firefox na vrh
            QCOMPARE(be.menuItems().first().toMap().value("label").toString(), QStringLiteral("Firefox"));
            be.removeMenuItem(1);                                        // ukloni „Terminal“
            QVERIFY(be.save());
        }
        Backend be2(path, {});
        QVERIFY(be2.menuCustom());
        const QVariantList items = be2.menuItems();
        QCOMPARE(items.size(), 8);
        QCOMPARE(items[0].toMap().value("command").toString(), QStringLiteral("firefox --new-window"));
        QVERIFY(items[2].toMap().value("separator").toBool());
        be2.resetMenu();
        QVERIFY(!be2.menuCustom());
        QVERIFY(!be2.toToml().contains(QStringLiteral("[menu]")));
        // brisanje svega ne smije ostaviti prazan meni (bio bi podrazumijevani bez znanja korisnika)
        be2.customizeMenu();
        for (int i = 0; i < 20; ++i) be2.removeMenuItem(0);
        QCOMPARE(be2.menuItems().size(), 1);
    }

    void autostartAddRemoveAndRoundTrip() {
        QTemporaryDir dir;
        QFile cfg(dir.filePath("config.toml"));
        QVERIFY(cfg.open(QIODevice::WriteOnly));
        cfg.write("[autostart]\napps = [\"picom\", \"dunst\"]\n");
        cfg.close();
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(cfg.fileName(), dir.filePath("nema.lst"));
        QCOMPARE(be.configAutostart(), (QStringList{"picom", "dunst"}));
        QVERIFY(be.addAutostart(QStringLiteral("  nm-applet  ")));
        QVERIFY(!be.addAutostart(QStringLiteral("nm-applet")));     // duplikat
        QVERIFY(!be.addAutostart(QStringLiteral("picom")));         // već u config.toml
        QVERIFY(!be.addAutostart(QStringLiteral("   ")));
        QVERIFY(be.addAutostart(QStringLiteral("sh -c 'a, b'")));
        QVERIFY(be.dirty());
        QVERIFY(be.save());
        Backend again(dir.filePath("app.toml"), {});
        QCOMPARE(again.autostartApps(), (QStringList{"nm-applet", "sh -c 'a, b'"}));
        again.removeAutostart(0);
        again.removeAutostart(7);   // izvan opsega: ništa
        QCOMPARE(again.autostartApps(), (QStringList{"sh -c 'a, b'"}));
    }
    void arrayTablesParse() {
        const auto d = minitoml::parse(QStringLiteral(
            "[a]\nk = 1\n\n[[rules]]\nclass = \"x\"\nabove = true\n\n[b]\nz = 2\n\n[[rules]]\ntitle = \"t\"\nworkspace = 3\n"));
        const auto rs = minitoml::arrayTables(d, QStringLiteral("rules"));
        QCOMPARE(rs.size(), 2);
        QCOMPARE(rs[0]["class"].toString(), QStringLiteral("x"));
        QVERIFY(rs[0]["above"].toBool());
        QCOMPARE(rs[1]["workspace"].toInt(), 3);
        QCOMPARE(d["b"]["z"].toInt(), 2);                    // obična tabela između nizova ostaje
        QVERIFY(minitoml::arrayTables(d, QStringLiteral("nema")).isEmpty());
    }
    void rulesAddEditMoveRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {   // ručno napisana pravila (i ključ koji ne poznajemo) se učitaju, a ne izgube pri spremanju
            QFile f(path);
            QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("[[rules]]\nclass = \"Steam\"\nworkspace = 2\nwidth = 800\nheight = 600\ntitlebar = false\n\n"
                    "[[rules]]\ntitle = \"Plutaj\\\"i\"\nsticky = true\nabove = false\n\n[[rules]]\nabove = true\n");
        }
        Backend be(path, {});
        QCOMPARE(be.rules().size(), 2);                     // treće pravilo nema uslov: odbačeno
        QVariantMap r0 = be.rules()[0].toMap();
        QCOMPARE(r0["cls"].toString(), QStringLiteral("Steam"));
        QCOMPARE(r0["workspace"].toInt(), 2);
        QCOMPARE(r0["titlebar"].toInt(), 2);                // false = „ne“
        QCOMPARE(r0["above"].toInt(), 0);                   // nije navedeno = ne diraj
        QVariantMap r1 = be.rules()[1].toMap();
        QCOMPARE(r1["title"].toString(), QStringLiteral("Plutaj\"i"));
        QCOMPARE(r1["sticky"].toInt(), 1);
        QCOMPARE(r1["above"].toInt(), 2);

        QVERIFY(!be.addRule({}));                           // bez klase i naslova
        QVERIFY(be.addRule({{"cls", " mpv "}, {"workspace", 99}, {"width", 640}, {"height", 0}, {"above", 1}}));
        QCOMPARE(be.rules()[2].toMap()["cls"].toString(), QStringLiteral("mpv"));
        QCOMPARE(be.rules()[2].toMap()["workspace"].toInt(), 10);   // vezano na najveći broj prostora
        QVERIFY(be.updateRule(2, {{"cls", "mpv"}, {"skipTaskbar", 1}}));
        QVERIFY(!be.updateRule(9, {{"cls", "x"}}));
        be.moveRule(2, -2);
        QCOMPARE(be.rules()[0].toMap()["cls"].toString(), QStringLiteral("mpv"));
        be.moveRule(0, -1);                                 // preko ruba: ništa
        be.removeRule(1);
        QVERIFY(be.save());

        Backend again(path, {});
        QCOMPARE(again.rules().size(), 2);
        QCOMPARE(again.rules()[0].toMap()["cls"].toString(), QStringLiteral("mpv"));
        QCOMPARE(again.rules()[0].toMap()["skipTaskbar"].toInt(), 1);
        QCOMPARE(again.rules()[1].toMap()["title"].toString(), QStringLiteral("Plutaj\"i"));
        QCOMPARE(again.rules()[1].toMap()["above"].toInt(), 2);
        QFile f(path);
        QVERIFY(f.open(QIODevice::ReadOnly));
        const QString text = QString::fromUtf8(f.readAll());
        QVERIFY(text.contains(QStringLiteral("[[rules]]\nclass = \"mpv\"\nskip_taskbar = true\n")));
        QVERIFY(!text.contains(QStringLiteral("width")));  // veličina bez visine se ne piše
    }
    void keyboardLayoutsOptionsAndRoundTrip() {
        QTemporaryDir dir;
        QFile lst(dir.filePath("base.lst"));
        QVERIFY(lst.open(QIODevice::WriteOnly));
        lst.write("! model\n  pc105  Generic\n\n! layout\n  us    English (US)\n  rs    Serbian\n  de    German\n\n"
                  "! variant\n  latin    rs: Serbian (Latin)\n  yz       rs: Serbian (Latin, with Unicode)\n  nodeadkeys  de: German (no dead keys)\n"
                  "\n! option\n  grp   Switching to another layout\n");
        lst.close();
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(dir.filePath("nema.toml"), lst.fileName());
        QCOMPARE(be.layoutChoices().size(), 3);
        QCOMPARE(be.layoutChoices()[1].toMap()["code"].toString(), QStringLiteral("rs"));
        QCOMPARE(be.layoutChoices()[1].toMap()["name"].toString(), QStringLiteral("Serbian"));
        const auto rsv = be.variantChoices("rs");
        QCOMPARE(rsv.size(), 3);                                   // osnovna + latin + yz
        QCOMPARE(rsv[1].toMap()["code"].toString(), QStringLiteral("latin"));
        QCOMPARE(be.variantChoices("us").size(), 1);

        QVERIFY(!be.addKeyboardLayout("us"));                       // već postoji
        QVERIFY(be.addKeyboardLayout("rs"));
        be.setKeyboardVariant(1, "latin");
        be.setKeyboardToggle("grp:alt_shift_toggle");
        be.setKeyboardCapsEscape(true);
        be.setKeyboardApply(true);
        QCOMPARE(be.xkbLayouts(), QStringLiteral("us,rs"));
        QCOMPARE(be.xkbVariants(), QStringLiteral(",latin"));
        QCOMPARE(be.xkbOptions(), QStringLiteral("grp:alt_shift_toggle,caps:escape"));
        QVERIFY(be.save());

        Backend again(dir.filePath("app.toml"), {});
        QCOMPARE(again.keyboardLayouts(), (QStringList{"us", "rs"}));
        QCOMPARE(again.keyboardVariants(), (QStringList{"", "latin"}));
        QCOMPARE(again.keyboardToggle(), QStringLiteral("grp:alt_shift_toggle"));
        QVERIFY(again.keyboardCapsEscape() && again.keyboardApply());
        again.moveKeyboardLayout(1, -1);                            // rs ide na prvo mjesto, varijanta ide s njim
        QCOMPARE(again.xkbLayouts(), QStringLiteral("rs,us"));
        QCOMPARE(again.xkbVariants(), QStringLiteral("latin,"));
        again.moveKeyboardLayout(0, -1);                            // izvan opsega
        QCOMPARE(again.xkbLayouts(), QStringLiteral("rs,us"));
        again.removeKeyboardLayout(0);
        again.removeKeyboardLayout(0);                              // posljednji se ne briše
        QCOMPARE(again.keyboardLayouts(), (QStringList{"us"}));
        QCOMPARE(again.xkbVariants(), QString());                   // bez varijanti: prazno, ne ","
    }
    void keyboardKeepsUnknownOptions() {
        QTemporaryDir dir;
        QFile f(dir.filePath("app.toml"));
        QVERIFY(f.open(QIODevice::WriteOnly));
        f.write("[keyboard]\napply = true\nlayouts = \"us\"\noptions = \"compose:ralt,grp:win_space_toggle\"\n");
        f.close();
        Backend be(f.fileName(), {});
        QCOMPARE(be.keyboardToggle(), QStringLiteral("grp:win_space_toggle"));
        QCOMPARE(be.xkbOptions(), QStringLiteral("grp:win_space_toggle,compose:ralt"));   // nepoznata opcija preživi
    }
    void keyboardFallbackListWhenNoXkbFile() {
        QTemporaryDir dir;
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(dir.filePath("a"), dir.filePath("b.lst"));
        QVERIFY(be.layoutChoices().size() >= 5);
    }
    void desktopSettingsRoundTripAndClamp() {
        QTemporaryDir dir;
        Backend be(dir.filePath("app.toml"), {});
        QCOMPARE(be.desktopIcons(), false);
        QCOMPARE(be.desktopMode(), QStringLiteral("grid"));
        QCOMPARE(be.desktopSize(), 64);
        be.setDesktopIcons(true);
        be.setDesktopMode("free");
        be.setDesktopSize(999);
        be.setDesktopFolder("/tmp/x");
        QCOMPARE(be.desktopSize(), 128);
        be.setDesktopSize(1);
        QCOMPARE(be.desktopSize(), 32);
        be.setDesktopSize(80);
        QVERIFY(be.save());
        Backend again(dir.filePath("app.toml"), {});
        QVERIFY(again.desktopIcons());
        QCOMPARE(again.desktopMode(), QStringLiteral("free"));
        QCOMPARE(again.desktopSize(), 80);
        QCOMPARE(again.desktopFolder(), QStringLiteral("/tmp/x"));
    }
    void revertAlsoRestoresNewSections() {
        QTemporaryDir dir;
        Backend be(dir.filePath("app.toml"), {});
        QVERIFY(be.save());
        be.addAutostart("foo");
        be.setDesktopIcons(true);
        be.setKeyboardApply(true);
        be.addKeyboardLayout("de");
        be.revert();
        QVERIFY(be.autostartApps().isEmpty() && !be.desktopIcons() && !be.keyboardApply());
        QCOMPARE(be.keyboardLayouts(), (QStringList{"us"}));
    }
    void desktopEntryParsing() {
        const QString t = QStringLiteral(
            "[Desktop Entry]\nType=Application\nName=Firefox\nName[sr]=Фајерфокс\nExec=firefox %u --new-window %%x\n"
            "Icon=firefox\nTerminal=false\n[Desktop Action new]\nName=Nope\nExec=bad\n");
        const auto e = desktopentry::parse(t, "sr");
        QVERIFY(e.valid && !e.hidden && !e.terminal);
        QCOMPARE(e.name, QStringLiteral("Фајерфокс"));
        QCOMPARE(e.exec, QStringLiteral("firefox --new-window %x"));
        QCOMPARE(e.icon, QStringLiteral("firefox"));
        QCOMPARE(desktopentry::parse(t).name, QStringLiteral("Firefox"));
        const auto h = desktopentry::parse("[Desktop Entry]\nType=Application\nName=H\nExec=h\nNoDisplay=true\n");
        QVERIFY(h.valid && h.hidden);
        QVERIFY(!desktopentry::parse("[Desktop Entry]\nType=Link\nName=L\nURL=x\n").valid);
        const auto term = desktopentry::parse("[Desktop Entry]\nType=Application\nName=T\nExec=htop\nTerminal=true\n");
        QVERIFY(term.terminal && desktopentry::launchCommand(term).contains("-e sh -c 'htop'"));
        QCOMPARE(desktopentry::launchCommand(e), e.exec);
    }
    void installedAppsDedupAndSort() {
        QTemporaryDir a, b;
        auto put = [](const QString& path, const char* body) {
            QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly)); f.write(body);
        };
        put(a.filePath("z.desktop"), "[Desktop Entry]\nType=Application\nName=Zeta\nExec=z\n");
        put(a.filePath("same.desktop"), "[Desktop Entry]\nType=Application\nName=Near\nExec=near\n");
        put(b.filePath("same.desktop"), "[Desktop Entry]\nType=Application\nName=Far\nExec=far\n");
        put(b.filePath("alpha.desktop"), "[Desktop Entry]\nType=Application\nName=alpha\nExec=a\n");
        put(b.filePath("hid.desktop"), "[Desktop Entry]\nType=Application\nName=Hid\nExec=h\nNoDisplay=true\n");
        const auto apps = desktopentry::installed({a.path(), b.path()});
        QStringList names;
        for (const auto& e : apps) names << e.name;
        QCOMPARE(names, (QStringList{"alpha", "Near", "Zeta"}));   // bliži folder pobjeđuje, skriveni izostavljen, sort bez obzira na velika slova
    }
    void quotedKeysAreParsed() {
        const auto d = minitoml::parse(QStringLiteral("[shortcuts]\n\"super+b\" = \"exec:firefox\"\n\"super+=\" = \"quit\"\nplain = \"x\"\n"));
        QCOMPARE(d["shortcuts"]["super+b"].toString(), QStringLiteral("exec:firefox"));
        QCOMPARE(d["shortcuts"]["super+="].toString(), QStringLiteral("quit"));     // = unutar navodnika nije separator
        QCOMPARE(d["shortcuts"]["plain"].toString(), QStringLiteral("x"));
    }
    void canonicalComboMatchesRust() {
        // isti primeri kao canonical_combo_unifies_spellings u crates/wm-config
        QCOMPARE(shortcuts::canonicalCombo("Win+B"), QStringLiteral("super+b"));
        QCOMPARE(shortcuts::canonicalCombo("super+b"), QStringLiteral("super+b"));
        QCOMPARE(shortcuts::canonicalCombo("Shift+Mod4+B"), QStringLiteral("super+shift+b"));
        QCOMPARE(shortcuts::canonicalCombo(" alt + Control + F2 "), QStringLiteral("ctrl+alt+f2"));
        QCOMPARE(shortcuts::canonicalCombo("ctrl+ctrl+alt+x"), QStringLiteral("ctrl+alt+x"));
        QCOMPARE(shortcuts::canonicalCombo("XF86AudioMute"), QStringLiteral("xf86audiomute"));
    }
    void defaultBindingsMatchRustCount() {
        // Rust: default_keybinds_count_is_stable; ako se ova dva broja razilaze, liste su se razišle
        QCOMPARE(shortcuts::defaultBindings().size(), 40);
        for (const auto& d : shortcuts::defaultBindings()) {
            QVERIFY2(shortcuts::validate(d.first, d.second).isEmpty(), qPrintable(d.first));   // sve podrazumevane su ispravne
            QCOMPARE(shortcuts::canonicalCombo(d.first), d.first);                              // i već su kanonske
        }
    }
    void validateRejectsBadInput() {
        QVERIFY(shortcuts::validate("super+b", "exec:firefox").isEmpty());
        QVERIFY(shortcuts::validate("Win+Shift+3", "moveto:3").isEmpty());
        QVERIFY(shortcuts::validate("f11", "fullscreen").isEmpty());               // F-taster sme bez modifikatora
        QVERIFY(shortcuts::validate("xf86audiomute", "exec:x").isEmpty());
        QVERIFY(!shortcuts::validate("b", "exec:firefox").isEmpty());              // bez modifikatora: ukrao bi kucanje
        QVERIFY(!shortcuts::validate("", "close").isEmpty());
        QVERIFY(!shortcuts::validate("super+", "close").isEmpty());                // prazan taster
        QVERIFY(!shortcuts::validate("hyper+b", "close").isEmpty());               // nepoznat modifikator
        QVERIFY(!shortcuts::validate("super+ž", "close").isEmpty());               // nepoznat taster
        QVERIFY(!shortcuts::validate("super+b", "exec:   ").isEmpty());            // prazna komanda
        QVERIFY(!shortcuts::validate("super+b", "workspace:0").isEmpty());
        QVERIFY(!shortcuts::validate("super+b", "workspace:x").isEmpty());
        QVERIFY(!shortcuts::validate("super+b", "dance").isEmpty());
        QVERIFY(shortcuts::validate("super+b", "none").isEmpty());
    }
    void comboFromKeyHandlesModifiersAndSymbols() {
        using namespace Qt;
        QCOMPARE(shortcuts::comboFromKey(Key_B, MetaModifier), QStringLiteral("super+b"));
        QCOMPARE(shortcuts::comboFromKey(Key_B, MetaModifier | ShiftModifier | ControlModifier | AltModifier),
                 QStringLiteral("super+ctrl+alt+shift+b"));
        QCOMPARE(shortcuts::comboFromKey(Key_Exclam, MetaModifier | ShiftModifier), QStringLiteral("super+shift+1"));   // Shift+1 daje '!'
        QCOMPARE(shortcuts::comboFromKey(Key_ParenRight, MetaModifier | ShiftModifier), QStringLiteral("super+shift+0"));
        QCOMPARE(shortcuts::comboFromKey(Key_F2, AltModifier), QStringLiteral("alt+f2"));
        QCOMPARE(shortcuts::comboFromKey(Key_Return, MetaModifier), QStringLiteral("super+return"));
        QCOMPARE(shortcuts::comboFromKey(Key_VolumeUp, NoModifier), QStringLiteral("xf86audioraisevolume"));
        QCOMPARE(shortcuts::comboFromKey(Key_Meta, MetaModifier), QString());       // samo modifikator
        QCOMPARE(shortcuts::comboFromKey(Key_Shift, ShiftModifier), QString());
        // sve što se snimi mora da prođe proveru
        for (int k : {int(Key_A), int(Key_Z), int(Key_5), int(Key_F12), int(Key_Left), int(Key_Tab), int(Key_Minus), int(Key_Equal), int(Key_Print)})
            QVERIFY2(shortcuts::validate(shortcuts::comboFromKey(k, MetaModifier), "close").isEmpty(), qPrintable(QString::number(k)));
    }
    void snapAndWorkspaceCycleActions() {
        QVERIFY(shortcuts::validate("super+left", "snap:left").isEmpty());
        QVERIFY(shortcuts::validate("ctrl+alt+right", "workspace:next").isEmpty());
        QVERIFY(!shortcuts::validate("super+left", "snap:middle").isEmpty());
        QCOMPARE(shortcuts::actionParts("snap:left")["kind"].toString(), QStringLiteral("snap:left"));
        QCOMPARE(shortcuts::actionParts("workspace:next")["kind"].toString(), QStringLiteral("workspace:next"));
        QCOMPARE(shortcuts::actionParts("workspace:3")["arg"].toString(), QStringLiteral("3"));   // brojevi i dalje rade
        QCOMPARE(shortcuts::actionLabel("snap:right"), QStringLiteral("Window to the right half"));
    }
    void actionLabelsAndParts() {
        QCOMPARE(shortcuts::actionLabel("exec:firefox"), QStringLiteral("Run: firefox"));
        QCOMPARE(shortcuts::actionLabel("workspace:3"), QStringLiteral("Workspace 3"));
        QCOMPARE(shortcuts::actionParts("exec:sh -c 'a:b'")["arg"].toString(), QStringLiteral("sh -c 'a:b'"));   // dvotačka u komandi
        QCOMPARE(shortcuts::actionParts("close")["kind"].toString(), QStringLiteral("close"));
        QCOMPARE(shortcuts::displayCombo("super+shift+b"), QStringLiteral("Super + Shift + B"));
        QCOMPARE(shortcuts::displayCombo("xf86audiomute"), QStringLiteral("Audiomute"));
    }
    void shortcutsLayerOverDefaultsAndRoundTrip() {
        QTemporaryDir dir;
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(dir.filePath("nema-config.toml"), dir.filePath("nema.lst"));   // bez config.toml: važe podrazumevane
        auto find = [](const QVariantList& rows, const QString& combo) {
            for (const auto& r : rows) if (r.toMap()["combo"].toString() == combo) return r.toMap();
            return QVariantMap{};
        };
        QCOMPARE(be.shortcuts().size(), 40);
        QCOMPARE(find(be.shortcuts(), "super+f")["action"].toString(), QStringLiteral("fullscreen"));

        // Win+B → browser (nova), Win+F → file manager (sukob s fullscreen: nadjačava)
        QVERIFY(be.setShortcut("Win+B", "exec:firefox").isEmpty());
        QVERIFY(be.setShortcut("win+f", "exec:thunar").isEmpty());
        QVERIFY(be.dirty());
        QCOMPARE(be.shortcuts().size(), 41);
        const auto f = find(be.shortcuts(), "super+f");
        QCOMPARE(f["action"].toString(), QStringLiteral("exec:thunar"));
        QCOMPARE(f["source"].toString(), QStringLiteral("custom"));
        QCOMPARE(f["overrides"].toString(), QStringLiteral("Fullscreen"));      // korisnik vidi šta je zamenio
        QCOMPARE(find(be.shortcuts(), "super+b")["source"].toString(), QStringLiteral("custom"));

        QVERIFY(be.save());
        Backend again(dir.filePath("app.toml"), {});
        again.setExtraPaths(dir.filePath("nema-config.toml"), dir.filePath("nema.lst"));
        QCOMPARE(find(again.shortcuts(), "super+f")["action"].toString(), QStringLiteral("exec:thunar"));
        QCOMPARE(find(again.shortcuts(), "super+b")["action"].toString(), QStringLiteral("exec:firefox"));

        again.removeShortcut("super+f");                                                // vraća podrazumevanu
        QCOMPARE(find(again.shortcuts(), "super+f")["action"].toString(), QStringLiteral("fullscreen"));
        QCOMPARE(find(again.shortcuts(), "super+f")["source"].toString(), QStringLiteral("config"));
        again.removeShortcut("super+b");                                                // nestaje
        QVERIFY(find(again.shortcuts(), "super+b").isEmpty());
    }
    void disableAndRestoreDefaultShortcut() {
        QTemporaryDir dir;
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(dir.filePath("x.toml"), dir.filePath("x.lst"));
        be.disableShortcut("super+h");
        be.disableShortcut("super+nepostoji");                                          // nema osnove: ništa
        QVERIFY(be.save());
        QFile f(dir.filePath("app.toml")); QVERIFY(f.open(QIODevice::ReadOnly));
        QVERIFY(QString::fromUtf8(f.readAll()).contains(QStringLiteral("\"super+h\" = \"none\"")));
        bool found = false;
        for (const auto& r : be.shortcuts()) if (r.toMap()["combo"] == "super+h") { found = true; QVERIFY(r.toMap()["disabled"].toBool()); }
        QVERIFY(found);
        be.removeShortcut("super+h");                                                   // „Vrati“
        for (const auto& r : be.shortcuts()) if (r.toMap()["combo"] == "super+h") QVERIFY(!r.toMap()["disabled"].toBool());
    }
    void setShortcutSameAsBaseCreatesNoOverride() {
        QTemporaryDir dir;
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(dir.filePath("x.toml"), dir.filePath("x.lst"));
        QVERIFY(be.setShortcut("Win+Q", "close").isEmpty());                            // isto što već važi
        QVERIFY(be.save());
        QFile f(dir.filePath("app.toml")); QVERIFY(f.open(QIODevice::ReadOnly));
        QVERIFY(!QString::fromUtf8(f.readAll()).contains(QStringLiteral("super+q")));
    }
    void replaceShortcutMovesComboAndKeepsStateOnError() {
        QTemporaryDir dir;
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(dir.filePath("x.toml"), dir.filePath("x.lst"));
        // izmena podrazumevane: super+w (firefox) → super+shift+w (isto); stara se isključuje
        QVERIFY(be.replaceShortcut("super+w", "super+shift+w", "exec:firefox").isEmpty());
        auto action = [&](const QString& c) {
            for (const auto& r : be.shortcuts()) if (r.toMap()["combo"] == c && !r.toMap()["disabled"].toBool()) return r.toMap()["action"].toString();
            return QString();
        };
        QCOMPARE(action("super+shift+w"), QStringLiteral("exec:firefox"));
        QCOMPARE(action("super+w"), QString());                                         // isključena
        // izmena sopstvene: stara nestaje (ne ostaje „none“)
        QVERIFY(be.replaceShortcut("super+shift+w", "super+ctrl+w", "exec:firefox").isEmpty());
        QCOMPARE(action("super+ctrl+w"), QStringLiteral("exec:firefox"));
        QCOMPARE(action("super+shift+w"), QString());
        // neispravan unos ne menja ništa
        const int before = be.shortcuts().size();
        QVERIFY(!be.replaceShortcut("super+ctrl+w", "w", "exec:firefox").isEmpty());
        QCOMPARE(be.shortcuts().size(), before);
        QCOMPARE(action("super+ctrl+w"), QStringLiteral("exec:firefox"));
    }
    void configKeybindsReplaceDefaultsAsBase() {
        QTemporaryDir dir;
        QFile cfg(dir.filePath("config.toml"));
        QVERIFY(cfg.open(QIODevice::WriteOnly));
        cfg.write("[keybinds]\n\"Win+T\" = \"exec:alacritty\"\n\"super+shift+q\" = \"quit\"\n\"super+x\" = \"none\"\n");
        cfg.close();
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(cfg.fileName(), dir.filePath("x.lst"));
        QStringList combos;
        for (const auto& r : be.shortcuts()) combos << r.toMap()["combo"].toString();
        combos.sort();
        QCOMPARE(combos, (QStringList{"alt+f4", "alt+grave", "alt+print", "ctrl+alt+left", "ctrl+alt+right", "ctrl+print", "f12", "print", "shift+print", "super+d", "super+down", "super+l", "super+left", "super+right", "super+s", "super+shift+q", "super+t", "super+up"}));   // + prečice za nove funkcije; "none" i alias rešeni     // defaulti se ne mešaju; "none" i alias su rešeni
    }
    void fontRenderingAndIconThemeRoundTrip() {
        QTemporaryDir dir;
        {
            Backend be(dir.filePath("app.toml"), {});
            be.setExtraPaths(dir.filePath("x.toml"), dir.filePath("x.lst"));
            QVERIFY(!be.fontRender());                                   // podrazumevano isključeno: sistem se ne dira
            QCOMPARE(be.fontHinting(), QStringLiteral("slight"));
            be.setFontRender(true); be.setFontAntialias(false); be.setFontHinting("full");
            be.setFontSubpixel("bgr"); be.setFontLcdFilter("light"); be.setFontDpi(110); be.setIconTheme("Papirus");
            be.setFontDpi(9999);                                         // van opsega se stegne
            QCOMPARE(be.fontDpi(), 480);
            be.setFontDpi(110);
            QVERIFY(be.save());
        }
        Backend again(dir.filePath("app.toml"), {});
        again.setExtraPaths(dir.filePath("x.toml"), dir.filePath("x.lst"));
        QVERIFY(again.fontRender());
        QVERIFY(!again.fontAntialias());
        QCOMPARE(again.fontHinting(), QStringLiteral("full"));
        QCOMPARE(again.fontSubpixel(), QStringLiteral("bgr"));
        QCOMPARE(again.fontLcdFilter(), QStringLiteral("light"));
        QCOMPARE(again.fontDpi(), 110);
        QCOMPARE(again.iconTheme(), QStringLiteral("Papirus"));
        again.setFontRender(false); again.revert();                      // „Vrati“ vraća sačuvano
        QVERIFY(again.fontRender());
    }
    void behaviorSettingsDefaultFromConfigAndRoundTrip() {
        QTemporaryDir dir;
        QFile cfg(dir.filePath("config.toml"));
        QVERIFY(cfg.open(QIODevice::WriteOnly));
        cfg.write("[general]\nfocus_follows_mouse = false\nroot_menu_command = \"\"\n");
        cfg.close();
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(cfg.fileName(), dir.filePath("x.lst"));
        QVERIFY(!be.focusFollowsMouse());            // preuzeto iz config.toml, ne forsira se true
        QVERIFY(be.clickToFocus() && be.snapOnDrag());
        QVERIFY(!be.rootMenu());                     // prazna komanda = meni isključen
        be.setSnapOnDrag(false); be.setRootMenu(true);
        QVERIFY(be.save());
        Backend again(dir.filePath("app.toml"), {});
        again.setExtraPaths(cfg.fileName(), dir.filePath("x.lst"));
        QVERIFY(!again.snapOnDrag() && again.rootMenu());
        QVERIFY(!again.focusFollowsMouse());
    }
    void workspacesWindowsToolkitRoundTrip() {
        QTemporaryDir dir;
        Backend be(dir.filePath("a.toml"), {});
        be.setExtraPaths(dir.filePath("nema.toml"), dir.filePath("x.lst"));
        QCOMPARE(be.workspaceCount(), 4);                                  // podrazumijevano kao u WM-u
        QCOMPARE(be.workspaceNames().value(0), QStringLiteral("Dev"));
        QCOMPARE(be.titlebarHeight(), 0);
        QCOMPARE(be.borderWidth(), -1);
        QVERIFY(be.xsettings());
        be.setWorkspaceCount(6);
        QCOMPARE(be.workspaceNames(), (QStringList{"Dev", "Web", "Media", "Chat", "5", "6"}));
        be.setWorkspaceName(1, "  Browser ");
        be.setWorkspaceName(2, "");                                         // prazno = broj
        be.setWorkspaceCount(99);                                           // ograničeno na 10
        QCOMPARE(be.workspaceCount(), 10);
        be.setWorkspaceCount(5);
        be.setTitlebarHeight(500); QCOMPARE(be.titlebarHeight(), 64);
        be.setTitlebarHeight(5);   QCOMPARE(be.titlebarHeight(), 20);
        be.setBorderWidth(3);
        be.setQtPlatformTheme("kvantum");
        be.setXsettings(false);
        QVERIFY(be.save());
        QFile f(dir.filePath("a.toml")); QVERIFY(f.open(QIODevice::ReadOnly));
        const QString t = QString::fromUtf8(f.readAll());
        QVERIFY(t.contains("[workspaces]\ncount = 5\n"));
        QVERIFY(t.contains("titlebar_height = 20") && t.contains("border_width = 3"));
        QVERIFY(t.contains("qt_platform_theme = \"kvantum\"") && t.contains("xsettings = false"));
        Backend again(dir.filePath("a.toml"), {});
        again.setExtraPaths(dir.filePath("nema.toml"), dir.filePath("x.lst"));
        QCOMPARE(again.workspaceNames(), (QStringList{"Dev", "Browser", "3", "Chat", "5"}));
        QCOMPARE(again.titlebarHeight(), 20);
        QCOMPARE(again.borderWidth(), 3);
        QCOMPARE(again.qtPlatformTheme(), QStringLiteral("kvantum"));
        QVERIFY(!again.xsettings());
        again.setBorderWidth(-1);                                           // „iz teme“: ključ se ne piše
        QVERIFY(again.save());
        QFile g(dir.filePath("a.toml")); QVERIFY(g.open(QIODevice::ReadOnly));
        QVERIFY(!QString::fromUtf8(g.readAll()).contains("border_width"));
    }
    void workspacesDefaultFromConfigToml() {
        QTemporaryDir dir;
        QFile cfg(dir.filePath("config.toml"));
        QVERIFY(cfg.open(QIODevice::WriteOnly));
        cfg.write("[workspaces]\ncount = 3\nnames = [\"A\", \"B\"]\n");
        cfg.close();
        Backend be(dir.filePath("app.toml"), {});
        be.setExtraPaths(cfg.fileName(), dir.filePath("x.lst"));
        QCOMPARE(be.workspaceNames(), (QStringList{"A", "B", "3"}));
    }
    void screenSettingsRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            Backend be(path, {});
            QCOMPARE(be.screenBlankAfter(), 10);                 // kao X server sam od sebe
            QCOMPARE(be.screenLockAfter(), 0);
            QVERIFY(be.screenInhibitFullscreen());
            be.setScreenBlankAfter(15);
            be.setScreenLockAfter(99999);                        // ograničeno
            be.setScreenSaverCommand("  ~/cuvar --full  ");
            be.setScreenSaverAfter(5);
            be.setScreenInhibitFullscreen(false);
            be.setScreenBlankOnLock(true);
            QVERIFY(!be.screenAction("rm -rf"));                 // samo saver|blank
            QVERIFY(be.save());
        }
        QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
        const QString t = QString::fromUtf8(f.readAll());
        QVERIFY(t.contains("[screen]"));
        QVERIFY(t.contains("saver_command = \"~/cuvar --full\""));
        Backend be(path, {});
        QCOMPARE(be.screenBlankAfter(), 15);
        QCOMPARE(be.screenLockAfter(), 1080);
        QCOMPARE(be.screenSaverAfter(), 5);
        QVERIFY(!be.screenInhibitFullscreen());
        QVERIFY(be.screenBlankOnLock());
    }

    void desktopWidgetsRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            Backend be(path, {});
            QVERIFY(!be.widgetSystem() && !be.widgetPomodoro() && !be.widgetCountdown());
            QCOMPARE(be.pomodoroWork(), 25);
            QCOMPARE(be.pomodoroRounds(), 4);
            be.setWidgetSystem(true);
            be.setWidgetPomodoro(true);
            be.setPomodoroWork(50);
            be.setPomodoroBreak(0);          // ograničeno na 1
            be.setPomodoroLongBreak(500);    // … i na 180
            be.setPomodoroRounds(3);
            be.setWidgetCountdown(true);
            be.setCountdownLabel("Nova \"godina\"");
            be.setCountdownTo("  31.12.2026. 23:59 ");
            QVERIFY(be.save());
        }
        QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
        const QString t = QString::fromUtf8(f.readAll());
        QVERIFY(t.contains("pomodoro_work = 50"));
        QVERIFY(t.contains("countdown_to = \"31.12.2026. 23:59\""));
        Backend be(path, {});
        QVERIFY(be.widgetSystem() && be.widgetPomodoro() && be.widgetCountdown());
        QCOMPARE(be.pomodoroWork(), 50);
        QCOMPARE(be.pomodoroBreak(), 1);
        QCOMPARE(be.pomodoroLongBreak(), 180);
        QCOMPARE(be.pomodoroRounds(), 3);
        QCOMPARE(be.countdownLabel(), QString("Nova \"godina\""));
        QCOMPARE(be.countdownTo(), QString("31.12.2026. 23:59"));
        // isti formati kao widget
        QCOMPARE(Backend::countdownPreview("2026-12-31 18:00"), QString("31.12.2026. 18:00"));
        QCOMPARE(Backend::countdownPreview("2026-12-31"), QString("31.12.2026. 00:00"));
        QCOMPARE(Backend::countdownPreview("1.5.2027."), QString("1.5.2027. 00:00"));
        QVERIFY(Backend::countdownPreview("sutra").isEmpty());
        QVERIFY(Backend::countdownPreview("2026-13-40").isEmpty());
    }

    void widgetOrderMoveAndRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("# moj komentar\n[widgets]\nclock = true\norder = [\"system\", \"clock\"]\n");
        }
        Backend be(path, {});
        QCOMPARE(be.widgetOrder(), QStringList({"system", "clock", "weather", "pomodoro", "countdown", "note", "todo", "world", "shifts", "tea", "quote"}));
        be.moveWidget("clock", -1);                       // na vrh
        QCOMPARE(be.widgetOrder().first(), QString("clock"));
        be.moveWidget("clock", -1);                       // već je prvi: ništa
        be.moveWidget("quote", 1);                        // već je poslednji: ništa
        be.moveWidget("nepostoji", 1);
        be.moveWidget("weather", 2);                      // preko dva mesta
        QCOMPARE(be.widgetOrder(), QStringList({"clock", "system", "pomodoro", "countdown", "weather", "note", "todo", "world", "shifts", "tea", "quote"}));
        QVERIFY(be.dirty());
        QVERIFY(be.save());
        QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
        const QString t = QString::fromUtf8(f.readAll());
        QVERIFY(t.contains("# moj komentar"));
        QVERIFY(t.contains("order = [\"clock\", \"system\", \"pomodoro\", \"countdown\", \"weather\", \"note\", \"todo\", \"world\", \"shifts\", \"tea\", \"quote\"]"));
        Backend again(path, {});
        QCOMPARE(again.widgetOrder(), be.widgetOrder());
    }

    void noteAndTodoSettingsRoundTrip() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            Backend be(path, {});
            QVERIFY(!be.widgetNote() && !be.widgetTodo() && be.todoShowDone());
            QCOMPARE(be.noteColor(), QString("yellow"));
            be.setWidgetNote(true);
            be.setNoteColor("pink");
            be.setWidgetTodo(true);
            be.setTodoShowDone(false);
            QVERIFY(be.save());
        }
        Backend be(path, {});
        QVERIFY(be.widgetNote() && be.widgetTodo() && !be.todoShowDone());
        QCOMPARE(be.noteColor(), QString("pink"));
        be.setNoteColor("ljubicasta");                     // nepoznata boja → žuta
        QCOMPARE(be.noteColor(), QString("yellow"));
    }

    void wave3WidgetSettings() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            Backend be(path, {});
            QCOMPARE(be.teaPresets().size(), 4);                          // podrazumevane vrste čaja
            QCOMPARE(be.quoteTitle(), QString("Quote of the day"));
            // svetski sat
            QVERIFY(be.addWorldZone("Asia/Tokyo"));
            QVERIFY(!be.addWorldZone("Asia/Tokyo"));                       // duplikat
            QVERIFY(!be.addWorldZone("Nema/Grada"));                       // nepoznata zona
            QVERIFY(!be.addWorldZone("  "));
            QVERIFY(be.addWorldZone(" Europe/London "));
            be.moveWorldZone("Europe/London", -1);
            QCOMPARE(be.worldZones(), QStringList({"Europe/London", "Asia/Tokyo"}));
            for (const char* z : {"Europe/Paris", "Europe/Rome", "Asia/Dubai", "Asia/Seoul", "UTC", "Africa/Cairo"})
                QVERIFY(be.addWorldZone(z));
            QVERIFY(!be.addWorldZone("Europe/Oslo"));                      // najviše 8
            be.removeWorldZone("Africa/Cairo");
            QCOMPARE(be.worldZones().size(), 7);
            QVERIFY(Backend::worldTimeNow("Asia/Tokyo").contains("UTC+9"));
            QVERIFY(Backend::worldTimeNow("Nema/Grada").isEmpty());
            QCOMPARE(Backend::worldCityName("Europe/Belgrade"), QString("Belgrade"));
            QVERIFY(Backend::worldCityChoices().size() >= 40);
            be.setWidgetWorld(true);
            // smene
            be.setWidgetShifts(true);
            be.setShiftPattern(" J, P, N, O ");
            be.setShiftStart(Backend::todayIso());
            const QVariantList prev = Backend::shiftPreview(be.shiftPattern(), be.shiftStart(), 5);
            QCOMPARE(prev.size(), 5);
            QCOMPARE(prev[0].toMap().value("token").toString(), QString("J"));
            QCOMPARE(prev[4].toMap().value("token").toString(), QString("J"));
            QVERIFY(Backend::shiftPreview("D,N", "nije datum", 3).isEmpty());
            QCOMPARE(prev[0].toMap().value("abbr").toString(), QString("M"));      // prikaz na engleskom
            // ručni unos ciklusa ide na jeziku korisnika, a u fajl idu interni kodovi
            QCOMPARE(be.shiftPatternText(), QString("M, A, N, O"));
            be.setShiftPatternText("d, n, r, o");
            QCOMPARE(be.shiftPattern(), QString("D, N, S, O"));
            QCOMPARE(Backend::shiftPatternExample(), QString("D, N, R, O"));
            be.setShiftPattern(" J, P, N, O ");
            QVERIFY(Backend::shiftDateValid("27.11.2026.") && !Backend::shiftDateValid("32.1.2026."));
            // čaj
            be.setWidgetTea(true);
            be.setTeaPreset(0, "Zeleni: jasmin", 0);                      // „:“ se izbacuje, minuti najmanje 1
            QCOMPARE(be.teaPresets()[0].toMap().value("name").toString(), QString("Zeleni jasmin"));
            QCOMPARE(be.teaPresets()[0].toMap().value("minutes").toInt(), 1);
            be.removeTeaPreset(3);
            be.addTeaPreset(); be.addTeaPreset(); be.addTeaPreset(); be.addTeaPreset();
            QCOMPARE(be.teaPresets().size(), 6);                           // najviše 6
            be.removeTeaPreset(99);
            // citat
            be.setWidgetQuote(true);
            be.setQuoteTitle("  ");
            QCOMPARE(be.quoteTitle(), QString("Quote of the day"));
            be.setQuoteTitle("Reč dana");
            be.setQuoteSource("file");
            be.setQuoteSource("nesto");
            QCOMPARE(be.quoteSource(), QString("builtin"));
            be.setQuoteSource("file");
            QVERIFY(be.save());
        }
        Backend be(path, {});
        QVERIFY(be.widgetWorld() && be.widgetShifts() && be.widgetTea() && be.widgetQuote());
        QCOMPARE(be.worldZones().first(), QString("Europe/London"));
        QCOMPARE(be.worldZones().size(), 7);
        QCOMPARE(be.shiftPattern(), QString("J, P, N, O"));
        QCOMPARE(be.shiftStart(), Backend::todayIso());
        QCOMPARE(be.teaPresets().size(), 6);
        QCOMPARE(be.teaPresets()[0].toMap().value("name").toString(), QString("Zeleni jasmin"));
        QCOMPARE(be.quoteTitle(), QString("Reč dana"));
        QCOMPARE(be.quoteSource(), QString("file"));
        // fajl citata: broj redova bez komentara
        QTemporaryDir data;
        qputenv("XDG_DATA_HOME", data.path().toUtf8());
        QCOMPARE(Backend::quotesFileCount(), 0);
        QDir().mkpath(data.filePath("wavewm"));
        QFile f(data.filePath("wavewm/quotes.txt")); QVERIFY(f.open(QIODevice::WriteOnly));
        f.write("# x\n\njedan — a\ndva\n"); f.close();
        QCOMPARE(Backend::quotesFileCount(), 2);
        qunsetenv("XDG_DATA_HOME");
    }

    void shiftEditing() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        const QDate today = QDate::currentDate();
        {
            Backend be(path, {});
            QCOMPARE(be.shiftPresetId(), QString());
            QCOMPARE(be.shiftTodayIndex(), -1);
            be.applyShiftPreset("12-24-12-48");
            QCOMPARE(be.shiftCycle(), QStringList({"D", "N", "S", "O"}));
            QCOMPARE(be.shiftPresetId(), QString("12-24-12-48"));
            QCOMPARE(be.shiftTodayIndex(), 0);                            // bez početka: danas je prvi dan
            be.setShiftTodayIndex(3);                                     // „danas je slobodan“
            QCOMPARE(be.shiftTodayIndex(), 3);
            QCOMPARE(shifts::parseDate(be.shiftStart()), today.addDays(-3));
            // nedeljni modeli kreću od ponedeljka
            be.applyShiftPreset("radni-dani");
            QCOMPARE(shifts::parseDate(be.shiftStart()).dayOfWeek(), 1);
            QCOMPARE(be.shiftTodayIndex(), today.dayOfWeek() - 1);
            be.applyShiftPreset("12-24-12-48");
            be.setShiftTodayIndex(3);
            // slaganje ciklusa
            be.setCycleDay(3, "o");
            be.addCycleDay("O");
            QCOMPARE(be.shiftCycle(), QStringList({"D", "N", "S", "O", "O"}));
            QCOMPARE(be.shiftPresetId(), QString("12-24-12-72"));        // prepoznat model
            be.removeCycleDay(0);                                         // dan pre današnjeg: danas ostaje isti
            QCOMPARE(be.shiftCycle(), QStringList({"N", "S", "O", "O"}));
            QCOMPARE(be.shiftTodayIndex(), 2);
            QCOMPARE(be.shiftCycle().at(be.shiftTodayIndex()), QString("O"));
            be.applyShiftPreset("12-24-12-48");
            be.setShiftTodayIndex(3);
            // radno vreme
            QVERIFY(be.setShiftTime("D", "8-20"));
            QVERIFY(!be.setShiftTime("N", "25-7"));
            QCOMPARE(be.shiftTimes().value("D").toString(), QString("08") + QChar(0x2013) + "20");
            // kalendar: 4 nedelje od ovog ponedeljka
            const QVariantList cal = be.shiftCalendar(4);
            QCOMPARE(cal.size(), 28);
            QCOMPARE(shifts::parseDate(cal[0].toMap().value("iso").toString()).dayOfWeek(), 1);
            int todayCell = -1;
            for (int i = 0; i < cal.size(); ++i) if (cal[i].toMap().value("today").toBool()) todayCell = i;
            QCOMPARE(todayCell, today.dayOfWeek() - 1);
            QCOMPARE(cal[todayCell].toMap().value("token").toString(), QString("O"));
            QCOMPARE(cal[todayCell + 1].toMap().value("token").toString(), QString("D"));
            // izmena jednog dana; ista oznaka kao po rasporedu = nema izmene
            const QString tomorrow = today.addDays(1).toString(Qt::ISODate);
            be.setShiftOverride(tomorrow, "GO");
            QCOMPARE(be.shiftOverrides().size(), 1);
            QCOMPARE(be.shiftOverrides()[0].toMap().value("plannedName").toString(), QString("Day"));
            be.setShiftOverride(today.addDays(2).toString(Qt::ISODate), "N");   // po rasporedu je N
            QCOMPARE(be.shiftOverrides().size(), 1);
            be.setShiftOverride(today.addDays(-90).toString(Qt::ISODate), "B");   // stara izmena
            QVERIFY(be.save());
        }
        Backend be(path, {});
        QCOMPARE(be.shiftCycle(), QStringList({"D", "N", "S", "O"}));
        QCOMPARE(be.shiftTodayIndex(), 3);
        QCOMPARE(be.shiftTimes().value("D").toString(), QString("08") + QChar(0x2013) + "20");
        QCOMPARE(be.shiftOverrides().size(), 1);
        QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
        const QString text = QString::fromUtf8(f.readAll());
        QVERIFY(text.contains("shift_times = [\"D=08-20\"]"));
        QVERIFY(!text.contains("=B\""));                                 // starije od 60 dana se ne čuva
        be.setShiftOverride(today.addDays(1).toString(Qt::ISODate), "");
        QCOMPARE(be.shiftOverrides().size(), 0);
        QVERIFY(Backend::shiftPresets().size() >= 8);
        QCOMPARE(Backend::shiftKinds().size(), 9);
    }

    void widgetLayoutModeAndReset() {
        QTemporaryDir dir;
        const QString path = dir.filePath("app.toml");
        {
            Backend be(path, {});
            QCOMPARE(be.widgetLayout(), QString("column"));
            be.setWidgetLayout("free");
            QVERIFY(be.save());
        }
        Backend be(path, {});
        QCOMPARE(be.widgetLayout(), QString("free"));
        be.setWidgetLayout("nesto");
        QCOMPARE(be.widgetLayout(), QString("column"));
        QCOMPARE(be.movedWidgetCount(), 0);
        QFile f(dir.filePath("widget-positions.json")); QVERIFY(f.open(QIODevice::WriteOnly));
        f.write("{\"clock\":[10,20],\"todo\":[300,40]}"); f.close();
        QCOMPARE(be.movedWidgetCount(), 2);
        be.resetWidgetPositions();
        QVERIFY(!QFile::exists(dir.filePath("widget-positions.json")));
        QCOMPARE(be.movedWidgetCount(), 0);
    }

    void wallpaperFoldersCategoriesAndRoundTrip() {
        QTemporaryDir dir;
        auto touch = [&](const QString& rel) {
            QDir().mkpath(QFileInfo(dir.filePath(rel)).path());
            QFile f(dir.filePath(rel)); QVERIFY(f.open(QIODevice::WriteOnly)); f.write("x");
        };
        for (const char* f : {"wp/a.jpg", "wp/B.PNG", "wp/nije.txt", "wp/.skrivena.png", "wp/Planine/v1.webp",
                              "wp/Planine/v2.jpeg", "wp/Planine/Alpi/x.bmp", "wp/Prazno/readme.md", "wp/.git/y.png"})
            touch(f);
        const QString wp = dir.filePath("wp");
        // ista pravila kao WM (wallpaper.rs): redosled, skriveni fajlovi, ekstenzije, podfolderi
        QStringList rel;
        for (const QString& p : wallpapers::imagesIn(wp)) rel << QDir(wp).relativeFilePath(p);
        QCOMPARE(rel, QStringList({"a.jpg", "B.PNG", "Planine/Alpi/x.bmp", "Planine/v1.webp", "Planine/v2.jpeg"}));
        QCOMPARE(wallpapers::imagesIn(wp, 2).size(), 2);
        const auto cats = wallpapers::categories({wp, QString()});
        QCOMPARE(cats.size(), 3);
        QCOMPARE(cats[0].label, QStringLiteral("wp"));
        QCOMPARE(cats[0].count, 5);
        QCOMPARE(cats[1].label, QStringLiteral("wp / Planine"));
        QCOMPARE(cats[2].label, QStringLiteral("wp / Planine / Alpi"));
        QCOMPARE(cats[2].count, 1);

        const QString path = dir.filePath("app.toml");
        {
            QFile f(path); QVERIFY(f.open(QIODevice::WriteOnly));
            f.write("# moj komentar\n[wallpaper]\npath = \"/stara.jpg\"\nmode = \"max\"\n");
        }
        {
            Backend be(path, {});
            QCOMPARE(be.wallpaperSource(), QStringLiteral("image"));         // stari fajl: jedna slika
            QCOMPARE(be.wallpaperMode(), QStringLiteral("max"));
            QVERIFY(be.addWallpaperFolder(wp));
            QCOMPARE(be.wallpaperSource(), QStringLiteral("folder"));        // prvi folder prebacuje izvor
            QVERIFY(!be.addWallpaperFolder(wp + "/"));                       // isti folder
            QVERIFY(!be.addWallpaperFolder(dir.filePath("nema")));
            const auto list = be.wallpaperCategories();
            QCOMPARE(list.size(), 4);                                         // „Sve slike“ + 3 kategorije
            QCOMPARE(list[0].toMap()["count"].toInt(), 5);
            be.setWallpaperCategory(list[2].toMap()["path"].toString());     // wp / Planine
            QCOMPARE(be.wallpaperImages(be.wallpaperCategory(), 0).size(), 3);
            QCOMPARE(be.wallpaperImages(QString(), 2).size(), 2);
            be.setWallpaperOrder("sequential");
            be.setWallpaperOrder("haos");                                    // nevažeće se ne prihvata
            be.setWallpaperInterval(30);
            be.setWallpaperPerMonitor(true);
            be.setWallpaperColor("#102030");
            be.setWallpaperColor("plava");
            QVERIFY(be.save());
        }
        {
            QFile f(path); QVERIFY(f.open(QIODevice::ReadOnly));
            const QString t = QString::fromUtf8(f.readAll());
            QVERIFY(t.contains("# moj komentar"));
            QVERIFY(t.contains("source = \"folder\""));
            QVERIFY(t.contains("order = \"sequential\""));
            QVERIFY(t.contains("interval = 30"));
            QVERIFY(t.contains("per_monitor = true"));
            QVERIFY(t.contains("color = \"#102030\""));
        }
        {
            Backend be(path, {});
            QCOMPARE(be.wallpaperFolders(), QStringList{QDir::cleanPath(wp)});
            QVERIFY(be.wallpaperCategory().endsWith("/wp/Planine"));
            QCOMPARE(be.wallpaperInterval(), 30);
            QVERIFY(be.wallpaperPerMonitor());
            be.removeWallpaperFolder(0);                                     // kategorija iz njega nestaje
            QVERIFY(be.wallpaperCategory().isEmpty());
            be.useWallpaperImage(wp + "/a.jpg");                             // sličica → jedna slika
            QCOMPARE(be.wallpaperSource(), QStringLiteral("image"));
            QCOMPARE(be.wallpaperPath(), wp + "/a.jpg");
        }
        // BUG-015: klik na sličicu — „Iz foldera“ pamti izbor (slajd-šou ostaje), „Jedna slika“ menja putanju
        {
            Backend be(path, {});
            QCOMPARE(be.wallpaperSource(), QStringLiteral("folder"));
            QVERIFY(!be.dirty());
            be.pickWallpaperImage(wp + "/Planine/v1.webp");
            QCOMPARE(be.wallpaperPick(), wp + "/Planine/v1.webp");
            QCOMPARE(be.wallpaperSource(), QStringLiteral("folder"));
            QVERIFY(be.dirty());
            be.revert();                                                       // „Odbaci“ briše i izbor
            QVERIFY(be.wallpaperPick().isEmpty());
            be.setWallpaperSource("image");
            be.pickWallpaperImage(wp + "/a.jpg");
            QCOMPARE(be.wallpaperPath(), wp + "/a.jpg");
            QVERIFY(be.wallpaperPick().isEmpty());
            // galerija za „Jedna slika“: folderi + pozadine iz paketa, bez duplikata
            QDir().mkpath(dir.filePath("bundled"));
            { QFile b(dir.filePath("bundled/wavewm-dusk.jpg")); QVERIFY(b.open(QIODevice::WriteOnly)); b.write("x"); }
            qputenv("WAVEWM_WALLPAPERS", dir.filePath("bundled").toUtf8());
            const QStringList g = be.wallpaperGallery(0);
            qunsetenv("WAVEWM_WALLPAPERS");
            QVERIFY(g.contains(wp + "/a.jpg"));
            QVERIFY(g.contains(dir.filePath("bundled/wavewm-dusk.jpg")));
            QCOMPARE(g.size(), QSet<QString>(g.begin(), g.end()).size());
            QCOMPARE(be.wallpaperGallery(1).size(), 1);
        }
        // folderi se uključuju/isključuju (ostaju na listi): folders_off, kategorije i slike samo iz uključenih
        {
            Backend be(path, {});
            QVERIFY(be.addWallpaperFolder(dir.filePath("bundled")) || be.wallpaperFolders().contains(dir.filePath("bundled")));
            const int bi = be.wallpaperFolders().indexOf(dir.filePath("bundled"));
            QVERIFY(bi >= 0 && be.wallpaperFolderOn(bi));
            const int before = be.wallpaperImages(QString(), 0).size();
            be.setWallpaperCategory(dir.filePath("bundled"));
            be.setWallpaperFolderOn(bi, false);
            QVERIFY(!be.wallpaperFolderOn(bi));
            QVERIFY(be.wallpaperCategory().isEmpty());                         // kategorija iz isključenog foldera
            QCOMPARE(be.wallpaperImages(QString(), 0).size(), before - 1);
            QVERIFY(be.wallpaperFolders().contains(dir.filePath("bundled")));  // i dalje na listi
            QVERIFY(be.save());
            QFile saved(path); QVERIFY(saved.open(QIODevice::ReadOnly));
            const auto doc = minitoml::parse(QString::fromUtf8(saved.readAll()));
            QCOMPARE(doc.value("wallpaper").value("folders_off").toStringList(), QStringList{dir.filePath("bundled")});
            Backend again(path, {});
            QVERIFY(!again.wallpaperFolderOn(again.wallpaperFolders().indexOf(dir.filePath("bundled"))));
            again.setWallpaperFolderOn(again.wallpaperFolders().indexOf(dir.filePath("bundled")), true);
            QVERIFY(again.wallpaperFoldersOff().isEmpty());
            // uklanjanje isključenog foldera ga briše i iz folders_off
            again.setWallpaperFolderOn(again.wallpaperFolders().indexOf(dir.filePath("bundled")), false);
            again.removeWallpaperFolder(again.wallpaperFolders().indexOf(dir.filePath("bundled")));
            QVERIFY(again.wallpaperFoldersOff().isEmpty());
            QCOMPARE(again.imageCount(wp + "/Planine"), 3);
            // birač foldera: folderi prvi, bez skrivenih; slike samo kad se traže
            QDir().mkpath(wp + "/.skriven");
            const QVariantList ls = again.listDirectory(wp, false);
            QVERIFY(!ls.isEmpty());
            QVERIFY(std::all_of(ls.begin(), ls.end(), [](const QVariant& v) { return v.toMap().value("dir").toBool(); }));
            QVERIFY(std::none_of(ls.begin(), ls.end(), [](const QVariant& v) { return v.toMap().value("name").toString().startsWith('.'); }));
            const QVariantList li = again.listDirectory(wp, true);
            QVERIFY(li.size() > ls.size());
            QVERIFY(li.first().toMap().value("dir").toBool());                 // folderi pre slika
            QCOMPARE(again.parentDirectory(wp + "/Planine"), wp);
            QCOMPARE(again.parentDirectory("/"), QStringLiteral("/"));
            QVERIFY(!again.places().isEmpty());
        }
        // trenutne slike iz stanja WM-a
        { QFile f(dir.filePath("state")); QVERIFY(f.open(QIODevice::WriteOnly));
          f.write("key=x\ncurrent=/a/1.jpg\ncurrent=/b/2.png\n"); }
        QCOMPARE(wallpapers::currentImages(dir.filePath("state")), QStringList({"/a/1.jpg", "/b/2.png"}));
        QVERIFY(wallpapers::currentImages(dir.filePath("nema")).isEmpty());
    }

    void revertDropsChanges() {
        QTemporaryDir dir;
        Backend be(dir.filePath("a.toml"), {dir.filePath("nema.toml")});
        be.setWallpaperPath("/x.png");
        QVERIFY(be.dirty());
        be.revert();
        QVERIFY(!be.dirty());
        QCOMPARE(be.wallpaperPath(), QString());
    }
};

QTEST_MAIN(BackendTest)
#include "test_backend.moc"
