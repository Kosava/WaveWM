// desktop/src/rootbackdrop.h — pozadina iza ikonica = slika koju je postavio WM (ili feh, hsetroot…).
//
// WM crta pozadinu na root prozor i objavljuje pixmap u `_XROOTPMAP_ID`. Prozor sa ikonicama je preko celog
// ekrana, pa da bi ikonice „ležale“ na pravoj pozadini, ovde se taj pixmap pročita i isecka po monitoru.
// Promena svojstva stiže kao X događaj (PropertyNotify na rootu), pa nova pozadina dolazi odmah; uz to ide
// retka provera (5 s) za slučaj da se događaj izgubi. Slika se čita samo kad se pixmap promeni (nova slika,
// slajd-šou, promena monitora).
#pragma once

#include <QImage>
#include <QMutex>
#include <QObject>
#include <QQuickImageProvider>
#include <QRect>
#include <QTimer>

class QSocketNotifier;
struct xcb_connection_t;

class RootBackdrop : public QObject {
    Q_OBJECT
public:
    explicit RootBackdrop(QObject* parent = nullptr);
    ~RootBackdrop() override;

    bool available() const;
    int serial() const { return m_serial; }
    /// Deo pozadine za ekran (koordinate virtuelnog ekrana); prazna slika ako je nema.
    QImage crop(const QRect& r) const;

    /// Pomoćne (testovi): 32-bitni ZPixmap (BGRX, LSB) → QImage; isecanje uz granice slike.
    static QImage fromZPixmap(const uchar* data, int w, int h, bool msbFirst);
    static QImage cropImage(const QImage& img, const QRect& r);
    /// "x,y,w,h/serijski" → pravougaonik (za image://rootbg/…)
    static QRect parseId(const QString& id);

    /// Za testove: postavi sliku kao da ju je pročitao sa X-a.
    void setImageForTest(const QImage& img);

signals:
    void changed();

public slots:
    void poll();

private:
    void readEvents();

    xcb_connection_t* m_conn = nullptr;
    QSocketNotifier* m_notifier = nullptr;
    uint32_t m_root = 0, m_atom = 0, m_pixmap = 0;
    QTimer m_timer;
    mutable QMutex m_mutex;
    QImage m_image;
    int m_serial = 0;
};

/// `image://rootbg/x,y,w,h/serijski` — deo pozadine za jedan ekran.
class RootBackdropProvider : public QQuickImageProvider {
public:
    explicit RootBackdropProvider(const RootBackdrop* bd)
        : QQuickImageProvider(QQuickImageProvider::Image), m_bd(bd) {}
    QImage requestImage(const QString& id, QSize* size, const QSize& requested) override;

private:
    const RootBackdrop* m_bd;
};
