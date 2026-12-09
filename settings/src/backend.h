// settings/src/backend.h — logika aplikacije za postavke (bez ikakvog UI-ja).
#pragma once

#include <algorithm>
#include <QFileInfo>
#include <QObject>

#include "desktopentry.h"
#include <QStringList>
#include <QVariantList>
#include <QMap>
#include <QVariantMap>

class Backend : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString version READ version CONSTANT)
    Q_PROPERTY(QVariantList themes READ themes NOTIFY themesChanged)
    Q_PROPERTY(QString currentTheme READ currentTheme WRITE setCurrentTheme NOTIFY changed)
    Q_PROPERTY(QString wallpaperPath READ wallpaperPath WRITE setWallpaperPath NOTIFY changed)
    Q_PROPERTY(QString wallpaperMode READ wallpaperMode WRITE setWallpaperMode NOTIFY changed)
    // izvor: "image" (jedna slika) ili "folder" (folderi/kategorije, slajd-šou); v. wallpapers.h
    Q_PROPERTY(QString wallpaperSource READ wallpaperSource WRITE setWallpaperSource NOTIFY changed)
    Q_PROPERTY(QStringList wallpaperFolders READ wallpaperFolders NOTIFY changed)
    // folderi sa liste koji su isključeni (`[wallpaper] folders_off`)
    Q_PROPERTY(QStringList wallpaperFoldersOff READ wallpaperFoldersOff NOTIFY changed)
    Q_PROPERTY(QString bundledWallpapers READ bundledWallpapers CONSTANT)   // pozadine iz paketa ili ""
    Q_PROPERTY(QString wallpaperCategory READ wallpaperCategory WRITE setWallpaperCategory NOTIFY changed)
    Q_PROPERTY(QString wallpaperOrder READ wallpaperOrder WRITE setWallpaperOrder NOTIFY changed)
    Q_PROPERTY(int wallpaperInterval READ wallpaperInterval WRITE setWallpaperInterval NOTIFY changed)
    Q_PROPERTY(bool wallpaperPerMonitor READ wallpaperPerMonitor WRITE setWallpaperPerMonitor NOTIFY changed)
    Q_PROPERTY(QString wallpaperColor READ wallpaperColor WRITE setWallpaperColor NOTIFY changed)
    // „Iz foldera“: slika izabrana klikom u galeriji, od nje kreće slajd-šou posle „Primeni“ ("" = nijedna)
    Q_PROPERTY(QString wallpaperPick READ wallpaperPick NOTIFY changed)
    // [screen]: gašenje ekrana, zaključavanje i čuvar ekrana (minuti, 0 = nikad)
    Q_PROPERTY(int screenBlankAfter READ screenBlankAfter WRITE setScreenBlankAfter NOTIFY changed)
    Q_PROPERTY(int screenLockAfter READ screenLockAfter WRITE setScreenLockAfter NOTIFY changed)
    Q_PROPERTY(QString screenSaverCommand READ screenSaverCommand WRITE setScreenSaverCommand NOTIFY changed)
    Q_PROPERTY(int screenSaverAfter READ screenSaverAfter WRITE setScreenSaverAfter NOTIFY changed)
    Q_PROPERTY(bool screenInhibitFullscreen READ screenInhibitFullscreen WRITE setScreenInhibitFullscreen NOTIFY changed)
    Q_PROPERTY(bool screenBlankOnLock READ screenBlankOnLock WRITE setScreenBlankOnLock NOTIFY changed)
    Q_PROPERTY(QString fontFamily READ fontFamily WRITE setFontFamily NOTIFY changed)
    Q_PROPERTY(double fontSize READ fontSize WRITE setFontSize NOTIFY changed)
    Q_PROPERTY(bool fontRender READ fontRender WRITE setFontRender NOTIFY changed)
    Q_PROPERTY(bool fontAntialias READ fontAntialias WRITE setFontAntialias NOTIFY changed)
    Q_PROPERTY(QString fontHinting READ fontHinting WRITE setFontHinting NOTIFY changed)
    Q_PROPERTY(QString fontSubpixel READ fontSubpixel WRITE setFontSubpixel NOTIFY changed)
    Q_PROPERTY(QString fontLcdFilter READ fontLcdFilter WRITE setFontLcdFilter NOTIFY changed)
    Q_PROPERTY(int fontDpi READ fontDpi WRITE setFontDpi NOTIFY changed)
    Q_PROPERTY(bool focusFollowsMouse READ focusFollowsMouse WRITE setFocusFollowsMouse NOTIFY changed)
    Q_PROPERTY(bool clickToFocus READ clickToFocus WRITE setClickToFocus NOTIFY changed)
    Q_PROPERTY(bool snapOnDrag READ snapOnDrag WRITE setSnapOnDrag NOTIFY changed)
    // — Alt+Tab i runner ([windows]) —
    Q_PROPERTY(bool switcherPreviews READ switcherPreviews WRITE setSwitcherPreviews NOTIFY changed)
    Q_PROPERTY(bool switcherAllWorkspaces READ switcherAllWorkspaces WRITE setSwitcherAllWorkspaces NOTIFY changed)
    Q_PROPERTY(bool switcherGroupApps READ switcherGroupApps WRITE setSwitcherGroupApps NOTIFY changed)
    Q_PROPERTY(bool animations READ animations WRITE setAnimations NOTIFY changed)
    Q_PROPERTY(bool osd READ osd WRITE setOsd NOTIFY changed)
    Q_PROPERTY(QVariantList defaultApps READ defaultApps NOTIFY changed)
    Q_PROPERTY(bool polkitAgent READ polkitAgent WRITE setPolkitAgent NOTIFY changed)
    Q_PROPERTY(bool argbFrames READ argbFrames WRITE setArgbFrames NOTIFY changed)
    Q_PROPERTY(bool focusStealing READ focusStealing WRITE setFocusStealing NOTIFY changed)
    Q_PROPERTY(bool rootMenu READ rootMenu WRITE setRootMenu NOTIFY changed)
    Q_PROPERTY(QString iconTheme READ iconTheme WRITE setIconTheme NOTIFY changed)
    Q_PROPERTY(QStringList iconThemes READ iconThemes CONSTANT)
    Q_PROPERTY(bool mouseApply READ mouseApply WRITE setMouseApply NOTIFY changed)
    Q_PROPERTY(double mouseSpeed READ mouseSpeed WRITE setMouseSpeed NOTIFY changed)
    Q_PROPERTY(bool naturalScroll READ naturalScroll WRITE setNaturalScroll NOTIFY changed)
    Q_PROPERTY(bool leftHanded READ leftHanded WRITE setLeftHanded NOTIFY changed)
    Q_PROPERTY(bool tapToClick READ tapToClick WRITE setTapToClick NOTIFY changed)
    Q_PROPERTY(QString cursorTheme READ cursorTheme WRITE setCursorTheme NOTIFY changed)
    Q_PROPERTY(int cursorSize READ cursorSize WRITE setCursorSize NOTIFY changed)
    // — pravila po aplikaciji —
    Q_PROPERTY(QVariantList rules READ rules NOTIFY changed)
    // — autostart —
    Q_PROPERTY(QStringList autostartApps READ autostartApps NOTIFY changed)
    Q_PROPERTY(QStringList configAutostart READ configAutostart NOTIFY extrasChanged)
    Q_PROPERTY(QVariantList installedApps READ installedApps CONSTANT)
    // — tastatura —
    Q_PROPERTY(bool keyboardApply READ keyboardApply WRITE setKeyboardApply NOTIFY changed)
    Q_PROPERTY(QStringList keyboardLayouts READ keyboardLayouts NOTIFY changed)
    Q_PROPERTY(QStringList keyboardVariants READ keyboardVariants NOTIFY changed)
    Q_PROPERTY(QString keyboardToggle READ keyboardToggle WRITE setKeyboardToggle NOTIFY changed)
    Q_PROPERTY(bool keyboardCapsEscape READ keyboardCapsEscape WRITE setKeyboardCapsEscape NOTIFY changed)
    Q_PROPERTY(QVariantList layoutChoices READ layoutChoices NOTIFY extrasChanged)
    Q_PROPERTY(QVariantList toggleChoices READ toggleChoices CONSTANT)
    // — prečice —
    Q_PROPERTY(QVariantList shortcuts READ shortcuts NOTIFY changed)
    Q_PROPERTY(QVariantList builtinActions READ builtinActions CONSTANT)
    // — ikonice na radnoj površini —
    Q_PROPERTY(bool desktopIcons READ desktopIcons WRITE setDesktopIcons NOTIFY changed)
    Q_PROPERTY(QString desktopMode READ desktopMode WRITE setDesktopMode NOTIFY changed)
    // — snimanje ekrana ([screenshot]) —
    Q_PROPERTY(QString shotDir READ shotDir WRITE setShotDir NOTIFY changed)
    Q_PROPERTY(int shotDelay READ shotDelay WRITE setShotDelay NOTIFY changed)
    Q_PROPERTY(bool shotCopy READ shotCopy WRITE setShotCopy NOTIFY changed)
    Q_PROPERTY(bool shotNotify READ shotNotify WRITE setShotNotify NOTIFY changed)
    Q_PROPERTY(int shotFps READ shotFps WRITE setShotFps NOTIFY changed)
    // — obavještenja ([notifications], wavewm-notify) —
    Q_PROPERTY(bool notifyEnabled READ notifyEnabled WRITE setNotifyEnabled NOTIFY changed)
    Q_PROPERTY(QString notifyPosition READ notifyPosition WRITE setNotifyPosition NOTIFY changed)
    Q_PROPERTY(int notifyTimeout READ notifyTimeout WRITE setNotifyTimeout NOTIFY changed)
    Q_PROPERTY(int notifyMax READ notifyMax WRITE setNotifyMax NOTIFY changed)
    Q_PROPERTY(bool notifyDnd READ notifyDnd WRITE setNotifyDnd NOTIFY changed)
    // — vrijeme i widgeti ([weather], [widgets]) —
    Q_PROPERTY(QString weatherSource READ weatherSource WRITE setWeatherSource NOTIFY changed)
    Q_PROPERTY(QString weatherCity READ weatherCity WRITE setWeatherCity NOTIFY changed)
    Q_PROPERTY(QString weatherUnits READ weatherUnits WRITE setWeatherUnits NOTIFY changed)
    Q_PROPERTY(bool weatherRunner READ weatherRunner WRITE setWeatherRunner NOTIFY changed)
    Q_PROPERTY(bool widgetClock READ widgetClock WRITE setWidgetClock NOTIFY changed)
    Q_PROPERTY(bool widgetWeather READ widgetWeather WRITE setWidgetWeather NOTIFY changed)
    Q_PROPERTY(QString widgetPosition READ widgetPosition WRITE setWidgetPosition NOTIFY changed)
    Q_PROPERTY(QStringList widgetOrder READ widgetOrder NOTIFY changed)
    Q_PROPERTY(QString widgetLayout READ widgetLayout WRITE setWidgetLayout NOTIFY changed)   // "column" | "free"
    Q_PROPERTY(bool widgetWorld READ widgetWorld WRITE setWidgetWorld NOTIFY changed)
    Q_PROPERTY(QStringList worldZones READ worldZones NOTIFY changed)
    Q_PROPERTY(bool widgetShifts READ widgetShifts WRITE setWidgetShifts NOTIFY changed)
    Q_PROPERTY(QString shiftPattern READ shiftPattern WRITE setShiftPattern NOTIFY changed)
    // isti ciklus sa oznakama na jeziku korisnika (za upis rukom); čuvaju se interni kodovi
    Q_PROPERTY(QString shiftPatternText READ shiftPatternText WRITE setShiftPatternText NOTIFY changed)
    Q_PROPERTY(QString shiftPatternExample READ shiftPatternExample CONSTANT)
    Q_PROPERTY(QString shiftStart READ shiftStart WRITE setShiftStart NOTIFY changed)
    Q_PROPERTY(QStringList shiftCycle READ shiftCycle NOTIFY changed)          // oznake ciklusa
    Q_PROPERTY(int shiftTodayIndex READ shiftTodayIndex NOTIFY changed)        // koji je dan ciklusa danas (-1)
    Q_PROPERTY(QString shiftPresetId READ shiftPresetId NOTIFY changed)        // "" = svoj raspored
    Q_PROPERTY(QVariantMap shiftTimes READ shiftTimes NOTIFY changed)          // oznaka → "07–19"
    Q_PROPERTY(QVariantList shiftOverrides READ shiftOverrides NOTIFY changed) // izmenjeni dani (od juče nadalje)
    Q_PROPERTY(bool widgetTea READ widgetTea WRITE setWidgetTea NOTIFY changed)
    Q_PROPERTY(QVariantList teaPresets READ teaPresets NOTIFY changed)          // {name, minutes}
    Q_PROPERTY(bool widgetQuote READ widgetQuote WRITE setWidgetQuote NOTIFY changed)
    Q_PROPERTY(QString quoteTitle READ quoteTitle WRITE setQuoteTitle NOTIFY changed)
    Q_PROPERTY(QString quoteSource READ quoteSource WRITE setQuoteSource NOTIFY changed)
    Q_PROPERTY(bool widgetNote READ widgetNote WRITE setWidgetNote NOTIFY changed)
    Q_PROPERTY(QString noteColor READ noteColor WRITE setNoteColor NOTIFY changed)
    Q_PROPERTY(bool widgetTodo READ widgetTodo WRITE setWidgetTodo NOTIFY changed)
    Q_PROPERTY(bool todoShowDone READ todoShowDone WRITE setTodoShowDone NOTIFY changed)
    Q_PROPERTY(bool widgetSystem READ widgetSystem WRITE setWidgetSystem NOTIFY changed)
    Q_PROPERTY(bool widgetPomodoro READ widgetPomodoro WRITE setWidgetPomodoro NOTIFY changed)
    Q_PROPERTY(int pomodoroWork READ pomodoroWork WRITE setPomodoroWork NOTIFY changed)
    Q_PROPERTY(int pomodoroBreak READ pomodoroBreak WRITE setPomodoroBreak NOTIFY changed)
    Q_PROPERTY(int pomodoroLongBreak READ pomodoroLongBreak WRITE setPomodoroLongBreak NOTIFY changed)
    Q_PROPERTY(int pomodoroRounds READ pomodoroRounds WRITE setPomodoroRounds NOTIFY changed)
    Q_PROPERTY(bool widgetCountdown READ widgetCountdown WRITE setWidgetCountdown NOTIFY changed)
    Q_PROPERTY(QString countdownLabel READ countdownLabel WRITE setCountdownLabel NOTIFY changed)
    Q_PROPERTY(QString countdownTo READ countdownTo WRITE setCountdownTo NOTIFY changed)
    Q_PROPERTY(QString weatherResult READ weatherResult NOTIFY weatherResultChanged)
    Q_PROPERTY(int desktopSize READ desktopSize WRITE setDesktopSize NOTIFY changed)
    Q_PROPERTY(QString desktopFolder READ desktopFolder WRITE setDesktopFolder NOTIFY changed)
    // — radni prostori, prozori, toolkit —
    Q_PROPERTY(int workspaceCount READ workspaceCount WRITE setWorkspaceCount NOTIFY changed)
    Q_PROPERTY(QStringList workspaceNames READ workspaceNames NOTIFY changed)
    Q_PROPERTY(int titlebarHeight READ titlebarHeight WRITE setTitlebarHeight NOTIFY changed)
    Q_PROPERTY(int borderWidth READ borderWidth WRITE setBorderWidth NOTIFY changed)
    Q_PROPERTY(QString qtPlatformTheme READ qtPlatformTheme WRITE setQtPlatformTheme NOTIFY changed)
    Q_PROPERTY(bool xsettings READ xsettings WRITE setXsettings NOTIFY changed)
    Q_PROPERTY(QStringList fontFamilies READ fontFamilies CONSTANT)
    Q_PROPERTY(QStringList cursorThemes READ cursorThemes CONSTANT)
    Q_PROPERTY(bool dirty READ dirty NOTIFY changed)
    Q_PROPERTY(QString status READ status NOTIFY statusChanged)
    Q_PROPERTY(QVariantMap theme READ theme NOTIFY changed)
    // jezik: "auto" (sistem / instaler) ili oznaka iz po/LINGUAS ("en", "de", "sr@latin"…); top-level `language`
    Q_PROPERTY(QString language READ language WRITE setLanguage NOTIFY changed)
    Q_PROPERTY(QString systemLanguage READ systemLanguage CONSTANT)
    // [{v: "de", t: "Deutsch", e: "German"}…] — engleski prvi; `e` se u QML-u prevodi u trenutni jezik
    Q_PROPERTY(QVariantList languages READ languages CONSTANT)

public:
    static QString version() {
#ifdef WAVEWM_VERSION
        return QStringLiteral(WAVEWM_VERSION);
#else
        return QStringLiteral("dev");
#endif
    }
    QString language() const { return m_language; }
    void setLanguage(const QString& v);
    /// Jezik koji bi važio uz "auto" (sistemski appearance.toml ili LANG), npr. "de"
    static QString systemLanguage();
    static QVariantList languages();
    /// Putanje su parametri da bi se mogle testirati na privremenom folderu.
    explicit Backend(QString appearancePath = {}, QStringList themeFiles = {}, QObject* parent = nullptr);

    // — tema —
    QVariantList themes() const { return m_themes; }
    QString currentTheme() const { return m_theme; }
    void setCurrentTheme(const QString& v) { set(m_theme, v); }
    /// Mapa boja trenutne teme (za bojenje samog prozora postavki)
    QVariantMap theme() const;

    QString wallpaperPath() const { return m_wpPath; }
    void setWallpaperPath(const QString& v) { set(m_wpPath, v); }
    QString wallpaperMode() const { return m_wpMode; }
    void setWallpaperMode(const QString& v) { set(m_wpMode, v); }
    QString wallpaperSource() const { return m_wpSource; }
    void setWallpaperSource(const QString& v) { if (v == u"image" || v == u"folder") set(m_wpSource, v); }
    QStringList wallpaperFolders() const { return m_wpFolders; }
    QStringList wallpaperFoldersOff() const { return m_wpFoldersOff; }
    /// Uključeni folderi (iz njih se biraju slike, kategorije i galerija)
    QStringList activeWallpaperFolders() const;
    Q_INVOKABLE bool wallpaperFolderOn(int index) const;
    /// Uključi/isključi folder sa liste (ostaje na listi)
    Q_INVOKABLE void setWallpaperFolderOn(int index, bool on);
    /// Broj slika u folderu (i podfolderima)
    Q_INVOKABLE int imageCount(const QString& dir) const;

    // ── birač foldera/slike (umesto Qt-ovog dijaloga, u bojama teme) ──
    /// Sadržaj foldera: [{name, path, dir}], folderi prvi, bez skrivenih; `images` = i slike
    Q_INVOKABLE QVariantList listDirectory(const QString& dir, bool images) const;
    /// Brza mesta: [{label, path}] (lično, Slike, Radna površina, Preuzimanja, WaveWM pozadine, ceo disk)
    Q_INVOKABLE QVariantList places() const;
    Q_INVOKABLE QString parentDirectory(const QString& dir) const;
    Q_INVOKABLE bool isDirectory(const QString& path) const;
    /// `wavewm` pored ovog programa ili iz PATH-a ("" ako ga nema)
    static QString wavewmBin();
    /// Folder sa pozadinama koje dolaze uz WaveWM (WAVEWM_WALLPAPERS, /usr/share/backgrounds/wavewm…), "" ako ga nema
    static QString bundledWallpapers() {
        QStringList dirs{qEnvironmentVariable("WAVEWM_WALLPAPERS"), QStringLiteral("/usr/share/backgrounds/wavewm"),
                         QStringLiteral("/usr/local/share/backgrounds/wavewm")};
        for (const QString& d : dirs)
            if (!d.isEmpty() && QFileInfo(d).isDir()) return d;
        return {};
    }
    QString wallpaperCategory() const { return m_wpCategory; }
    void setWallpaperCategory(const QString& v) { set(m_wpCategory, v); }
    QString wallpaperOrder() const { return m_wpOrder; }
    void setWallpaperOrder(const QString& v) { if (v == u"random" || v == u"sequential") set(m_wpOrder, v); }
    int wallpaperInterval() const { return m_wpInterval; }
    void setWallpaperInterval(int v) { set(m_wpInterval, std::clamp(v, 0, 10080)); }
    bool wallpaperPerMonitor() const { return m_wpPerMonitor; }
    void setWallpaperPerMonitor(bool v) { set(m_wpPerMonitor, v); }
    QString wallpaperColor() const { return m_wpColor; }
    void setWallpaperColor(const QString& v);
    /// Dodaj folder sa pozadinama (false: prazno, ne postoji ili je već tu)
    Q_INVOKABLE bool addWallpaperFolder(const QString& path);
    Q_INVOKABLE void removeWallpaperFolder(int index);
    /// [{label, path, count}] za izabrane foldere; prva stavka je „Sve slike“ (path "")
    Q_INVOKABLE QVariantList wallpaperCategories() const;
    /// Slike izabrane kategorije (ili svih foldera), za sličice
    Q_INVOKABLE QStringList wallpaperImages(const QString& category, int limit) const;
    /// Slike koje WM trenutno prikazuje (po monitoru)
    Q_INVOKABLE QStringList currentWallpapers() const;
    /// `wavewm --wallpaper next` (važi za primenjene postavke)
    Q_INVOKABLE bool nextWallpaper();
    QString wallpaperPick() const { return m_wpPick; }
    /// Klik na sličicu: „Jedna slika“ → ta slika postaje pozadina; „Iz foldera“ → slajd-šou kreće od nje.
    /// Važi posle „Primeni“ (folderi: `wavewm --wallpaper set`).
    Q_INVOKABLE void pickWallpaperImage(const QString& path);
    /// Galerija za „Jedna slika“: slike iz foldera i pozadine koje dolaze uz WaveWM (bez duplikata)
    Q_INVOKABLE QStringList wallpaperGallery(int limit) const;
    int screenBlankAfter() const { return m_scrBlank; }
    void setScreenBlankAfter(int v) { set(m_scrBlank, std::clamp(v, 0, 1080)); }
    int screenLockAfter() const { return m_scrLock; }
    void setScreenLockAfter(int v) { set(m_scrLock, std::clamp(v, 0, 1080)); }
    QString screenSaverCommand() const { return m_scrSaverCmd; }
    void setScreenSaverCommand(const QString& v) { set(m_scrSaverCmd, v.trimmed()); }
    int screenSaverAfter() const { return m_scrSaver; }
    void setScreenSaverAfter(int v) { set(m_scrSaver, std::clamp(v, 0, 1080)); }
    bool screenInhibitFullscreen() const { return m_scrInhibitFs; }
    void setScreenInhibitFullscreen(bool v) { set(m_scrInhibitFs, v); }
    bool screenBlankOnLock() const { return m_scrBlankOnLock; }
    void setScreenBlankOnLock(bool v) { set(m_scrBlankOnLock, v); }
    /// `wavewm --screen saver|blank` (važi za primenjene postavke)
    Q_INVOKABLE bool screenAction(const QString& what);
    /// Sličica iz foldera → izvor „jedna slika“ (dvoklik: samo ova slika, bez slajd-šoua)
    Q_INVOKABLE void useWallpaperImage(const QString& path);
    QString fontFamily() const { return m_font; }
    void setFontFamily(const QString& v) { set(m_font, v); }
    bool fontRender() const { return m_fontRender; }
    void setFontRender(bool v) { set(m_fontRender, v); }
    bool fontAntialias() const { return m_fontAa; }
    void setFontAntialias(bool v) { set(m_fontAa, v); }
    QString fontHinting() const { return m_fontHinting; }
    void setFontHinting(const QString& v) { set(m_fontHinting, v); }
    QString fontSubpixel() const { return m_fontSubpixel; }
    void setFontSubpixel(const QString& v) { set(m_fontSubpixel, v); }
    QString fontLcdFilter() const { return m_fontLcd; }
    void setFontLcdFilter(const QString& v) { set(m_fontLcd, v); }
    int fontDpi() const { return m_fontDpi; }
    void setFontDpi(int v) { set(m_fontDpi, qBound(0, v, 480)); }
    bool focusFollowsMouse() const { return m_focusFollows; }
    void setFocusFollowsMouse(bool v) { set(m_focusFollows, v); }
    bool clickToFocus() const { return m_clickFocus; }
    void setClickToFocus(bool v) { set(m_clickFocus, v); }
    bool snapOnDrag() const { return m_snapDrag; }
    bool switcherPreviews() const { return m_swPreviews; }
    void setSwitcherPreviews(bool v) { set(m_swPreviews, v); }
    bool switcherAllWorkspaces() const { return m_swAll; }
    void setSwitcherAllWorkspaces(bool v) { set(m_swAll, v); }
    bool switcherGroupApps() const { return m_swGroup; }
    void setSwitcherGroupApps(bool v) { set(m_swGroup, v); }
    bool animations() const { return m_animations; }
    void setAnimations(bool v) { set(m_animations, v); }
    bool osd() const { return m_osd; }
    void setOsd(bool v) { set(m_osd, v); }
    bool argbFrames() const { return m_argbFrames; }
    void setArgbFrames(bool v) { set(m_argbFrames, v); }
    bool focusStealing() const { return m_focusStealing; }
    void setFocusStealing(bool v) { set(m_focusStealing, v); }
    void setSnapOnDrag(bool v) { set(m_snapDrag, v); }
    bool rootMenu() const { return m_rootMenu; }
    void setRootMenu(bool v) { set(m_rootMenu, v); }
    QString iconTheme() const { return m_iconTheme; }
    void setIconTheme(const QString& v) { set(m_iconTheme, v); }
    QStringList iconThemes() const { return m_iconThemes; }
    double fontSize() const { return m_fontSize; }
    void setFontSize(double v) { set(m_fontSize, v); }
    bool mouseApply() const { return m_mouseApply; }
    void setMouseApply(bool v) { set(m_mouseApply, v); }
    double mouseSpeed() const { return m_speed; }
    void setMouseSpeed(double v) { set(m_speed, v); }
    bool naturalScroll() const { return m_natural; }
    void setNaturalScroll(bool v) { set(m_natural, v); }
    bool leftHanded() const { return m_left; }
    void setLeftHanded(bool v) { set(m_left, v); }
    bool tapToClick() const { return m_tap; }
    void setTapToClick(bool v) { set(m_tap, v); }
    QString cursorTheme() const { return m_cursor; }
    void setCursorTheme(const QString& v) { set(m_cursor, v); }
    int cursorSize() const { return m_cursorSize; }
    void setCursorSize(int v) { set(m_cursorSize, v); }

    // — radni prostori (1..10; imena uvijek ima tačno `workspaceCount`) —
    static constexpr int kMaxWorkspaces = 10;
    int workspaceCount() const { return m_wsNames.size(); }
    void setWorkspaceCount(int v);
    QStringList workspaceNames() const { return m_wsNames; }
    Q_INVOKABLE void setWorkspaceName(int index, const QString& name);
    QVariantList defaultApps() const;
    bool polkitAgent() const { return m_polkitAgent; }
    void setPolkitAgent(bool v) { set(m_polkitAgent, v); }
    // Podrazumevani program za vrstu („browser“, „audio“…; ID .desktop fajla). Upisuje se na „Primeni“.
    Q_INVOKABLE void setDefaultApp(const QString& key, const QString& id);
    // — prozori: 0 / -1 = uzmi iz teme —
    int titlebarHeight() const { return m_titlebarH; }
    void setTitlebarHeight(int v) { set(m_titlebarH, v <= 0 ? 0 : qBound(20, v, 64)); }
    int borderWidth() const { return m_borderW; }
    void setBorderWidth(int v) { set(m_borderW, v < 0 ? -1 : qBound(0, v, 8)); }
    // — toolkit —
    QString qtPlatformTheme() const { return m_qtTheme; }
    void setQtPlatformTheme(const QString& v) { set(m_qtTheme, v); }
    bool xsettings() const { return m_xsettings; }
    void setXsettings(bool v) { set(m_xsettings, v); }

    // — pravila po aplikaciji: svako pravilo je mapa sa ključevima cls, title, workspace (0 = ne diraj),
    //   width, height (0 = ne diraj) i above, sticky, titlebar, maximized, skipTaskbar (0 = ne diraj, 1 = da, 2 = ne) —
    QVariantList rules() const { return m_rules; }

    // — meni desnog klika na radnoj površini: stavke "Naziv|komanda", "-" = separator.
    //   Prazna lista = podrazumijevane stavke (ili menu.toml). —
    Q_PROPERTY(QVariantList menuItems READ menuItems NOTIFY changed)
    Q_PROPERTY(bool menuCustom READ menuCustom NOTIFY changed)
    QVariantList menuItems() const;            // [{label, command, separator}] — prikazuje se i podrazumijevani sadržaj
    bool menuCustom() const { return !m_menuItems.isEmpty(); }
    Q_INVOKABLE bool addMenuItem(const QString& label, const QString& command);
    Q_INVOKABLE void addMenuSeparator();
    Q_INVOKABLE void removeMenuItem(int index);
    Q_INVOKABLE void moveMenuItem(int index, int delta);
    /// Izmijeni postojeću stavku (naziv i komandu) bez brisanja i ponovnog dodavanja.
    Q_INVOKABLE bool updateMenuItem(int index, const QString& label, const QString& command);
    /// 0 = jednostavan meni, 1 = kategorije programa na vrhu (Openbox), 2 = podmeni „Programi“
    Q_PROPERTY(int menuStyle READ menuStyle WRITE setMenuStyle NOTIFY changed)
    int menuStyle() const;
    void setMenuStyle(int style);
    Q_INVOKABLE void customizeMenu();          // kopira podrazumijevane stavke da se mogu mijenjati
    Q_INVOKABLE void resetMenu();              // vraća podrazumijevano
    QStringList menuEntries() const { return m_menuItems; }
    QString shotDir() const { return m_shotDir; }
    void setShotDir(const QString& v) { set(m_shotDir, v); }
    int shotDelay() const { return m_shotDelay; }
    void setShotDelay(int v) { set(m_shotDelay, qBound(0, v, 60)); }
    bool shotCopy() const { return m_shotCopy; }
    void setShotCopy(bool v) { set(m_shotCopy, v); }
    bool shotNotify() const { return m_shotNotify; }
    void setShotNotify(bool v) { set(m_shotNotify, v); }
    int shotFps() const { return m_shotFps; }
    void setShotFps(int v) { set(m_shotFps, qBound(5, v, 60)); }
    bool notifyEnabled() const { return m_notifyEnabled; }
    void setNotifyEnabled(bool v) { set(m_notifyEnabled, v); }
    QString notifyPosition() const { return m_notifyPosition; }
    void setNotifyPosition(const QString& v);
    int notifyTimeout() const { return m_notifyTimeout; }
    void setNotifyTimeout(int v) { set(m_notifyTimeout, qBound(0, v, 120)); }
    int notifyMax() const { return m_notifyMax; }
    void setNotifyMax(int v) { set(m_notifyMax, qBound(1, v, 10)); }
    bool notifyDnd() const { return m_notifyDnd; }
    void setNotifyDnd(bool v) { set(m_notifyDnd, v); }
    QString weatherSource() const { return m_wSource; }
    void setWeatherSource(const QString& v) { if (v == u"own" || v == u"wavepanel") set(m_wSource, v); }
    QString weatherCity() const { return m_wCity; }
    /// novi grad: stare koordinate (ručno upisane) više ne važe
    void setWeatherCity(const QString& v) { if (v.trimmed() != m_wCity) { m_wLat = m_wLon = QVariant(); set(m_wCity, v.trimmed()); } }
    QString weatherUnits() const { return m_wUnits; }
    void setWeatherUnits(const QString& v) { if (v == u"c" || v == u"f") set(m_wUnits, v); }
    bool weatherRunner() const { return m_wRunner; }
    void setWeatherRunner(bool v) { set(m_wRunner, v); }
    bool widgetClock() const { return m_wgClock; }
    void setWidgetClock(bool v) { set(m_wgClock, v); }
    bool widgetWeather() const { return m_wgWeather; }
    void setWidgetWeather(bool v) { set(m_wgWeather, v); }
    QString widgetPosition() const { return m_wgPos; }
    QStringList widgetOrder() const { return m_wgOrder; }
    QString widgetLayout() const { return m_wgLayout; }
    void setWidgetLayout(const QString& v) { set(m_wgLayout, v == QLatin1String("free") ? v : QStringLiteral("column")); }
    /// Koliko widgeta je ručno postavljeno (widget-positions.json pored appearance.toml)
    Q_INVOKABLE int movedWidgetCount() const;
    /// Zaboravi ručne položaje: widgeti se opet poređaju od ugla (radna površina to vidi odmah)
    Q_INVOKABLE void resetWidgetPositions();
    // svetski sat
    bool widgetWorld() const { return m_wgWorld; }
    void setWidgetWorld(bool v) { set(m_wgWorld, v); }
    QStringList worldZones() const { return m_worldZones; }
    Q_INVOKABLE bool addWorldZone(const QString& zone);       // nepoznata zona ili duplikat: false; najviše 8
    Q_INVOKABLE void removeWorldZone(const QString& zone);
    Q_INVOKABLE void moveWorldZone(const QString& zone, int delta);
    Q_INVOKABLE static QVariantList worldCityChoices();       // {zone, name, label}
    Q_INVOKABLE static QString worldCityName(const QString& zone);
    Q_INVOKABLE static QString worldTimeNow(const QString& zone);   // "13:55 (UTC+0)" ili prazno
    // smene
    bool widgetShifts() const { return m_wgShifts; }
    void setWidgetShifts(bool v) { set(m_wgShifts, v); }
    QString shiftPattern() const { return m_shiftPattern; }
    void setShiftPattern(const QString& v) { set(m_shiftPattern, v.trimmed()); }
    QString shiftPatternText() const;
    void setShiftPatternText(const QString& v);
    static QString shiftPatternExample();
    QString shiftStart() const { return m_shiftStart; }
    void setShiftStart(const QString& v) { set(m_shiftStart, v.trimmed()); }
    /// Pregled od danas: {day, num, token, name, color, today}; prazno ako raspored ili datum ne valjaju
    Q_INVOKABLE static QVariantList shiftPreview(const QString& pattern, const QString& start, int count);
    Q_INVOKABLE static bool shiftDateValid(const QString& start);
    QStringList shiftCycle() const;
    int shiftTodayIndex() const;
    QString shiftPresetId() const;
    QVariantMap shiftTimes() const;
    QVariantList shiftOverrides() const;
    Q_INVOKABLE static QVariantList shiftKinds();             // {token, name, color, work}
    Q_INVOKABLE static QVariantList shiftPresets();           // {id, name, pattern, note}
    Q_INVOKABLE void applyShiftPreset(const QString& id);      // raspored; nedeljni počinju ovog ponedeljka
    Q_INVOKABLE void setCycleDay(int index, const QString& token);
    Q_INVOKABLE void addCycleDay(const QString& token);
    Q_INVOKABLE void removeCycleDay(int index);
    Q_INVOKABLE void setShiftTodayIndex(int index);            // „danas je ovaj dan ciklusa“ → početni datum
    Q_INVOKABLE bool setShiftTime(const QString& token, const QString& text);   // "07-19"; loše = false
    /// Kalendar od ponedeljka ove nedelje: weeks × 7 dana (v. shifts::dayInfo)
    Q_INVOKABLE QVariantList shiftCalendar(int weeks) const;
    /// Promena jednog dana; "" ili ista oznaka kao po rasporedu = vrati po rasporedu
    Q_INVOKABLE void setShiftOverride(const QString& isoDate, const QString& token);
    Q_INVOKABLE static QString todayIso();
    // čaj
    bool widgetTea() const { return m_wgTea; }
    void setWidgetTea(bool v) { set(m_wgTea, v); }
    QVariantList teaPresets() const;
    Q_INVOKABLE void setTeaPreset(int i, const QString& name, int minutes);
    Q_INVOKABLE void addTeaPreset();
    Q_INVOKABLE void removeTeaPreset(int i);
    // citat dana
    bool widgetQuote() const { return m_wgQuote; }
    void setWidgetQuote(bool v) { set(m_wgQuote, v); }
    QString quoteTitle() const { return m_quoteTitle; }
    void setQuoteTitle(const QString& v) { set(m_quoteTitle, v.trimmed().isEmpty() ? QStringLiteral("Quote of the day") : v.trimmed()); }
    QString quoteSource() const { return m_quoteSource; }
    void setQuoteSource(const QString& v) { set(m_quoteSource, v == QLatin1String("file") ? v : QStringLiteral("builtin")); }
    Q_INVOKABLE static QString quotesFilePath();
    Q_INVOKABLE static int quotesFileCount();
    /// Napravi fajl (sa uputstvom) ako ga nema i otvori ga u editoru (xdg-open)
    Q_INVOKABLE bool openQuotesFile();
    bool widgetNote() const { return m_wgNote; }
    void setWidgetNote(bool v) { set(m_wgNote, v); }
    QString noteColor() const { return m_noteColor; }
    void setNoteColor(const QString& v) {
        static const QStringList ok{"yellow", "green", "blue", "pink", "theme"};
        set(m_noteColor, ok.contains(v) ? v : QStringLiteral("yellow"));
    }
    bool widgetTodo() const { return m_wgTodo; }
    void setWidgetTodo(bool v) { set(m_wgTodo, v); }
    bool todoShowDone() const { return m_todoShowDone; }
    void setTodoShowDone(bool v) { set(m_todoShowDone, v); }
    /// Pomeri widget za `delta` mesta u koloni (-1 gore, +1 dole)
    Q_INVOKABLE void moveWidget(const QString& name, int delta);
    bool widgetSystem() const { return m_wgSystem; }
    void setWidgetSystem(bool v) { set(m_wgSystem, v); }
    bool widgetPomodoro() const { return m_wgPomo; }
    void setWidgetPomodoro(bool v) { set(m_wgPomo, v); }
    int pomodoroWork() const { return m_pomoWork; }
    void setPomodoroWork(int v) { set(m_pomoWork, std::clamp(v, 1, 180)); }
    int pomodoroBreak() const { return m_pomoBreak; }
    void setPomodoroBreak(int v) { set(m_pomoBreak, std::clamp(v, 1, 180)); }
    int pomodoroLongBreak() const { return m_pomoLong; }
    void setPomodoroLongBreak(int v) { set(m_pomoLong, std::clamp(v, 1, 180)); }
    int pomodoroRounds() const { return m_pomoRounds; }
    void setPomodoroRounds(int v) { set(m_pomoRounds, std::clamp(v, 1, 12)); }
    bool widgetCountdown() const { return m_wgCount; }
    void setWidgetCountdown(bool v) { set(m_wgCount, v); }
    QString countdownLabel() const { return m_countLabel; }
    void setCountdownLabel(const QString& v) { set(m_countLabel, v); }
    QString countdownTo() const { return m_countTo; }
    void setCountdownTo(const QString& v) { set(m_countTo, v.trimmed()); }
    /// Isti formati kao widget: "2026-12-31 18:00", "2026-12-31", "31.12.2026. 18:00"; prazno = nevažeće
    Q_INVOKABLE static QString countdownPreview(const QString& text);
    void setWidgetPosition(const QString& v);
    QString weatherResult() const { return m_weatherResult; }
    /// Odakle WM uzima lokaciju (iz sačuvanih postavki): `wavewm --weather-info`
    Q_INVOKABLE QString weatherInfo() const;
    /// Probaj: `wavewm --weather` (u pozadini; rezultat u weatherResult)
    Q_INVOKABLE void weatherTest();
    /// Probno obavještenje (wavewm-notify --test, inače notify-send).
    Q_INVOKABLE bool testNotification();
    /// Doda pravilo (false ako nema ni klase ni naslova); redosled je bitan: prvo koje odgovara važi.
    Q_INVOKABLE bool addRule(const QVariantMap& rule);
    Q_INVOKABLE bool updateRule(int index, const QVariantMap& rule);
    Q_INVOKABLE void removeRule(int index);
    Q_INVOKABLE void moveRule(int index, int delta);
    // — autostart —
    QStringList autostartApps() const { return m_autostart; }
    QStringList configAutostart() const { return m_configAutostart; }
    QVariantList installedApps() const { return m_installedApps; }
    /// Dodaj komandu; false ako je prazna ili već postoji (i u config.toml).
    Q_INVOKABLE bool addAutostart(const QString& command);
    Q_INVOKABLE void removeAutostart(int index);

    // — tastatura —
    bool keyboardApply() const { return m_kbApply; }
    void setKeyboardApply(bool v) { set(m_kbApply, v); }
    QStringList keyboardLayouts() const { return m_kbLayouts; }
    QStringList keyboardVariants() const { return m_kbVariants; }
    QString keyboardToggle() const { return m_kbToggle; }
    void setKeyboardToggle(const QString& v) { set(m_kbToggle, v); }
    bool keyboardCapsEscape() const { return m_kbCaps; }
    void setKeyboardCapsEscape(bool v) { set(m_kbCaps, v); }
    QVariantList layoutChoices() const { return m_layoutChoices; }
    QVariantList toggleChoices() const;
    /// Varijante za jedan raspored: [{code, name}], prva je prazna („osnovna“).
    Q_INVOKABLE QVariantList variantChoices(const QString& layout) const;
    Q_INVOKABLE bool addKeyboardLayout(const QString& code);
    Q_INVOKABLE void removeKeyboardLayout(int index);
    Q_INVOKABLE void moveKeyboardLayout(int index, int delta);
    Q_INVOKABLE void setKeyboardVariant(int index, const QString& variant);
    /// Vrijednosti koje WM predaje setxkbmap-u (javno radi testova)
    QString xkbLayouts() const { return m_kbLayouts.join(u','); }
    QString xkbVariants() const;
    QString xkbOptions() const;

    // — prečice —
    /// Efektivne prečice: [{combo, display, action, label, source: "config"|"custom", disabled, overrides}]
    QVariantList shortcuts() const;
    QVariantList builtinActions() const;
    /// Doda ili izmeni prečicu iz postavki. Vraća poruku greške (prazno = uspelo).
    Q_INVOKABLE QString setShortcut(const QString& combo, const QString& action);
    /// Izmena postojećeg reda: menja kombinaciju i/ili akciju (stara kombinacija se uklanja/isključuje).
    Q_INVOKABLE QString replaceShortcut(const QString& oldCombo, const QString& newCombo, const QString& action);
    /// Ukloni prečicu iz postavki (ako je nadjačavala podrazumevanu, ona se vraća).
    Q_INVOKABLE void removeShortcut(const QString& combo);
    /// Isključi prečicu koja dolazi iz config.toml/podrazumevanih.
    Q_INVOKABLE void disableShortcut(const QString& combo);
    Q_INVOKABLE QString comboFromKey(int key, int modifiers) const;
    Q_INVOKABLE QVariantMap actionParts(const QString& action) const;
    Q_INVOKABLE QString displayCombo(const QString& combo) const;

    // — ikonice —
    bool desktopIcons() const { return m_deskIcons; }
    void setDesktopIcons(bool v) { set(m_deskIcons, v); }
    QString desktopMode() const { return m_deskMode; }
    void setDesktopMode(const QString& v) { set(m_deskMode, v); }
    int desktopSize() const { return m_deskSize; }
    void setDesktopSize(int v) { set(m_deskSize, qBound(32, v, 128)); }
    QString desktopFolder() const { return m_deskFolder; }
    void setDesktopFolder(const QString& v) { set(m_deskFolder, v); }

    /// Putanje za config.toml i xkb listu (testovi); ponovo učitava autostart iz configa i liste rasporeda.
    void setExtraPaths(const QString& configToml, const QString& xkbLst);

    QStringList fontFamilies() const { return m_fontFamilies; }
    QStringList cursorThemes() const { return m_cursorThemes; }
    bool dirty() const { return m_dirty; }
    QString status() const { return m_status; }

    /// Tekst appearance.toml za trenutno stanje (javno radi testova).
    QString toToml() const;
    static QStringList foreignSections(const QString& text);

    /// Snimi appearance.toml. Vraća false (i postavlja status) pri grešci.
    Q_INVOKABLE bool save();
    /// Snimi i javi WM-u da ponovo učita postavke.
    Q_INVOKABLE bool apply();
    /// Vrati stanje iz fajla.
    Q_INVOKABLE void revert();
    /// file:///putanja → /putanja (FileDialog vraća URL)
    Q_INVOKABLE QString localPath(const QString& url) const;

signals:
    void changed();
    /// izabran jezik (već razrešen, npr. "sr@latin"): main.cpp odmah prevodi prozor postavki
    void languagePreview(const QString& lang);
    void themesChanged();
    void extrasChanged();
    void statusChanged();
    void weatherResultChanged();

private:
    template <typename T>
    void set(T& field, const T& value) {
        if (field == value) return;
        field = value;
        m_dirty = true;
        emit changed();
    }
    void load();
    void applyWorkspaces(const QVariantMap& sec);
    static QVariantMap normalizeRule(const QVariantMap& in);
    static void setIntQuiet(int& field, double raw, int off, int lo, int hi);
    void loadExtras();
    void loadXkbLists();
    void loadThemes(const QStringList& files);
    void setStatus(const QString& s);
    static QStringList scanCursorThemes();
    static QStringList scanIconThemes();

    QString m_path;
    QStringList m_themeFiles;
    QVariantList m_themes;
    QString m_theme, m_wpPath, m_wpMode = QStringLiteral("fill"), m_font, m_cursor, m_status;
    QString m_wpSource = QStringLiteral("image"), m_wpCategory, m_wpOrder = QStringLiteral("random"),
            m_wpColor = QStringLiteral("#000000"), m_wpPick;
    QStringList m_wpFolders, m_wpFoldersOff;
    int m_wpInterval = 0;
    bool m_wpPerMonitor = false;
    int m_scrBlank = 10, m_scrLock = 0, m_scrSaver = 0;
    QString m_scrSaverCmd;
    bool m_scrInhibitFs = true, m_scrBlankOnLock = false;
    double m_fontSize = 0.0, m_speed = 0.0;
    int m_cursorSize = 0;
    bool m_mouseApply = false, m_natural = false, m_left = false, m_tap = true, m_dirty = false;
    QStringList m_fontFamilies, m_cursorThemes, m_iconThemes;
    bool m_fontRender = false, m_fontAa = true;
    QString m_fontHinting = QStringLiteral("slight"), m_fontSubpixel = QStringLiteral("rgb"),
            m_fontLcd = QStringLiteral("default"), m_iconTheme;
    int m_fontDpi = 0;
    QStringList m_wsNames;
    int m_titlebarH = 0, m_borderW = -1;
    QString m_qtTheme;
    bool m_swPreviews = true, m_swAll = false, m_swGroup = false, m_animations = true, m_osd = true, m_focusStealing = true, m_argbFrames = true;
    bool m_qtSync = true;
    QStringList m_foreign;
    bool m_xsettings = true;
    bool m_focusFollows = false, m_clickFocus = true, m_snapDrag = true, m_rootMenu = true;

    QString m_configPath, m_xkbLst;
    QStringList m_autostart, m_configAutostart;
    QVariantList m_rules;
    QStringList m_menuItems;
    QVariantList m_installedApps;
    QList<DesktopEntry> m_entries;
    QMap<QString, QString> m_appChoice, m_appLoaded;   // vrsta → ID programa (izabrano / kako je u fajlovima)
    QString m_cfgTerminal;                             // [apps] terminal
    bool m_polkitAgent = true;                         // [polkit] enabled
    void loadDefaultApps();
    bool saveDefaultApps();
    bool m_kbApply = false, m_kbCaps = false;
    QStringList m_kbLayouts = {QStringLiteral("us")}, m_kbVariants = {QString()};
    QString m_kbToggle;
    QMap<QString, QString> m_shortcuts;          // kanonska kombinacija → akcija ("none" = isključeno)
    QMap<QString, QString> m_cfgKeybinds;        // [keybinds] iz config.toml
    bool m_cfgHasKeybinds = false;
    QMap<QString, QString> baseKeybinds() const;
    QStringList m_kbExtra;                       // XKB opcije koje UI ne poznaje; čuvaju se netaknute
    QVariantList m_layoutChoices;
    QMap<QString, QVariantList> m_variantChoices;   // raspored → [{code, name}]
    bool m_deskIcons = false;
    QString m_deskMode = QStringLiteral("grid"), m_deskFolder;
    int m_deskSize = 64;
    QString m_shotDir;
    int m_shotDelay = 0, m_shotFps = 30;
    bool m_shotCopy = false, m_shotNotify = true;
    bool m_notifyEnabled = true, m_notifyDnd = false;
    QString m_notifyPosition = QStringLiteral("bottom-right");
    int m_notifyTimeout = 6, m_notifyMax = 5;
    QString m_wSource = QStringLiteral("wavepanel"), m_wCity, m_wUnits = QStringLiteral("c");
    QVariant m_wLat, m_wLon;
    bool m_wRunner = true, m_wgClock = false, m_wgWeather = false;
    bool m_wgSystem = false, m_wgPomo = false, m_wgCount = false;
    int m_pomoWork = 25, m_pomoBreak = 5, m_pomoLong = 15, m_pomoRounds = 4;
    QString m_countLabel, m_countTo;
    QStringList m_wgOrder;
    QString m_wgLayout = QStringLiteral("column");
    bool m_wgNote = false, m_wgTodo = false, m_todoShowDone = true;
    bool m_wgWorld = false, m_wgShifts = false, m_wgTea = false, m_wgQuote = false;
    QStringList m_worldZones, m_teaList;
    QStringList m_shiftTimesList, m_shiftOverridesList;
    QString m_language = QStringLiteral("auto");
    QString m_shiftPattern, m_shiftStart, m_quoteTitle = QStringLiteral("Quote of the day"), m_quoteSource = QStringLiteral("builtin");
    QString m_noteColor = QStringLiteral("yellow");
    QString m_wgPos = QStringLiteral("top-right");
    QString m_weatherResult;
};
