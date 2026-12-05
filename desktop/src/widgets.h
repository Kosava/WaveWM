// desktop/src/widgets.h — widgeti radne površine, prvi talas: sistem (CPU/RAM/temperatura), Pomodoro, odbrojavanje.
//
// Logika je ovde, bez QML-a, da bi se testirala: čitanje /proc i /sys ide iz zadatog korena (testovi podmeću
// lažne fajlove), a Pomodoro dobija sat spolja.
#pragma once

#include <QDate>
#include <QDateTime>
#include <QFileSystemWatcher>
#include <QVariantList>
#include <QObject>
#include <QString>
#include <QTimer>
#include <QVariantMap>
#include <functional>

namespace sysstats {

struct CpuTimes {
    quint64 idle = 0, total = 0;
};
/// Prvi red `/proc/stat` („cpu …“). Prazno/loše: nule.
CpuTimes parseProcStat(const QString& text);
/// Zauzeće procesora u procentima između dva čitanja (0..100; -1 ako nema razlike).
double cpuPercent(const CpuTimes& prev, const CpuTimes& cur);

struct Mem {
    quint64 totalKb = 0, availKb = 0;
    double percent() const { return totalKb ? 100.0 * (totalKb - qMin(availKb, totalKb)) / totalKb : -1; }
};
/// `/proc/meminfo`: MemTotal i MemAvailable (stari kerneli: MemFree + Buffers + Cached).
Mem parseMeminfo(const QString& text);

/// Temperatura procesora u °C iz `<root>/sys/class/hwmon` (coretemp, k10temp, zenpower, cpu_thermal, acpitz…),
/// inače `<root>/sys/class/thermal`; -1 ako je nema. `root` = "" za pravi sistem.
double cpuTemperature(const QString& root = {});

}  // namespace sysstats

/// CPU, RAM i temperatura na svake 2 s (samo dok je widget uključen).
class SystemStats : public QObject {
    Q_OBJECT
public:
    explicit SystemStats(QObject* parent = nullptr, QString root = {});
    void setActive(bool on);
    QVariantMap stats() const { return m_stats; }   // cpu, ram, ramUsedGb, ramTotalGb, temp (-1 = nema)
    void sample();                                  // jedno čitanje (testovi)

signals:
    void changed();

private:
    QString m_root;
    QTimer m_timer;
    sysstats::CpuTimes m_prev;
    QVariantMap m_stats;
};

/// Pomodoro: rad → pauza (svaka N-ta je duga) → rad… Pauza kreće sama posle rada; novi rad pokreće korisnik.
/// Stanje (i koliko je „paradajza“ završeno danas) se čuva u fajlu, pa preživi restart wavewm-desktop-a.
class Pomodoro : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString phase READ phase NOTIFY changed)          // "work" | "break" | "long"
    Q_PROPERTY(bool running READ running NOTIFY changed)
    Q_PROPERTY(int remaining READ remaining NOTIFY changed)      // sekunde
    Q_PROPERTY(int total READ total NOTIFY changed)              // sekunde cele faze
    Q_PROPERTY(int round READ round NOTIFY changed)              // 1..rounds (koji rad je na redu/u toku)
    Q_PROPERTY(int rounds READ rounds NOTIFY changed)
    Q_PROPERTY(int doneToday READ doneToday NOTIFY changed)
public:
    using Clock = std::function<qint64()>;   // ms od epohe
    explicit Pomodoro(QObject* parent = nullptr, QString statePath = {}, Clock clock = {});

    /// Minuti (1..180) i broj radova do duge pauze (1..12).
    void configure(int work, int brk, int longBrk, int rounds);

    QString phase() const { return m_phase; }
    bool running() const { return m_endsAt > 0; }
    int remaining() const;
    int total() const { return phaseSeconds(m_phase); }
    int round() const { return m_round; }
    int rounds() const { return m_rounds; }
    int doneToday() const;

    Q_INVOKABLE void start();     // kreni / nastavi
    Q_INVOKABLE void pause();
    Q_INVOKABLE void toggle() { running() ? pause() : start(); }
    Q_INVOKABLE void skip();      // završi fazu odmah (bez brojanja rada)
    Q_INVOKABLE void reset();     // nazad na početak rada, krug 1
    /// Pozvati često (QML/tajmer): ako je faza istekla, pređi na sledeću.
    void tick();

signals:
    void changed();
    /// Kraj faze: naslov i tekst za obaveštenje
    void finished(const QString& title, const QString& body);

private:
    int phaseSeconds(const QString& p) const;
    void next(bool counted);
    void save() const;
    void load();
    qint64 now() const { return m_clock ? m_clock() : QDateTime::currentMSecsSinceEpoch(); }

    QString m_statePath;
    Clock m_clock;
    QTimer m_timer;
    int m_work = 25, m_break = 5, m_long = 15, m_rounds = 4;
    QString m_phase = QStringLiteral("work");
    qint64 m_endsAt = 0;          // > 0: radi, kraj faze (ms)
    qint64 m_leftMs = -1;         // pauzirano: koliko je ostalo (-1 = cela faza)
    int m_round = 1;
    int m_done = 0;
    QString m_doneDate;           // yyyy-MM-dd za brojač „danas“
};

/// Fajlovi beleške i zadataka: `$XDG_DATA_HOME/wavewm/<ime>` (podrazumevano ~/.local/share/wavewm).
QString widgetDataPath(const QString& name);

/// Sticky beleška: običan tekst u `note.txt` (može se menjati i spolja, u editoru — widget to prati).
/// Upis kasni 600 ms posle kucanja (i odmah pri gašenju), pa disk ne radi na svaki taster.
class NoteStore : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString text READ text WRITE setText NOTIFY textChanged)
public:
    explicit NoteStore(QObject* parent = nullptr, QString path = {});
    ~NoteStore() override;
    QString text() const { return m_text; }
    void setText(const QString& t);
    Q_INVOKABLE void flush();          // upiši odmah (ako ima izmena)
    QString path() const { return m_path; }
    void reloadFromDisk();             // spoljna izmena fajla (testovi je zovu direktno)

signals:
    void textChanged();

private:
    void watch();
    QString m_path, m_text;
    QTimer m_save;
    QFileSystemWatcher m_watcher;
    bool m_dirty = false;
};

/// To-Do lista: `todo.json` ({"items":[{"text":…, "done":…}]}). Otvoreni zadaci idu prvi (redom dodavanja),
/// završeni ispod njih. `id` je redni broj u fajlu i važi do sledeće izmene liste.
class TodoList : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantList items READ items NOTIFY changed)   // {id, text, done}
    Q_PROPERTY(int openCount READ openCount NOTIFY changed)
    Q_PROPERTY(int doneCount READ doneCount NOTIFY changed)
public:
    explicit TodoList(QObject* parent = nullptr, QString path = {});
    QVariantList items() const;
    int openCount() const;
    int doneCount() const { return int(m_items.size()) - openCount(); }

    Q_INVOKABLE bool add(const QString& text);              // prazno/samo razmaci: ništa
    Q_INVOKABLE void toggle(int id);
    Q_INVOKABLE void remove(int id);
    Q_INVOKABLE void edit(int id, const QString& text);     // prazno = ukloni
    Q_INVOKABLE void move(int id, int delta);               // među otvorenim zadacima
    Q_INVOKABLE void clearDone();
    QString path() const { return m_path; }
    void reloadFromDisk();

signals:
    void changed();

private:
    struct Item { QString text; bool done = false; };
    void save();
    void watch();
    QString m_path;
    QList<Item> m_items;
    QFileSystemWatcher m_watcher;
};

namespace worldclock {
/// Za svaku zonu: name, zone, time ("HH:mm"), day (-1/0/+1 u odnosu na lokalni dan), offset ("UTC+9", "UTC−3:30"),
/// diff (razlika u satima prema lokalnom vremenu, npr. "+8 h", "−6 h"), night (22–6 h). Nepoznata zona se preskače.
QVariantList times(const QStringList& zones, const QDateTime& nowUtc);
}

/// Tajmer za čaj: jedno odbrojavanje, obaveštenje i zvuk na kraju. Kraj se čuva u fajlu (preživi restart).
class TeaTimer : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool running READ running NOTIFY changed)
    Q_PROPERTY(int remaining READ remaining NOTIFY changed)   // sekunde
    Q_PROPERTY(int total READ total NOTIFY changed)
    Q_PROPERTY(QString name READ name NOTIFY changed)
public:
    using Clock = std::function<qint64()>;
    explicit TeaTimer(QObject* parent = nullptr, QString statePath = {}, Clock clock = {});
    bool running() const { return m_endsAt > 0; }
    int remaining() const;
    int total() const { return m_total; }
    QString name() const { return m_name; }
    Q_INVOKABLE void start(const QString& name, int seconds);
    Q_INVOKABLE void cancel();
    void tick();

signals:
    void changed();
    void finished(const QString& title, const QString& body);

private:
    void save() const;
    qint64 now() const { return m_clock ? m_clock() : QDateTime::currentMSecsSinceEpoch(); }
    QString m_statePath;
    Clock m_clock;
    QTimer m_timer;
    QString m_name;
    int m_total = 0;
    qint64 m_endsAt = 0;
};

namespace quotes {
/// Ugrađeni citati i narodne poslovice ("tekst — autor").
QStringList builtin();
/// Fajl korisnika: red = citat (ili reč dana); prazni redovi i redovi sa # se preskaču.
QStringList parse(const QString& text);
/// Citat za dan (isti ceo dan, sutra sledeći); `offset` = koliko puta je kliknuto „sledeći“.
/// Vraća {text, author}; autor je deo posle poslednjeg " — " (ili " - ").
QVariantMap pick(const QStringList& list, const QDate& day, int offset = 0);
}

namespace countdown {
/// "2026-12-31 18:00", "2026-12-31T18:00", "2026-12-31" (ponoć) ili "31.12.2026. 18:00" → lokalno vreme; nevažeće = null.
QDateTime parseTarget(const QString& text);
}
