#include "widgets.h"

#include "../../common/i18n.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QRegularExpression>
#include <QSaveFile>
#include <QStandardPaths>
#include <QTimeZone>
#include <algorithm>

namespace {
QString readAll(const QString& path) {
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) return {};
    return QString::fromUtf8(f.readAll());
}
}  // namespace

// ── sistem ───────────────────────────────────────────────────────────────────

namespace sysstats {

CpuTimes parseProcStat(const QString& text) {
    CpuTimes t;
    const QString first = text.section(u'\n', 0, 0);
    if (!first.startsWith(QLatin1String("cpu "))) return t;
    const QStringList f = first.split(u' ', Qt::SkipEmptyParts);
    // user nice system idle iowait irq softirq steal (guest se već računa u user)
    for (int i = 1; i < f.size() && i <= 8; ++i) {
        const quint64 v = f[i].toULongLong();
        t.total += v;
        if (i == 4 || i == 5) t.idle += v;     // idle + iowait
    }
    return t;
}

double cpuPercent(const CpuTimes& prev, const CpuTimes& cur) {
    if (cur.total <= prev.total) return -1;
    const double dt = double(cur.total - prev.total);
    const double di = cur.idle >= prev.idle ? double(cur.idle - prev.idle) : 0;
    return std::clamp(100.0 * (dt - di) / dt, 0.0, 100.0);
}

Mem parseMeminfo(const QString& text) {
    Mem m;
    quint64 freeKb = 0, buffers = 0, cached = 0;
    bool haveAvail = false;
    for (const QString& line : text.split(u'\n')) {
        const QStringList p = line.split(u' ', Qt::SkipEmptyParts);
        if (p.size() < 2) continue;
        const quint64 v = p[1].toULongLong();
        if (p[0] == u"MemTotal:") m.totalKb = v;
        else if (p[0] == u"MemAvailable:") { m.availKb = v; haveAvail = true; }
        else if (p[0] == u"MemFree:") freeKb = v;
        else if (p[0] == u"Buffers:") buffers = v;
        else if (p[0] == u"Cached:") cached = v;
    }
    if (!haveAvail) m.availKb = freeKb + buffers + cached;
    return m;
}

double cpuTemperature(const QString& root) {
    // hwmon: čip procesora, pa njegov „Package“/„Tctl“/„Tdie“ senzor, inače prvi
    static const QStringList chips = {QStringLiteral("coretemp"), QStringLiteral("k10temp"), QStringLiteral("zenpower"),
                                      QStringLiteral("cpu_thermal"), QStringLiteral("soc_thermal"), QStringLiteral("acpitz")};
    const QDir hw(root + QStringLiteral("/sys/class/hwmon"));
    for (const QString& chip : chips) {
        for (const QString& h : hw.entryList(QDir::Dirs | QDir::NoDotAndDotDot, QDir::Name)) {
            const QString dir = hw.filePath(h);
            if (readAll(dir + QStringLiteral("/name")).trimmed() != chip) continue;
            const QStringList inputs = QDir(dir).entryList({QStringLiteral("temp*_input")}, QDir::Files, QDir::Name);
            QString pick;
            for (const QString& in : inputs) {
                const QString label = readAll(dir + u'/' + QString(in).replace(QLatin1String("_input"), QLatin1String("_label"))).trimmed();
                if (label.startsWith(QLatin1String("Package")) || label == u"Tctl" || label == u"Tdie") { pick = in; break; }
            }
            if (pick.isEmpty() && !inputs.isEmpty()) pick = inputs.first();
            bool ok = false;
            const double v = readAll(dir + u'/' + pick).trimmed().toDouble(&ok);
            if (ok && v > 0) return v / 1000.0;
        }
    }
    // thermal zone: x86_pkg_temp, pa bilo koja zona procesora, pa prva
    const QDir th(root + QStringLiteral("/sys/class/thermal"));
    const QStringList zones = th.entryList({QStringLiteral("thermal_zone*")}, QDir::Dirs, QDir::Name);
    double fallback = -1;
    for (const QString& z : zones) {
        const QString type = readAll(th.filePath(z) + QStringLiteral("/type")).trimmed();
        bool ok = false;
        const double v = readAll(th.filePath(z) + QStringLiteral("/temp")).trimmed().toDouble(&ok) / 1000.0;
        if (!ok || v <= 0) continue;
        if (type == u"x86_pkg_temp" || type.contains(QLatin1String("cpu"))) return v;
        if (fallback < 0) fallback = v;
    }
    return fallback;
}

}  // namespace sysstats

SystemStats::SystemStats(QObject* parent, QString root) : QObject(parent), m_root(std::move(root)) {
    m_timer.setInterval(2000);
    connect(&m_timer, &QTimer::timeout, this, &SystemStats::sample);
}

void SystemStats::setActive(bool on) {
    if (on == m_timer.isActive()) return;
    if (on) {
        m_prev = sysstats::parseProcStat(readAll(m_root + QStringLiteral("/proc/stat")));
        m_timer.start();
        QTimer::singleShot(400, this, &SystemStats::sample);   // prvi prikaz brzo
    } else {
        m_timer.stop();
    }
}

void SystemStats::sample() {
    const auto cur = sysstats::parseProcStat(readAll(m_root + QStringLiteral("/proc/stat")));
    const double cpu = sysstats::cpuPercent(m_prev, cur);
    if (cur.total) m_prev = cur;
    const auto mem = sysstats::parseMeminfo(readAll(m_root + QStringLiteral("/proc/meminfo")));
    QVariantMap s;
    s[QStringLiteral("cpu")] = cpu >= 0 ? cpu : m_stats.value(QStringLiteral("cpu"), 0.0).toDouble();
    s[QStringLiteral("ram")] = mem.percent();
    s[QStringLiteral("ramUsedGb")] = (mem.totalKb - qMin(mem.availKb, mem.totalKb)) / 1048576.0;
    s[QStringLiteral("ramTotalGb")] = mem.totalKb / 1048576.0;
    s[QStringLiteral("temp")] = sysstats::cpuTemperature(m_root);
    m_stats = s;
    emit changed();
}

// ── Pomodoro ─────────────────────────────────────────────────────────────────

Pomodoro::Pomodoro(QObject* parent, QString statePath, Clock clock)
    : QObject(parent), m_statePath(std::move(statePath)), m_clock(std::move(clock)) {
    if (m_statePath.isEmpty()) {
        QString base = qEnvironmentVariable("XDG_STATE_HOME");
        if (base.isEmpty()) base = QDir::homePath() + QStringLiteral("/.local/state");
        m_statePath = base + QStringLiteral("/wavewm/pomodoro.json");
    }
    load();
    m_timer.setInterval(500);
    connect(&m_timer, &QTimer::timeout, this, [this] { tick(); emit changed(); });
    if (running()) m_timer.start();
}

void Pomodoro::configure(int work, int brk, int longBrk, int rounds) {
    m_work = std::clamp(work, 1, 180);
    m_break = std::clamp(brk, 1, 180);
    m_long = std::clamp(longBrk, 1, 180);
    m_rounds = std::clamp(rounds, 1, 12);
    if (m_round > m_rounds) m_round = 1;
    emit changed();
}

int Pomodoro::phaseSeconds(const QString& p) const {
    return 60 * (p == u"break" ? m_break : p == u"long" ? m_long : m_work);
}

int Pomodoro::remaining() const {
    const qint64 ms = running() ? m_endsAt - now() : (m_leftMs >= 0 ? m_leftMs : phaseSeconds(m_phase) * 1000LL);
    return static_cast<int>(std::max<qint64>(0, (ms + 999) / 1000));
}

int Pomodoro::doneToday() const {
    return m_doneDate == QDateTime::fromMSecsSinceEpoch(now()).date().toString(Qt::ISODate) ? m_done : 0;
}

void Pomodoro::start() {
    if (running()) return;
    const qint64 left = m_leftMs >= 0 ? m_leftMs : phaseSeconds(m_phase) * 1000LL;
    m_endsAt = now() + left;
    m_leftMs = -1;
    m_timer.start();
    save();
    emit changed();
}

void Pomodoro::pause() {
    if (!running()) return;
    m_leftMs = std::max<qint64>(0, m_endsAt - now());
    m_endsAt = 0;
    m_timer.stop();
    save();
    emit changed();
}

void Pomodoro::skip() { next(false); }

void Pomodoro::reset() {
    m_phase = QStringLiteral("work");
    m_endsAt = 0;
    m_leftMs = -1;
    m_round = 1;
    m_timer.stop();
    save();
    emit changed();
}

void Pomodoro::tick() {
    if (running() && now() >= m_endsAt) next(true);
}

void Pomodoro::next(bool counted) {
    const QString was = m_phase;
    if (was == u"work") {
        if (counted) {
            const QString today = QDateTime::fromMSecsSinceEpoch(now()).date().toString(Qt::ISODate);
            m_done = (m_doneDate == today ? m_done : 0) + 1;
            m_doneDate = today;
        }
        m_phase = m_round >= m_rounds ? QStringLiteral("long") : QStringLiteral("break");
        // pauza kreće sama
        m_endsAt = now() + phaseSeconds(m_phase) * 1000LL;
        m_leftMs = -1;
        m_timer.start();
        if (counted) {
            const bool lng = m_phase == u"long";
            emit finished(wtr("Pomodoro: break"),
                          wtr("Work session %1 done. %2: %3 min.").arg(m_round)
                              .arg(lng ? wtr("Long break") : wtr("Break")).arg(lng ? m_long : m_break));
        }
    } else {
        m_round = was == u"long" ? 1 : m_round + 1;
        m_phase = QStringLiteral("work");
        // rad čeka korisnika
        m_endsAt = 0;
        m_leftMs = -1;
        m_timer.stop();
        if (counted)
            emit finished(wtr("Pomodoro: back to work"),
                          wtr("The break is over. Click “Start” for work session %1 (%2 min).").arg(m_round).arg(m_work));
    }
    save();
    emit changed();
}

void Pomodoro::save() const {
    QDir().mkpath(QFileInfo(m_statePath).path());
    QJsonObject o{{QStringLiteral("phase"), m_phase}, {QStringLiteral("endsAt"), double(m_endsAt)},
                  {QStringLiteral("left"), double(m_leftMs)}, {QStringLiteral("round"), m_round},
                  {QStringLiteral("done"), m_done}, {QStringLiteral("doneDate"), m_doneDate}};
    QSaveFile f(m_statePath);
    if (f.open(QIODevice::WriteOnly)) { f.write(QJsonDocument(o).toJson(QJsonDocument::Compact)); f.commit(); }
}

void Pomodoro::load() {
    QFile f(m_statePath);
    if (!f.open(QIODevice::ReadOnly)) return;
    const QJsonObject o = QJsonDocument::fromJson(f.readAll()).object();
    const QString ph = o.value(QStringLiteral("phase")).toString();
    if (ph == u"work" || ph == u"break" || ph == u"long") m_phase = ph;
    m_endsAt = static_cast<qint64>(o.value(QStringLiteral("endsAt")).toDouble());
    m_leftMs = static_cast<qint64>(o.value(QStringLiteral("left")).toDouble(-1));
    m_round = std::clamp(o.value(QStringLiteral("round")).toInt(1), 1, 12);
    m_done = std::max(0, o.value(QStringLiteral("done")).toInt());
    m_doneDate = o.value(QStringLiteral("doneDate")).toString();
    if (m_endsAt < 0) m_endsAt = 0;
}

// ── odbrojavanje ─────────────────────────────────────────────────────────────

namespace countdown {

QDateTime parseTarget(const QString& text) {
    const QString t = text.trimmed();
    if (t.isEmpty()) return {};
    for (const char* fmt : {"yyyy-MM-dd HH:mm", "yyyy-MM-ddTHH:mm", "yyyy-MM-dd HH:mm:ss", "yyyy-MM-ddTHH:mm:ss",
                            "d.M.yyyy. HH:mm", "d.M.yyyy HH:mm", "d.M.yyyy.", "d.M.yyyy", "yyyy-MM-dd"}) {
        const QDateTime d = QDateTime::fromString(t, QLatin1String(fmt));
        if (d.isValid()) return d;
    }
    return {};
}

}  // namespace countdown

// ── sticky beleška i To-Do ───────────────────────────────────────────────────

QString widgetDataPath(const QString& name) {
    QString base = qEnvironmentVariable("XDG_DATA_HOME");
    if (base.isEmpty()) base = QDir::homePath() + QStringLiteral("/.local/share");
    return base + QStringLiteral("/wavewm/") + name;
}

namespace {
bool writeAtomically(const QString& path, const QByteArray& data) {
    QDir().mkpath(QFileInfo(path).path());
    QSaveFile f(path);
    if (!f.open(QIODevice::WriteOnly)) return false;
    f.write(data);
    return f.commit();
}
// QSaveFile menja fajl preimenovanjem: watcher tada gubi fajl, pa se prati i folder
void watchPath(QFileSystemWatcher& w, const QString& path) {
    const QString dir = QFileInfo(path).path();
    QDir().mkpath(dir);
    if (!w.directories().contains(dir)) w.addPath(dir);
    if (QFileInfo::exists(path) && !w.files().contains(path)) w.addPath(path);
}
}  // namespace

NoteStore::NoteStore(QObject* parent, QString path)
    : QObject(parent), m_path(path.isEmpty() ? widgetDataPath(QStringLiteral("note.txt")) : std::move(path)) {
    m_text = readAll(m_path);
    m_save.setSingleShot(true);
    m_save.setInterval(600);
    connect(&m_save, &QTimer::timeout, this, &NoteStore::flush);
    connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, &NoteStore::reloadFromDisk);
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, &NoteStore::reloadFromDisk);
    watch();
}

NoteStore::~NoteStore() { flush(); }

void NoteStore::watch() { watchPath(m_watcher, m_path); }

void NoteStore::setText(const QString& t) {
    if (t == m_text) return;
    m_text = t;
    m_dirty = true;
    m_save.start();
    emit textChanged();
}

void NoteStore::flush() {
    m_save.stop();
    if (!m_dirty) return;
    m_dirty = false;
    writeAtomically(m_path, m_text.toUtf8());
    watch();
}

void NoteStore::reloadFromDisk() {
    watch();
    if (m_dirty) return;                  // naše neupisane izmene imaju prednost
    const QString t = readAll(m_path);
    if (t == m_text || !QFileInfo::exists(m_path)) return;
    m_text = t;
    emit textChanged();
}

TodoList::TodoList(QObject* parent, QString path)
    : QObject(parent), m_path(path.isEmpty() ? widgetDataPath(QStringLiteral("todo.json")) : std::move(path)) {
    connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, &TodoList::reloadFromDisk);
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, &TodoList::reloadFromDisk);
    reloadFromDisk();
}

void TodoList::watch() { watchPath(m_watcher, m_path); }

void TodoList::reloadFromDisk() {
    watch();
    QFile f(m_path);
    if (!f.open(QIODevice::ReadOnly)) return;
    QList<Item> next;
    for (const QJsonValue& v : QJsonDocument::fromJson(f.readAll()).object().value(QStringLiteral("items")).toArray()) {
        const QJsonObject o = v.toObject();
        const QString t = o.value(QStringLiteral("text")).toString().trimmed();
        if (!t.isEmpty()) next.append({t, o.value(QStringLiteral("done")).toBool()});
    }
    bool same = next.size() == m_items.size();
    for (int i = 0; same && i < next.size(); ++i)
        same = next[i].text == m_items[i].text && next[i].done == m_items[i].done;
    if (same) return;
    m_items = next;
    emit changed();
}

void TodoList::save() {
    QJsonArray arr;
    for (const Item& it : m_items) arr.append(QJsonObject{{QStringLiteral("text"), it.text}, {QStringLiteral("done"), it.done}});
    writeAtomically(m_path, QJsonDocument(QJsonObject{{QStringLiteral("items"), arr}}).toJson());
    watch();
    emit changed();
}

QVariantList TodoList::items() const {
    QVariantList open, done;
    for (int i = 0; i < m_items.size(); ++i) {
        const QVariantMap m{{QStringLiteral("id"), i}, {QStringLiteral("text"), m_items[i].text},
                            {QStringLiteral("done"), m_items[i].done}};
        (m_items[i].done ? done : open).append(m);
    }
    return open + done;
}

int TodoList::openCount() const {
    return int(std::count_if(m_items.cbegin(), m_items.cend(), [](const Item& it) { return !it.done; }));
}

bool TodoList::add(const QString& text) {
    const QString t = text.simplified();
    if (t.isEmpty()) return false;
    m_items.append({t, false});
    save();
    return true;
}

void TodoList::toggle(int id) {
    if (id < 0 || id >= m_items.size()) return;
    m_items[id].done = !m_items[id].done;
    save();
}

void TodoList::remove(int id) {
    if (id < 0 || id >= m_items.size()) return;
    m_items.removeAt(id);
    save();
}

void TodoList::edit(int id, const QString& text) {
    if (id < 0 || id >= m_items.size()) return;
    const QString t = text.simplified();
    if (t.isEmpty()) { remove(id); return; }
    if (t == m_items[id].text) return;
    m_items[id].text = t;
    save();
}

void TodoList::move(int id, int delta) {
    if (id < 0 || id >= m_items.size() || m_items[id].done || delta == 0) return;
    // sledeći otvoren zadatak u tom smeru (završeni se preskaču)
    int j = id;
    do { j += delta > 0 ? 1 : -1; } while (j >= 0 && j < m_items.size() && m_items[j].done);
    if (j < 0 || j >= m_items.size()) return;
    m_items.swapItemsAt(id, j);
    save();
}

void TodoList::clearDone() {
    const auto before = m_items.size();
    m_items.erase(std::remove_if(m_items.begin(), m_items.end(), [](const Item& it) { return it.done; }), m_items.end());
    if (m_items.size() != before) save();
}

// ── svetski sat ──────────────────────────────────────────────────────────────

#include "../../common/world_cities.h"

namespace worldclock {

namespace {
QString hoursText(int secs, bool withUtc) {
    const QChar sign = secs < 0 ? QChar(0x2212) : u'+';
    const int a = std::abs(secs), h = a / 3600, m = (a % 3600) / 60;
    QString t = (withUtc ? QStringLiteral("UTC") : QString()) + sign + QString::number(h);
    if (m) t += u':' + QString::number(m).rightJustified(2, u'0');
    return t;
}
}  // namespace

QVariantList times(const QStringList& zones, const QDateTime& nowUtc) {
    QVariantList out;
    const QDateTime local = nowUtc.toLocalTime();
    const int localOff = local.offsetFromUtc();
    for (const QString& z : zones) {
        const QTimeZone tz(z.toUtf8());
        if (!tz.isValid()) continue;
        const QDateTime there = nowUtc.toTimeZone(tz);
        const int off = tz.offsetFromUtc(nowUtc);
        const int diff = off - localOff;
        const int hour = there.time().hour();
        out << QVariantMap{
            {QStringLiteral("zone"), z},
            {QStringLiteral("name"), worldcities::displayName(z)},
            {QStringLiteral("time"), there.toString(QStringLiteral("HH:mm"))},
            {QStringLiteral("day"), int(local.date().daysTo(there.date()))},
            {QStringLiteral("offset"), off == 0 ? QStringLiteral("UTC") : hoursText(off, true)},
            {QStringLiteral("diff"), diff == 0 ? wtr("same time") : hoursText(diff, false) + QStringLiteral(" h")},
            {QStringLiteral("night"), hour >= 22 || hour < 6},
        };
    }
    return out;
}

}  // namespace worldclock

// ── tajmer za čaj ────────────────────────────────────────────────────────────

TeaTimer::TeaTimer(QObject* parent, QString statePath, Clock clock)
    : QObject(parent), m_statePath(std::move(statePath)), m_clock(std::move(clock)) {
    if (m_statePath.isEmpty()) {
        QString base = qEnvironmentVariable("XDG_STATE_HOME");
        if (base.isEmpty()) base = QDir::homePath() + QStringLiteral("/.local/state");
        m_statePath = base + QStringLiteral("/wavewm/tea.json");
    }
    QFile f(m_statePath);
    if (f.open(QIODevice::ReadOnly)) {
        const QJsonObject o = QJsonDocument::fromJson(f.readAll()).object();
        m_name = o.value(QStringLiteral("name")).toString();
        m_total = std::max(0, o.value(QStringLiteral("total")).toInt());
        m_endsAt = std::max<qint64>(0, static_cast<qint64>(o.value(QStringLiteral("endsAt")).toDouble()));
    }
    m_timer.setInterval(500);
    connect(&m_timer, &QTimer::timeout, this, [this] { tick(); emit changed(); });
    if (running()) m_timer.start();
}

int TeaTimer::remaining() const {
    if (!running()) return 0;
    return int(std::max<qint64>(0, (m_endsAt - now() + 999) / 1000));
}

void TeaTimer::start(const QString& name, int seconds) {
    m_name = name.trimmed().isEmpty() ? wtr("Tea") : name.trimmed();
    m_total = std::clamp(seconds, 1, 4 * 3600);
    m_endsAt = now() + qint64(m_total) * 1000;
    save();
    m_timer.start();
    emit changed();
}

void TeaTimer::cancel() {
    if (!running()) return;
    m_endsAt = 0;
    m_timer.stop();
    save();
    emit changed();
}

void TeaTimer::tick() {
    if (!running() || now() < m_endsAt) return;
    m_endsAt = 0;
    m_timer.stop();
    save();
    emit changed();
    emit finished(wtr("%1 is ready").arg(m_name), wtr("Take out the tea bag (or strainer) — enjoy!"));
}

void TeaTimer::save() const {
    writeAtomically(m_statePath, QJsonDocument(QJsonObject{{QStringLiteral("name"), m_name}, {QStringLiteral("total"), m_total},
                                                            {QStringLiteral("endsAt"), double(m_endsAt)}}).toJson(QJsonDocument::Compact));
}

// ── citat dana ───────────────────────────────────────────────────────────────

namespace quotes {

QStringList builtin() {
    // poslovice i antički autori; tekst se prevodi (srpski katalog ima naše narodne poslovice)
    static const char* const kQuotes[] = {
        N_("The early bird catches the worm. — proverb"),
        N_("No pain, no gain. — proverb"),
        N_("Still waters run deep. — proverb"),
        N_("Little by little, a little becomes a lot. — proverb"),
        N_("Never put off till tomorrow what you can do today. — proverb"),
        N_("A word to the wise is enough. — proverb"),
        N_("The higher you fly, the harder you fall. — proverb"),
        N_("Patience is a virtue. — proverb"),
        N_("A good name travels far, a bad one farther. — proverb"),
        N_("He who laughs last laughs best. — proverb"),
        N_("All in good time. — proverb"),
        N_("Work is the best remedy. — proverb"),
        N_("He who digs a pit for others falls into it himself. — proverb"),
        N_("Where there's a will, there's a way. — proverb"),
        N_("Measure twice, cut once. — proverb"),
        N_("A bird in the hand is worth two in the bush. — proverb"),
        N_("What you can do today, don't leave for tomorrow. — proverb"),
        N_("Better to ask the way than to go astray. — proverb"),
        N_("The apple doesn't fall far from the tree. — proverb"),
        N_("Every beginning is hard. — proverb"),
        N_("It is no shame not to know; the shame is not to learn. — proverb"),
        N_("A kind word opens even iron doors. — proverb"),
        N_("All that glitters is not gold. — proverb"),
        N_("Drop by drop, the sea is filled. — proverb"),
        N_("A friend in need is a friend indeed. — proverb"),
        N_("It does not matter how slowly you go as long as you do not stop. — Confucius"),
        N_("A journey of a thousand miles begins with a single step. — Lao Tzu"),
        N_("Knowing others is wisdom; knowing yourself is enlightenment. — Lao Tzu"),
        N_("Nature does not hurry, yet everything is accomplished. — Lao Tzu"),
        N_("Learning without thought is labor lost; thought without learning is perilous. — Confucius"),
        N_("Choose a job you love, and you will never have to work a day in your life. — Confucius"),
        N_("It is not that we have a short time to live, but that we waste a lot of it. — Seneca"),
        N_("While we are postponing, life speeds by. — Seneca"),
        N_("Luck is what happens when preparation meets opportunity. — Seneca"),
        N_("We suffer more often in imagination than in reality. — Seneca"),
        N_("You have power over your mind, not outside events. Realize this, and you will find strength. — Marcus Aurelius"),
        N_("Waste no more time arguing what a good man should be. Be one. — Marcus Aurelius"),
        N_("What stands in the way becomes the way. — Marcus Aurelius"),
        N_("The quality of your thoughts determines the quality of your life. — Marcus Aurelius"),
        N_("It's not what happens to you, but how you react to it that matters. — Epictetus"),
        N_("First say to yourself what you would be, and then do what you have to do. — Epictetus"),
        N_("We are what we repeatedly do. — Aristotle"),
        N_("Well begun is half done. — Aristotle"),
        N_("The only constant in life is change. — Heraclitus"),
        N_("No man ever steps in the same river twice. — Heraclitus"),
        N_("I know that I know nothing. — Socrates"),
        N_("The unexamined life is not worth living. — Socrates"),
        N_("The beginning is the most important part of the work. — Plato"),
        N_("He is rich who is content with little. — Epicurus"),
        N_("Time is the wisest counselor of all. — Pericles"),
        N_("Dripping water hollows out stone. — Ovid"),
        N_("Fortune favors the bold. — Virgil"),
        N_("Seize the day. — Horace"),
        N_("Where there's a will there's a way; where there's none, there's an excuse. — proverb"),
        N_("A wise man doesn't say all he knows, but knows all he says. — proverb"),
        N_("Good things come to those who wait. — proverb"),
    };
    QStringList out;
    for (const char* q : kQuotes) out << wtr(q);
    return out;
}

QStringList parse(const QString& text) {
    QStringList out;
    for (const QString& l : text.split(u'\n')) {
        const QString t = l.trimmed();
        if (!t.isEmpty() && !t.startsWith(u'#')) out << t;
    }
    return out;
}

QVariantMap pick(const QStringList& list, const QDate& day, int offset) {
    if (list.isEmpty()) return {};
    const qint64 n = list.size();
    const qint64 i = (((day.isValid() ? day.toJulianDay() : 0) + offset) % n + n) % n;
    const QString line = list.at(int(i));
    QString text = line, author;
    for (const QString& sep : {QStringLiteral(" — "), QStringLiteral(" – "), QStringLiteral(" - ")}) {
        const int at = line.lastIndexOf(sep);
        if (at > 0) { text = line.left(at).trimmed(); author = line.mid(at + sep.size()).trimmed(); break; }
    }
    return {{QStringLiteral("text"), text}, {QStringLiteral("author"), author}, {QStringLiteral("index"), int(i)},
            {QStringLiteral("count"), int(n)}};
}

}  // namespace quotes
