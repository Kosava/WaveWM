#include "rootbackdrop.h"

#include <QMutexLocker>
#include <QSocketNotifier>
#include <QStringList>
#include <cstdlib>
#include <cstring>
#include <xcb/xcb.h>

RootBackdrop::RootBackdrop(QObject* parent) : QObject(parent) {
    if (qEnvironmentVariableIsEmpty("DISPLAY")) return;       // testovi bez X-a, Wayland bez XWayland-a
    int screenNum = 0;
    m_conn = xcb_connect(nullptr, &screenNum);
    if (!m_conn || xcb_connection_has_error(m_conn)) {
        if (m_conn) xcb_disconnect(m_conn);
        m_conn = nullptr;
        return;
    }
    xcb_screen_iterator_t it = xcb_setup_roots_iterator(xcb_get_setup(m_conn));
    for (int i = 0; i < screenNum && it.rem; ++i) xcb_screen_next(&it);
    if (!it.rem) return;
    m_root = it.data->root;
    static const char name[] = "_XROOTPMAP_ID";
    xcb_intern_atom_reply_t* a =
        xcb_intern_atom_reply(m_conn, xcb_intern_atom(m_conn, 0, sizeof(name) - 1, name), nullptr);
    if (a) { m_atom = a->atom; free(a); }
    // PropertyNotify sa roota na ovoj (našoj) vezi: maska događaja je po klijentu, ne menja tuđe
    const uint32_t mask = XCB_EVENT_MASK_PROPERTY_CHANGE;
    xcb_change_window_attributes(m_conn, m_root, XCB_CW_EVENT_MASK, &mask);
    xcb_flush(m_conn);
    m_notifier = new QSocketNotifier(xcb_get_file_descriptor(m_conn), QSocketNotifier::Read, this);
    connect(m_notifier, &QSocketNotifier::activated, this, &RootBackdrop::readEvents);
    m_timer.setInterval(5000);                 // rezerva, ako se događaj izgubi
    connect(&m_timer, &QTimer::timeout, this, &RootBackdrop::poll);
    m_timer.start();
    poll();
}

void RootBackdrop::readEvents() {
    if (!m_conn || xcb_connection_has_error(m_conn)) {
        if (m_notifier) m_notifier->setEnabled(false);
        return;
    }
    bool changedProp = false;
    // xcb_poll_for_event čita sa socketa; posle toga mogu ostati događaji u baferu (pročitani uz odgovor na
    // upit), pa se prazni i red sa xcb_poll_for_queued_event — inače bi QSocketNotifier čekao novi bajt
    for (xcb_generic_event_t* ev = xcb_poll_for_event(m_conn); ev; ev = xcb_poll_for_queued_event(m_conn)) {
        if ((ev->response_type & 0x7f) == XCB_PROPERTY_NOTIFY
            && reinterpret_cast<xcb_property_notify_event_t*>(ev)->atom == m_atom)
            changedProp = true;
        free(ev);
    }
    if (changedProp) poll();
}

RootBackdrop::~RootBackdrop() {
    if (m_conn) xcb_disconnect(m_conn);
}

bool RootBackdrop::available() const {
    QMutexLocker l(&m_mutex);
    return !m_image.isNull();
}

void RootBackdrop::setImageForTest(const QImage& img) {
    { QMutexLocker l(&m_mutex); m_image = img; }
    ++m_serial;
    emit changed();
}

void RootBackdrop::poll() {
    if (!m_conn || !m_atom || xcb_connection_has_error(m_conn)) return;
    xcb_get_property_reply_t* p = xcb_get_property_reply(
        m_conn, xcb_get_property(m_conn, 0, m_root, m_atom, XCB_ATOM_PIXMAP, 0, 1), nullptr);
    uint32_t pix = 0;
    if (p) {
        if (p->format == 32 && xcb_get_property_value_length(p) >= 4)
            std::memcpy(&pix, xcb_get_property_value(p), 4);
        free(p);
    }
    // događaji koji su stigli uz odgovor (npr. sledeća promena) ostaju u redu xcb-a: obradi ih kasnije
    QMetaObject::invokeMethod(this, &RootBackdrop::readEvents, Qt::QueuedConnection);
    if (pix == m_pixmap) return;
    m_pixmap = pix;
    QImage img;
    if (pix) {
        xcb_get_geometry_reply_t* g = xcb_get_geometry_reply(m_conn, xcb_get_geometry(m_conn, pix), nullptr);
        if (g) {
            const int w = g->width, h = g->height, depth = g->depth;
            free(g);
            if ((depth == 24 || depth == 32) && w > 0 && h > 0) {
                xcb_generic_error_t* err = nullptr;
                xcb_get_image_reply_t* im = xcb_get_image_reply(
                    m_conn, xcb_get_image(m_conn, XCB_IMAGE_FORMAT_Z_PIXMAP, pix, 0, 0, w, h, ~0u), &err);
                if (im && xcb_get_image_data_length(im) >= w * h * 4) {
                    const bool msb = xcb_get_setup(m_conn)->image_byte_order == XCB_IMAGE_ORDER_MSB_FIRST;
                    img = fromZPixmap(xcb_get_image_data(im), w, h, msb);
                }
                free(im);
                free(err);
            }
        }
    }
    {
        QMutexLocker l(&m_mutex);
        m_image = img;
    }
    ++m_serial;
    emit changed();
}

QImage RootBackdrop::fromZPixmap(const uchar* data, int w, int h, bool msbFirst) {
    QImage out(w, h, QImage::Format_RGB32);
    for (int y = 0; y < h; ++y) {
        const uchar* s = data + static_cast<size_t>(y) * w * 4;
        auto* d = reinterpret_cast<QRgb*>(out.scanLine(y));
        for (int x = 0; x < w; ++x, s += 4)
            d[x] = msbFirst ? qRgb(s[1], s[2], s[3]) : qRgb(s[2], s[1], s[0]);
    }
    return out;
}

QImage RootBackdrop::cropImage(const QImage& img, const QRect& r) {
    if (img.isNull() || r.isEmpty()) return {};
    const QRect inside = r.intersected(img.rect());
    if (inside == r) return img.copy(r);
    // ekran delom van slike (npr. upravo promenjen raspored): ostatak je crn
    QImage out(r.size(), QImage::Format_RGB32);
    out.fill(Qt::black);
    if (!inside.isEmpty()) {
        const QImage part = img.copy(inside);
        for (int y = 0; y < part.height(); ++y)
            std::memcpy(out.scanLine(inside.y() - r.y() + y) + (inside.x() - r.x()) * 4, part.constScanLine(y),
                        static_cast<size_t>(part.width()) * 4);
    }
    return out;
}

QImage RootBackdrop::crop(const QRect& r) const {
    QMutexLocker l(&m_mutex);
    return cropImage(m_image, r);
}

QRect RootBackdrop::parseId(const QString& id) {
    const QStringList p = id.section(u'/', 0, 0).split(u',');
    if (p.size() != 4) return {};
    bool ok[4];
    const QRect r(p[0].toInt(&ok[0]), p[1].toInt(&ok[1]), p[2].toInt(&ok[2]), p[3].toInt(&ok[3]));
    return (ok[0] && ok[1] && ok[2] && ok[3] && r.width() > 0 && r.height() > 0 && r.width() <= 16384 && r.height() <= 16384)
               ? r : QRect();
}

QImage RootBackdropProvider::requestImage(const QString& id, QSize* size, const QSize& requested) {
    QImage img = m_bd ? m_bd->crop(RootBackdrop::parseId(id)) : QImage();
    if (!img.isNull() && requested.isValid() && requested != img.size())
        img = img.scaled(requested, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    if (size) *size = img.size();
    return img;
}
