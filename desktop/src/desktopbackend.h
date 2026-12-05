// desktop/src/desktopbackend.h — logika programa s ikonicama na radnoj površini.
#pragma once

#include <QDate>
#include <QDateTime>
#include <QFileInfo>
#include <QMap>
#include <QObject>
#include <QRect>
#include <QSet>
#include <QSize>
#include <QStringList>
#include <QTimer>
#include <QRegion>
#include <QVariantList>
#include <QVariantMap>

class QFileSystemWatcher;
class SystemStats;
class Pomodoro;
class NoteStore;
class TodoList;
class TeaTimer;
class RootBackdrop;
class QScreen;
class QQuickWindow;

class DesktopBackend : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantList items READ items NOTIFY itemsChanged)
    Q_PROPERTY(QVariantList screens READ screens NOTIFY screensChanged)
    // pozadina = slika koju je WM postavio na root (_XROOTPMAP_ID), isečena po ekranu (v. rootbackdrop.h)
    Q_PROPERTY(bool hasWallpaper READ hasWallpaper NOTIFY wallpaperChanged)
    Q_PROPERTY(int wallpaperSerial READ wallpaperSerial NOTIFY wallpaperChanged)
    // WaveWM pozadina je zadata u postavkama, ali je WM još nije postavio (prve 3 s): radna površina tada čeka
    // skrivena, umesto da ikonice na trenutak stoje na praznoj pozadini
    Q_PROPERTY(bool waitingForWallpaper READ waitingForWallpaper NOTIFY wallpaperChanged)
    Q_PROPERTY(int iconSize READ iconSize NOTIFY configChanged)
    Q_PROPERTY(int cellWidth READ cellWidth NOTIFY configChanged)
    Q_PROPERTY(int cellHeight READ cellHeight NOTIFY configChanged)
    Q_PROPERTY(bool locked READ locked NOTIFY configChanged)
    Q_PROPERTY(bool dragging READ dragging WRITE setDragging NOTIFY draggingChanged)
    Q_PROPERTY(QStringList selection READ selection NOTIFY selectionChanged)
    // — widgeti ([widgets] u appearance.toml) —
    Q_PROPERTY(bool iconsShown READ iconsShown NOTIFY configChanged)
    Q_PROPERTY(bool clockWidget READ clockWidget NOTIFY configChanged)
    Q_PROPERTY(bool weatherWidget READ weatherWidget NOTIFY configChanged)
    Q_PROPERTY(QString widgetCorner READ widgetCorner NOTIFY configChanged)
    Q_PROPERTY(QStringList widgetOrder READ widgetOrder NOTIFY configChanged)   // svi widgeti, odozgo nadole
    Q_PROPERTY(QString widgetLayout READ widgetLayout NOTIFY configChanged)     // "column" | "free"
    Q_PROPERTY(QVariantMap widgetPositions READ widgetPositions NOTIFY widgetPositionsChanged)   // ime → {x, y}
    Q_PROPERTY(bool systemWidget READ systemWidget NOTIFY configChanged)
    Q_PROPERTY(bool pomodoroWidget READ pomodoroWidget NOTIFY configChanged)
    Q_PROPERTY(bool countdownWidget READ countdownWidget NOTIFY configChanged)
    Q_PROPERTY(QString countdownLabel READ countdownLabel NOTIFY configChanged)
    Q_PROPERTY(double countdownTarget READ countdownTarget NOTIFY configChanged)   // ms; 0 = nije zadato
    Q_PROPERTY(QVariantMap stats READ stats NOTIFY statsChanged)
    Q_PROPERTY(QObject* pomodoro READ pomodoroObject CONSTANT)
    Q_PROPERTY(bool noteWidget READ noteWidget NOTIFY configChanged)
    Q_PROPERTY(QString noteColor READ noteColor NOTIFY configChanged)     // yellow|green|blue|pink|theme
    Q_PROPERTY(bool todoWidget READ todoWidget NOTIFY configChanged)
    Q_PROPERTY(bool todoShowDone READ todoShowDone NOTIFY configChanged)
    Q_PROPERTY(QObject* note READ noteObject CONSTANT)
    Q_PROPERTY(QObject* todo READ todoObject CONSTANT)
    Q_PROPERTY(bool worldWidget READ worldWidget NOTIFY configChanged)
    Q_PROPERTY(QStringList worldZones READ worldZones NOTIFY configChanged)
    Q_PROPERTY(bool shiftsWidget READ shiftsWidget NOTIFY configChanged)
    Q_PROPERTY(bool shiftsSet READ shiftsSet NOTIFY configChanged)        // raspored i početni datum su ispravni
    Q_PROPERTY(bool teaWidget READ teaWidget NOTIFY configChanged)
    Q_PROPERTY(QVariantList teaPresets READ teaPresets NOTIFY configChanged)   // {name, minutes}
    Q_PROPERTY(QObject* tea READ teaObject CONSTANT)
    Q_PROPERTY(bool quoteWidget READ quoteWidget NOTIFY configChanged)
    Q_PROPERTY(QString quoteTitle READ quoteTitle NOTIFY configChanged)
    Q_PROPERTY(QVariantMap colors READ colors NOTIFY configChanged)
    Q_PROPERTY(QVariantMap weather READ weather NOTIFY weatherChanged)

public:
    struct Item {
        QString id;          // ime fajla u folderu — ključ za sačuvani položaj
        QString path;        // apsolutna putanja fajla
        QString name;
        QString icon;        // ime iz teme ili apsolutna putanja
        QString program;     // šta se pokreće na dupli klik
        QStringList args;
        bool dir = false;
        bool untrusted = false;  // .desktop bez dozvole za izvršavanje: ne pokreće se dok je korisnik ne da
        QPoint pos;          // u odnosu na radnu površinu primarnog ekrana
    };

    /// Putanje su parametri radi testova; prazno = podrazumijevano.
    explicit DesktopBackend(QString appearancePath = {}, QString positionsPath = {}, QObject* parent = nullptr);

    QVariantList items() const;
    QVariantList screens() const { return m_screens; }
    bool hasWallpaper() const;
    int wallpaperSerial() const;
    const RootBackdrop* backdrop() const { return m_backdrop; }
    RootBackdrop* backdrop() { return m_backdrop; }
    int iconSize() const { return m_size; }
    int cellWidth() const { return qMax(96, m_size + 36); }
    int cellHeight() const { return m_size + 46; }
    bool locked() const { return m_mode != QLatin1String("free"); }
    bool dragging() const { return m_dragging; }
    void setDragging(bool v);

    bool enabled() const { return m_enabled; }
    bool iconsShown() const { return m_iconsOn; }
    bool clockWidget() const { return m_clock; }
    bool weatherWidget() const { return m_weatherOn; }
    QString widgetCorner() const { return m_corner; }
    bool systemWidget() const { return m_sysOn; }
    bool pomodoroWidget() const { return m_pomoOn; }
    bool countdownWidget() const { return m_countOn; }
    bool noteWidget() const { return m_noteOn; }
    QString noteColor() const { return m_noteColor; }
    bool todoWidget() const { return m_todoOn; }
    bool todoShowDone() const { return m_todoShowDone; }
    QObject* noteObject() const;
    QObject* todoObject() const;
    NoteStore* noteStore() const { return m_note; }
    bool worldWidget() const { return m_worldOn; }
    QStringList worldZones() const { return m_worldZones; }
    /// Vreme u izabranim zonama sada (za widget; v. worldclock::times)
    Q_INVOKABLE QVariantList worldTimes() const;
    bool shiftsWidget() const { return m_shiftsOn; }
    bool shiftsSet() const { return !m_shiftPattern.isEmpty() && m_shiftStart.isValid(); }
    /// Smene od danas za `count` dana: {date ("pon 27."), day, num, token, name, color, time, today, off, override}
    Q_INVOKABLE QVariantList shiftDays(int count) const;
    bool teaWidget() const { return m_teaOn; }
    QVariantList teaPresets() const;     // nazivi prevedeni (podrazumevani su engleski)
    QObject* teaObject() const;
    TeaTimer* teaTimer() const { return m_tea; }
    bool quoteWidget() const { return m_quoteOn; }
    QString quoteTitle() const;          // prevedeno ako je podrazumevani naziv
    /// Citat za danas (+ offset klikova „sledeći“): {text, author, index, count}
    Q_INVOKABLE QVariantMap quoteOfDay(int offset) const;
    /// "Zeleni:3" → {name, minutes}; loši unosi se preskaču, najviše 6
    static QVariantList parseTeaPresets(const QStringList& list);
    static QStringList defaultTeaPresets();
    TodoList* todoList() const { return m_todo; }
    QString countdownLabel() const { return m_countLabel; }
    QStringList widgetOrder() const { return m_widgetOrder; }
    QString widgetLayout() const { return m_widgetLayout; }
    QVariantMap widgetPositions() const { return m_widgetPos; }
    /// Slobodan raspored: widget je prevučen (koordinate unutar radne površine); pamti se u widget-positions.json
    Q_INVOKABLE void setWidgetPosition(const QString& name, int x, int y);
    Q_INVOKABLE void resetWidgetPositions();
    QString widgetPositionsPath() const;
    double countdownTarget() const { return m_countTarget.isValid() ? double(m_countTarget.toMSecsSinceEpoch()) : 0; }
    QVariantMap stats() const;
    Pomodoro* pomodoro() const { return m_pomodoro; }
    QObject* pomodoroObject() const;
    /// Boje teme (bg, bgAlt, fg, dim, accent, border) za widgete
    QVariantMap colors() const { return m_colors; }
    /// Keš vremena (`~/.cache/wavewm/weather.json`, piše ga WM); + "age" u sekundama
    QVariantMap weather() const { return m_weather; }
    static QVariantMap parseWeather(const QByteArray& json, qint64 now);
    /// Putanje za testove
    void setWeatherPath(const QString& p);
    void setThemeFiles(const QStringList& files) { m_themeFiles = files; loadColors(); }
    /// Pravougaonici widgeta (u koordinatama radne površine) — ulaze u masku prozora
    Q_INVOKABLE void setWidgetRects(const QVariantList& rects);
    /// Klik na widget vremena: WM preuzme odmah (`wavewm --weather`)
    Q_INVOKABLE void refreshWeather();
    QRegion widgetRegion() const;
    QString mode() const { return m_mode; }
    QString folder() const { return m_folder; }
    const QList<Item>& itemList() const { return m_items; }

    /// Radna površina primarnog ekrana (bez panela); ikonice se raspoređuju u nju.
    void setArea(QSize area);
    QSize area() const { return m_area; }

    /// Ponovo pročitaj appearance.toml i folder, pa složi ikonice.
    void reload();

    Q_INVOKABLE void activate(const QString& id);

    // — izbor (klik = jedna ikonica, Ctrl+klik = dodaj/ukloni, klik na prazno = ništa) —
    QStringList selection() const { return m_selection; }
    Q_INVOKABLE void select(const QString& id, bool toggle);
    Q_INVOKABLE void selectAll();
    Q_INVOKABLE void clearSelection();
    /// Enter: otvori sve izabrane; Delete: sve izabrane u smeće.
    Q_INVOKABLE void activateSelection();
    Q_INVOKABLE void trashSelection();

    /// Preimenuj (F2). Fajl/folder dobija novo ime; pokretač (.desktop) mijenja `Name=` u sebi.
    /// Vraća prazan string ako je uspjelo, inače poruku za korisnika.
    Q_INVOKABLE QString rename(const QString& id, const QString& newName);
    /// Tekst koji se nudi u polju za preimenovanje (ime bez ekstenzije se označava u QML-u).
    Q_INVOKABLE QString editableName(const QString& id) const;
    /// Podaci za prozor „Svojstva“ (ime, vrsta, lokacija, veličina, datumi, dozvole…).
    Q_INVOKABLE QVariantMap properties(const QString& id) const;
    /// Dozvola za pokretanje (izvršni bit vlasnika); za .desktop pokretače to je i „povjerenje“.
    Q_INVOKABLE bool setExecutable(const QString& id, bool on);
    /// Komanda drugog procesa (`wavewm-desktop --rename/--properties ID`, iz menija desnog klika).
    void handleCommand(const QString& cmd, const QString& id);
    /// Pokreće wavewm-menu (meni desnog klika)
    Q_INVOKABLE void openMenu();
    /// Zatvori otvoreni meni (klik bilo gdje na radnoj površini).
    Q_INVOKABLE void closeMenu();
    /// Meni desnog klika na ikonicu (pokreće `wavewm-menu --entry …`).
    Q_INVOKABLE void openItemMenu(const QString& id);
    /// Stavke tog menija kao "Naziv|komanda" ("-" = separator); prazno ako ikonice nema.
    /// Ako je ikonica dio izbora od više stavki, meni važi za sve izabrane.
    QStringList itemMenuEntries(const QString& id) const;
    /// Samo u slobodnom modu: zapamti novi položaj (zaključane ikonice se ne pomjeraju).
    Q_INVOKABLE void moveItem(const QString& id, int x, int y);
    /// Pripremi prozor: tip prozora „desktop“ i, bez pozadine, maska samo preko ikonica.
    Q_INVOKABLE void prepareWindow(QQuickWindow* w);
    /// `backdropShown`: pozadina je učitana i prikazana u prozoru (tek tada prozor pokriva ceo ekran)
    bool waitingForWallpaper() const;
    Q_INVOKABLE void updateMask(QQuickWindow* w, bool primary, bool backdropShown);
    /// Dio radne površine koji polje za preimenovanje zauzima van ćelije (da ga maska ne odsiječe);
    /// prazno (0 širina) = nema polja.
    Q_INVOKABLE void setEditRect(int x, int y, int w, int h);

signals:
    void itemsChanged();
    void screensChanged();
    void configChanged();
    void draggingChanged();
    void selectionChanged();
    /// Meni je tražio preimenovanje / svojstva (QML otvara polje odnosno prozor)
    void renameRequested(const QString& id);
    void propertiesRequested(const QString& id);
    /// `desktop.icons` je isključeno: program treba da se ugasi
    void disabled();
    void weatherChanged();
    void wallpaperChanged();
    void statsChanged();
    void widgetRectsChanged();
    void widgetPositionsChanged();

private:
    void applyWidgets();
    void notifyUser(const QString& title, const QString& body, const QString& app = {});
    void loadConfig();
    void scanFolder();
    void layout();
    void loadPositions();
    void savePositions() const;
    void updateScreens();
    void rewatch();
    void loadWeather();
    void loadColors();

    QString m_appearancePath, m_positionsPath;
    RootBackdrop* m_backdrop = nullptr;
    QString m_mode = QStringLiteral("grid"), m_folder;
    int m_size = 64;
    bool m_enabled = false;
    bool m_iconsOn = false, m_clock = false, m_weatherOn = false;
    bool m_sysOn = false, m_pomoOn = false, m_countOn = false;
    int m_pomoWork = 25, m_pomoBreak = 5, m_pomoLong = 15, m_pomoRounds = 4;
    QString m_countLabel;
    QStringList m_widgetOrder;
    QString m_widgetLayout = QStringLiteral("column");
    QVariantMap m_widgetPos;
    void loadWidgetPositions();
    QDateTime m_countTarget;
    SystemStats* m_stats = nullptr;
    Pomodoro* m_pomodoro = nullptr;
    NoteStore* m_note = nullptr;
    TodoList* m_todo = nullptr;
    TeaTimer* m_tea = nullptr;
    bool m_worldOn = false, m_shiftsOn = false, m_teaOn = false, m_quoteOn = false;
    QStringList m_worldZones, m_shiftPattern;
    QDate m_shiftStart;
    QMap<QDate, QString> m_shiftOverrides;
    QMap<QString, QString> m_shiftTimes;
    QVariantList m_teaPresets;
    QString m_quoteTitle, m_quoteSource, m_quoteFile;
    bool m_noteOn = false, m_todoOn = false, m_todoShowDone = true;
    QString m_noteColor = QStringLiteral("yellow");
    QString m_corner = QStringLiteral("top-right");
    QString m_themeName;
    bool m_wallpaperExpected = false;
    bool m_startupGrace = true;      // prve sekunde posle pokretanja (v. waitingForWallpaper)
    QStringList m_themeFiles;
    QVariantMap m_colors, m_weather;
    QString m_weatherPath;
    QFileSystemWatcher* m_weatherWatcher = nullptr;
    QList<QRect> m_widgetRects;
    bool m_dragging = false;
    QSize m_area{1280, 720};
    QRect m_areaRect;                       // položaj radne površine unutar primarnog ekrana
    QList<Item> m_items;
    QStringList m_selection;
    QRect m_editRect;
    const Item* find(const QString& id) const;
    QMap<QString, QPoint> m_saved;          // slobodne pozicije (id → tačka)
    QVariantList m_screens;
    QFileSystemWatcher* m_watcher = nullptr;
    QTimer m_debounce;
    bool m_useScreens = true;
    QSet<QScreen*> m_watchedScreens;
};
