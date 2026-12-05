/* desktop/src/polkitlistener.h — tanka GObject potklasa PolkitAgentListener-a za wavewm-polkit.
 *
 * polkitd poziva BeginAuthentication; zvanična biblioteka (libpolkit-agent-1) to pretvara u
 * initiate_authentication, a ovaj sloj samo prosleđuje zahtev C++ delu (PolkitAgent).
 * Lozinku nikad ne vidi ovaj kod: ide kroz PolkitAgentSession do root pomoćnika polkita.
 */
#pragma once

#define POLKIT_AGENT_I_KNOW_API_IS_SUBJECT_TO_CHANGE
#include <polkitagent/polkitagent.h>

G_BEGIN_DECLS

typedef struct {
    /* novi zahtev: `task` se mora završiti tačno jednom sa lwm_request_finish */
    void (*begin)(void* ctx, GTask* task, const gchar* action_id, const gchar* message, const gchar* icon_name,
                  PolkitDetails* details, const gchar* cookie, GList* identities, GCancellable* cancellable);
    void* ctx;
} LwmCallbacks;

#define LWM_TYPE_LISTENER (lwm_listener_get_type())
G_DECLARE_FINAL_TYPE(LwmListener, lwm_listener, LWM, LISTENER, PolkitAgentListener)

LwmListener* lwm_listener_new(LwmCallbacks callbacks);

/* ok = TRUE: korisnik je prošao proveru; FALSE: odustao ili je polkitd otkazao. Oslobađa task. */
void lwm_request_finish(GTask* task, gboolean ok);

G_END_DECLS
