#include "polkitlistener.h"

struct _LwmListener {
    PolkitAgentListener parent_instance;
    LwmCallbacks cb;
};

G_DEFINE_TYPE(LwmListener, lwm_listener, POLKIT_AGENT_TYPE_LISTENER)

static void initiate_authentication(PolkitAgentListener* listener, const gchar* action_id, const gchar* message,
                                    const gchar* icon_name, PolkitDetails* details, const gchar* cookie,
                                    GList* identities, GCancellable* cancellable, GAsyncReadyCallback callback,
                                    gpointer user_data) {
    LwmListener* self = LWM_LISTENER(listener);
    GTask* task = g_task_new(listener, cancellable, callback, user_data);
    if (!self->cb.begin) {
        g_task_return_new_error(task, POLKIT_ERROR, POLKIT_ERROR_FAILED, "wavewm-polkit nije spreman");
        g_object_unref(task);
        return;
    }
    self->cb.begin(self->cb.ctx, task, action_id, message, icon_name, details, cookie, identities, cancellable);
}

static gboolean initiate_authentication_finish(PolkitAgentListener* listener, GAsyncResult* res, GError** error) {
    (void)listener;
    return g_task_propagate_boolean(G_TASK(res), error);
}

static void lwm_listener_class_init(LwmListenerClass* klass) {
    PolkitAgentListenerClass* l = POLKIT_AGENT_LISTENER_CLASS(klass);
    l->initiate_authentication = initiate_authentication;
    l->initiate_authentication_finish = initiate_authentication_finish;
}

static void lwm_listener_init(LwmListener* self) { (void)self; }

LwmListener* lwm_listener_new(LwmCallbacks callbacks) {
    LwmListener* self = g_object_new(LWM_TYPE_LISTENER, NULL);
    self->cb = callbacks;
    return self;
}

void lwm_request_finish(GTask* task, gboolean ok) {
    /* Odgovor agenta polkitd-u ne daje ovlašćenje: polkitd ga dobija direktno od root pomoćnika
       (po kolačiću), pa ni pogrešno „TRUE“ ovde ne bi nikome otvorilo vrata. */
    if (ok)
        g_task_return_boolean(task, TRUE);
    else
        g_task_return_new_error(task, POLKIT_ERROR, POLKIT_ERROR_CANCELLED, "Korisnik je odustao od potvrde");
    g_object_unref(task);
}
