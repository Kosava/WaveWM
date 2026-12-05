// desktop/src/polkitagent.h — wavewm-polkit: agent za polkit u boji teme.
//
// Bezbednost (v. docs/WaveWM.md 1.8g):
// - agent NE odlučuje ništa: lozinku proverava root pomoćnik polkita (polkit-agent-helper-1) preko PAM-a
//   i on javlja polkitd-u; agent samo prikaže prozor i prosledi unos kroz PolkitAgentSession;
// - prijavljuje se samo za sesiju u kojoj radi; ne radi kao root;
// - lozinka se ne loguje, polje se briše odmah, bajtovi se brišu posle slanja;
// - dok je prozor otvoren, tastatura je uhvaćena (lozinka ne može otići u drugi prozor).
#pragma once

#include <QList>
#include <QObject>
#include <QVariantList>
#include <QVariantMap>

#include "polkithelpers.h"

typedef struct _GTask GTask;
typedef struct _GCancellable GCancellable;
typedef struct _GList GList;
typedef struct _PolkitDetails PolkitDetails;
typedef struct _PolkitIdentity PolkitIdentity;
typedef struct _PolkitAgentSession PolkitAgentSession;
typedef struct _LwmListener LwmListener;

class PolkitAgent : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool active READ active NOTIFY stateChanged)
    Q_PROPERTY(QString message READ message NOTIFY stateChanged)
    Q_PROPERTY(QString actionId READ actionId NOTIFY stateChanged)
    Q_PROPERTY(QString iconName READ iconName NOTIFY stateChanged)
    Q_PROPERTY(QString caller READ caller NOTIFY stateChanged)
    Q_PROPERTY(QVariantList identities READ identities NOTIFY stateChanged)
    Q_PROPERTY(int identityIndex READ identityIndex NOTIFY stateChanged)
    Q_PROPERTY(QString prompt READ prompt NOTIFY stateChanged)
    Q_PROPERTY(bool echo READ echo NOTIFY stateChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY stateChanged)
    Q_PROPERTY(QString error READ error NOTIFY stateChanged)
    Q_PROPERTY(QString info READ info NOTIFY stateChanged)
    Q_PROPERTY(int attempts READ attempts NOTIFY stateChanged)
    Q_PROPERTY(int waiting READ waiting NOTIFY stateChanged)
    Q_PROPERTY(QVariantMap colors READ colors CONSTANT)
    Q_PROPERTY(int backdrop READ backdrop NOTIFY backdropChanged)   // menja se kad ima nova slika pozadine

public:
    explicit PolkitAgent(QObject* parent = nullptr);
    ~PolkitAgent() override;

    /// Prijava kod polkitd-a za ovu sesiju (logind). `subjectPid` > 0: za proces (samo za testove).
    bool registerAgent(qint64 subjectPid, QString* error);

    bool active() const { return m_cur != nullptr; }
    QString message() const;
    QString actionId() const;
    QString iconName() const;
    QString caller() const;
    QVariantList identities() const;
    int identityIndex() const { return m_identityIndex; }
    QString prompt() const { return m_prompt; }
    bool echo() const { return m_echo; }
    bool busy() const { return m_busy; }
    QString error() const { return m_error; }
    QString info() const { return m_info; }
    int attempts() const { return m_attempts; }
    int waiting() const { return m_queue.size(); }
    QVariantMap colors() const { return m_colors; }
    int backdrop() const { return m_backdrop; }
    void newBackdrop() { ++m_backdrop; emit backdropChanged(); }

    Q_INVOKABLE void submit(const QString& password);
    Q_INVOKABLE void cancel();
    Q_INVOKABLE void selectIdentity(int index);
    Q_INVOKABLE bool capsLock() const;
    Q_INVOKABLE bool hasIcon(const QString& name) const;   // tema ikonica ima tu ikonu

signals:
    void stateChanged();
    void wrongPassword();          // za „drmanje“ prozora
    void backdropChanged();

private:
    struct Request {
        GTask* task = nullptr;
        GCancellable* cancellable = nullptr;
        unsigned long cancelHandler = 0;
        QString actionId, message, iconName, cookie, caller;
        QList<polkithelpers::Identity> ids;
        QList<PolkitIdentity*> polkitIds;    // isti redosled kao ids
    };

    static void onBegin(void* ctx, GTask* task, const char* actionId, const char* message, const char* iconName,
                        PolkitDetails* details, const char* cookie, GList* identities, GCancellable* cancellable);
    static void onCancelled(GCancellable* c, void* data);
    static void onSessionRequest(PolkitAgentSession* s, const char* request, int echoOn, void* self);
    static void onSessionError(PolkitAgentSession* s, const char* text, void* self);
    static void onSessionInfo(PolkitAgentSession* s, const char* text, void* self);
    static void onSessionCompleted(PolkitAgentSession* s, int gained, void* self);

    void enqueue(Request* r);
    void showNext();
    void startSession();
    void dropSession();
    void finish(bool ok);
    void cancelledByPolkit(Request* r);
    void releaseRequest(Request* r);

    LwmListener* m_listener = nullptr;
    void* m_registration = nullptr;
    QList<Request*> m_queue;
    Request* m_cur = nullptr;
    PolkitAgentSession* m_session = nullptr;
    int m_identityIndex = 0;
    QString m_prompt, m_error, m_info;
    bool m_echo = false, m_busy = false, m_answered = false;
    int m_attempts = 0, m_silentFailures = 0;
    QVariantMap m_colors;
    int m_backdrop = 0;
};
