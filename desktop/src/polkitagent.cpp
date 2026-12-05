// GLib/polkit pre Qt-a: Qt-ov makro `signals` bi pokvario GDBus zaglavlja
#pragma push_macro("signals")
#undef signals
#include "polkitlistener.h"      // G_BEGIN_DECLS: C povezivanje već unutra
#pragma pop_macro("signals")

#include "polkitagent.h"
#include "../../common/i18n.h"

#include <QFile>
#include <QGuiApplication>
#include <QUrl>
#include <QIcon>
#include <QMetaObject>
#include <QtGui/qguiapplication_platform.h>

#include <X11/XKBlib.h>
#include <pwd.h>
#include <unistd.h>

static constexpr const char* kObjectPath = "/org/wavewm/PolicyKit1/AuthenticationAgent";

PolkitAgent::PolkitAgent(QObject* parent) : QObject(parent) {
    m_colors = polkithelpers::themeColors(polkithelpers::defaultAppearancePath(), polkithelpers::defaultThemeFiles());
    m_listener = lwm_listener_new(LwmCallbacks{&PolkitAgent::onBegin, this});
}

PolkitAgent::~PolkitAgent() {
    if (m_cur) finish(false);
    while (!m_queue.isEmpty()) {
        Request* r = m_queue.takeFirst();
        lwm_request_finish(r->task, FALSE);
        r->task = nullptr;
        releaseRequest(r);
    }
    if (m_registration) polkit_agent_listener_unregister(m_registration);
    if (m_listener) g_object_unref(m_listener);
}

bool PolkitAgent::registerAgent(qint64 subjectPid, QString* error) {
    GError* err = nullptr;
    PolkitSubject* subject = nullptr;
    if (subjectPid > 0) {
        subject = polkit_unix_process_new_for_owner(int(subjectPid), 0, getuid());
    } else {
        subject = polkit_unix_session_new_for_process_sync(getpid(), nullptr, &err);
        if (!subject) {
            const QByteArray id = qgetenv("XDG_SESSION_ID");
            if (!id.isEmpty()) {
                g_clear_error(&err);
                subject = polkit_unix_session_new(id.constData());
            }
        }
    }
    if (!subject) {
        if (error) *error = wtr("no logind session for this process (%1)").arg(err ? QString::fromUtf8(err->message) : QString());
        g_clear_error(&err);
        return false;
    }
    m_registration = polkit_agent_listener_register(POLKIT_AGENT_LISTENER(m_listener), POLKIT_AGENT_REGISTER_FLAGS_NONE,
                                                    subject, kObjectPath, nullptr, &err);
    g_object_unref(subject);
    if (!m_registration) {
        if (error) *error = err ? QString::fromUtf8(err->message) : wtr("unknown error");
        g_clear_error(&err);
        return false;
    }
    return true;
}

// ── zahtevi od polkitd-a ────────────────────────────────────────────────────

void PolkitAgent::onBegin(void* ctx, GTask* task, const char* actionId, const char* message, const char* iconName,
                          PolkitDetails* details, const char* cookie, GList* identities, GCancellable* cancellable) {
    auto* self = static_cast<PolkitAgent*>(ctx);
    auto* r = new Request;
    r->task = task;
    r->actionId = QString::fromUtf8(actionId);
    r->message = QString::fromUtf8(message);
    r->iconName = QString::fromUtf8(iconName ? iconName : "");
    r->cookie = QString::fromUtf8(cookie);

    QMap<QString, QString> det;
    if (details) {
        gchar** keys = polkit_details_get_keys(details);
        for (gchar** k = keys; k && *k; ++k) {
            const gchar* v = polkit_details_lookup(details, *k);
            det.insert(QString::fromUtf8(*k), QString::fromUtf8(v ? v : ""));
        }
        g_strfreev(keys);
    }
    r->caller = polkithelpers::callerDescription(det);

    // samo korisnici (polkitd već razvija grupe u korisnike)
    QList<QPair<polkithelpers::Identity, PolkitIdentity*>> found;
    for (GList* l = identities; l; l = l->next) {
        auto* id = static_cast<PolkitIdentity*>(l->data);
        if (!POLKIT_IS_UNIX_USER(id)) continue;
        polkithelpers::Identity i;
        i.uid = uint(polkit_unix_user_get_uid(POLKIT_UNIX_USER(id)));
        const gchar* name = polkit_unix_user_get_name(POLKIT_UNIX_USER(id));
        i.user = QString::fromUtf8(name ? name : "");
        gchar* key = polkit_identity_to_string(id);
        i.key = QString::fromUtf8(key);
        g_free(key);
        QString gecos, home;
        if (passwd* pw = getpwuid(i.uid)) {
            if (pw->pw_gecos) gecos = QString::fromUtf8(pw->pw_gecos).section(u',', 0, 0).trimmed();
            if (pw->pw_dir) home = QString::fromUtf8(pw->pw_dir);
        }
        if (i.user.isEmpty()) i.user = QString::number(i.uid);
        i.display = gecos.isEmpty() || gecos == i.user ? i.user : QStringLiteral("%1 (%2)").arg(gecos, i.user);
        i.name = gecos.isEmpty() ? i.user : gecos;
        i.avatar = polkithelpers::avatarPath(i.user, home);
        found << qMakePair(i, static_cast<PolkitIdentity*>(g_object_ref(id)));
    }
    QList<polkithelpers::Identity> plain;
    for (const auto& p : found) plain << p.first;
    for (const auto& i : polkithelpers::orderIdentities(plain, uint(getuid()))) {
        r->ids << i;
        for (const auto& p : found) if (p.first.key == i.key) { r->polkitIds << p.second; break; }
    }

    if (cancellable) {
        r->cancellable = static_cast<GCancellable*>(g_object_ref(cancellable));
        // callback može stići i odmah (već otkazano): obrađuje se kroz Qt red, van GLib poziva
        g_object_set_data(G_OBJECT(cancellable), "lwm-agent", self);
        r->cancelHandler = g_cancellable_connect(cancellable, G_CALLBACK(&PolkitAgent::onCancelled), r, nullptr);
    }
    if (r->ids.isEmpty()) {
        qWarning("wavewm-polkit: zahtev %s bez korisnika koji mogu da potvrde — odbijam", actionId);
        lwm_request_finish(task, FALSE);
        r->task = nullptr;
        self->releaseRequest(r);
        return;
    }
    qInfo("wavewm-polkit: request %s", actionId);    // bez kolačića i lozinke
    self->enqueue(r);
}

void PolkitAgent::onCancelled(GCancellable* c, void* data) {
    auto* self = static_cast<PolkitAgent*>(g_object_get_data(G_OBJECT(c), "lwm-agent"));
    auto* r = static_cast<Request*>(data);
    if (!self) return;
    // ne sme se zvati g_cancellable_disconnect iz ovog callbacka: posao ide kroz Qt red
    QMetaObject::invokeMethod(self, [self, r] { self->cancelledByPolkit(r); }, Qt::QueuedConnection);
}

void PolkitAgent::cancelledByPolkit(Request* r) {
    if (r == m_cur) {
        qInfo("wavewm-polkit: polkitd cancelled the request");
        finish(false);
        return;
    }
    if (m_queue.removeOne(r)) {
        lwm_request_finish(r->task, FALSE);
        r->task = nullptr;
        releaseRequest(r);
        emit stateChanged();
    }
}

void PolkitAgent::enqueue(Request* r) {
    m_queue << r;
    if (!m_cur) showNext();
    else emit stateChanged();
}

void PolkitAgent::showNext() {
    m_cur = m_queue.isEmpty() ? nullptr : m_queue.takeFirst();
    m_identityIndex = 0;
    m_attempts = 0;
    m_silentFailures = 0;
    m_error.clear();
    m_info.clear();
    m_prompt.clear();
    if (m_cur) startSession();
    emit stateChanged();
}

// ── PolkitAgentSession: razgovor sa root pomoćnikom polkita ─────────────────

void PolkitAgent::startSession() {
    dropSession();
    if (!m_cur || m_identityIndex < 0 || m_identityIndex >= m_cur->polkitIds.size()) return;
    m_session = polkit_agent_session_new(m_cur->polkitIds.at(m_identityIndex), m_cur->cookie.toUtf8().constData());
    g_signal_connect(m_session, "request", G_CALLBACK(&PolkitAgent::onSessionRequest), this);
    g_signal_connect(m_session, "show-error", G_CALLBACK(&PolkitAgent::onSessionError), this);
    g_signal_connect(m_session, "show-info", G_CALLBACK(&PolkitAgent::onSessionInfo), this);
    g_signal_connect(m_session, "completed", G_CALLBACK(&PolkitAgent::onSessionCompleted), this);
    m_answered = false;
    m_busy = true;          // čeka se da pomoćnik zatraži lozinku
    polkit_agent_session_initiate(m_session);
}

void PolkitAgent::dropSession() {
    if (!m_session) return;
    PolkitAgentSession* s = m_session;
    m_session = nullptr;
    g_signal_handlers_disconnect_by_data(s, this);
    polkit_agent_session_cancel(s);       // ugasi pomoćnika ako još radi
    g_object_unref(s);
}

void PolkitAgent::onSessionRequest(PolkitAgentSession* s, const char* request, int echoOn, void* data) {
    auto* self = static_cast<PolkitAgent*>(data);
    if (s != self->m_session) return;
    self->m_prompt = polkithelpers::translatePrompt(QString::fromUtf8(request));
    self->m_echo = echoOn;
    self->m_busy = false;
    emit self->stateChanged();
}

void PolkitAgent::onSessionError(PolkitAgentSession* s, const char* text, void* data) {
    auto* self = static_cast<PolkitAgent*>(data);
    if (s != self->m_session) return;
    self->m_error = polkithelpers::translatePrompt(QString::fromUtf8(text));
    emit self->stateChanged();
}

void PolkitAgent::onSessionInfo(PolkitAgentSession* s, const char* text, void* data) {
    auto* self = static_cast<PolkitAgent*>(data);
    if (s != self->m_session) return;
    self->m_info = QString::fromUtf8(text);
    emit self->stateChanged();
}

void PolkitAgent::onSessionCompleted(PolkitAgentSession* s, int gained, void* data) {
    auto* self = static_cast<PolkitAgent*>(data);
    if (s != self->m_session || !self->m_cur) return;
    // sesija se ne gasi iz sopstvenog signala: dalje kroz Qt red
    QMetaObject::invokeMethod(self, [self, gained, answered = self->m_answered] {
        if (!self->m_cur) return;
        if (gained) {
            qInfo("wavewm-polkit: authenticated");
            self->finish(true);
            return;
        }
        if (answered) {
            ++self->m_attempts;
            self->m_silentFailures = 0;
            if (self->m_error.isEmpty() || self->m_error == wtr("Wrong password"))
                self->m_error = self->m_attempts > 1 ? wtr("Wrong password (%1×)").arg(self->m_attempts)
                                                     : wtr("Wrong password");
            emit self->wrongPassword();
            self->startSession();          // novi pokušaj sa istim kolačićem
        } else if (++self->m_silentFailures < 2) {
            self->startSession();          // pomoćnik je pao pre pitanja: jedan tihi ponovni pokušaj
        } else {
            self->dropSession();
            self->m_busy = false;
            self->m_prompt.clear();
            if (self->m_error.isEmpty())
                self->m_error = wtr("Could not verify (polkit-agent-helper-1). Confirm to try again, or cancel.");
        }
        emit self->stateChanged();
    }, Qt::QueuedConnection);
}

// ── iz prozora ──────────────────────────────────────────────────────────────

void PolkitAgent::submit(const QString& password) {
    if (!m_cur) return;
    if (!m_session) {                      // posle greške pomoćnika: korisnik traži novi pokušaj
        m_silentFailures = 0;
        m_error.clear();
        startSession();
        emit stateChanged();
        return;
    }
    if (m_busy) return;
    QByteArray bytes = password.toUtf8();
    polkit_agent_session_response(m_session, bytes.constData());
    bytes.fill('\0');                      // naša kopija se briše odmah (QString iz QML-a briše prozor)
    m_answered = true;
    m_busy = true;
    m_info.clear();
    emit stateChanged();
}

void PolkitAgent::cancel() {
    if (!m_cur) return;
    qInfo("wavewm-polkit: cancelled by the user");
    finish(false);
}

void PolkitAgent::selectIdentity(int index) {
    if (!m_cur || index == m_identityIndex || index < 0 || index >= m_cur->ids.size()) return;
    m_identityIndex = index;
    m_error.clear();
    m_attempts = 0;
    startSession();
    emit stateChanged();
}

void PolkitAgent::finish(bool ok) {
    Request* r = m_cur;
    if (!r) return;
    dropSession();
    m_cur = nullptr;
    if (r->task) {
        lwm_request_finish(r->task, ok);
        r->task = nullptr;
    }
    releaseRequest(r);
    m_busy = false;
    showNext();
}

void PolkitAgent::releaseRequest(Request* r) {
    if (r->cancellable) {
        if (r->cancelHandler) g_cancellable_disconnect(r->cancellable, r->cancelHandler);
        g_object_unref(r->cancellable);
    }
    for (PolkitIdentity* id : r->polkitIds) g_object_unref(id);
    // zahtev koji je već u Qt redu (onCancelled) ne sme naći oslobođen pokazivač
    QMetaObject::invokeMethod(this, [r] { delete r; }, Qt::QueuedConnection);
}

// ── svojstva za prozor ──────────────────────────────────────────────────────

QString PolkitAgent::message() const { return m_cur ? m_cur->message : QString(); }
QString PolkitAgent::actionId() const { return m_cur ? m_cur->actionId : QString(); }
QString PolkitAgent::iconName() const { return m_cur ? m_cur->iconName : QString(); }
QString PolkitAgent::caller() const { return m_cur ? m_cur->caller : QString(); }

QVariantList PolkitAgent::identities() const {
    QVariantList out;
    if (m_cur)
        for (const auto& i : m_cur->ids)
            out << QVariantMap{{QStringLiteral("user"), i.user}, {QStringLiteral("display"), i.display},
                               {QStringLiteral("name"), i.name}, {QStringLiteral("root"), i.uid == 0},
                               {QStringLiteral("avatar"), i.avatar.isEmpty() ? QString() : QUrl::fromLocalFile(i.avatar).toString()}};
    return out;
}

bool PolkitAgent::hasIcon(const QString& name) const {
    return !name.isEmpty() && (name.startsWith(u'/') ? QFile::exists(name) : QIcon::hasThemeIcon(name));
}

bool PolkitAgent::capsLock() const {
    auto* x11 = qGuiApp ? qGuiApp->nativeInterface<QNativeInterface::QX11Application>() : nullptr;
    if (!x11 || !x11->display()) return false;
    unsigned int state = 0;
    if (XkbGetIndicatorState(x11->display(), XkbUseCoreKbd, &state) != Success) return false;
    return state & 1u;
}
