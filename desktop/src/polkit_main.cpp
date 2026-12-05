// wavewm-polkit — agent za polkit (prozor za administratorsku lozinku) u boji WaveWM teme.
// Pokreće ga WM pri prijavi; jedan po sesiji (polkitd odbija drugog agenta za istu sesiju).
#include <QAbstractEventDispatcher>
#include <QCursor>
#include <QGuiApplication>
#include <QMutex>
#include <QPixmap>
#include <QQuickImageProvider>
#include <QScreen>
#include <QQmlApplicationEngine>

#include "../../common/i18n.h"
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QTimer>

#include <cstdio>
#include <cstring>
#include <glib.h>
#include <unistd.h>

#include "../../common/migrate.h"
#include "iconprovider.h"
#include "polkitagent.h"
#include "../../common/version_flag.h"

// Pozadina kao kod zaključavanja (Win+L): umanjena slika monitora, zamućena; QML je razvuče i zatamni.
class BackdropProvider : public QQuickImageProvider {
public:
    BackdropProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString&, QSize* size, const QSize&) override {
        QMutexLocker lock(&m_mutex);
        if (size) *size = m_image.size();
        return m_image;
    }
    void set(QImage img) {
        QMutexLocker lock(&m_mutex);
        m_image = std::move(img);
    }

private:
    QMutex m_mutex;
    QImage m_image;
};

static void boxBlur(QImage& img, int radius, int passes) {
    const int w = img.width(), h = img.height();
    if (w < 2 || h < 2) return;
    QImage tmp(img.size(), img.format());
    for (int pass = 0; pass < passes; ++pass) {
        for (int dir = 0; dir < 2; ++dir) {          // vodoravno, pa uspravno
            const QImage& src = dir == 0 ? img : tmp;
            QImage& dst = dir == 0 ? tmp : img;
            for (int y = 0; y < h; ++y)
                for (int x = 0; x < w; ++x) {
                    int r = 0, g = 0, b = 0, n = 0;
                    for (int k = -radius; k <= radius; ++k) {
                        const int sx = dir == 0 ? qBound(0, x + k, w - 1) : x;
                        const int sy = dir == 0 ? y : qBound(0, y + k, h - 1);
                        const QRgb p = reinterpret_cast<const QRgb*>(src.constScanLine(sy))[sx];
                        r += qRed(p); g += qGreen(p); b += qBlue(p); ++n;
                    }
                    reinterpret_cast<QRgb*>(dst.scanLine(y))[x] = qRgb(r / n, g / n, b / n);
                }
        }
    }
}

static QImage blurredScreen(QScreen* screen) {
    const QPixmap shot = screen->grabWindow(0);
    if (shot.isNull()) return {};
    QImage small = shot.toImage()
                       .scaled(qMax(1, shot.width() / 12), qMax(1, shot.height() / 12), Qt::IgnoreAspectRatio,
                               Qt::SmoothTransformation)
                       .convertToFormat(QImage::Format_RGB32);
    boxBlur(small, 2, 3);
    return small;
}

static const char* kHelp =
    "wavewm-polkit — administrator password dialog (polkit agent) in the WaveWM theme colors\n"
    "\n"
    "  wavewm-polkit             register with polkitd for this session and wait for requests\n"
    "  --version                 print the version\n"
    "\n"
    "The password is checked by polkit (its root helper and PAM), not by this program.\n";

int main(int argc, char* argv[]) {
    if (wavewmHandleVersionFlag(argc, argv, "wavewm-polkit")) return 0;
    qint64 subjectPid = 0;
    for (int i = 1; i < argc; ++i) {
        if (!std::strcmp(argv[i], "--help") || !std::strcmp(argv[i], "-h")) { std::fputs(kHelp, stdout); return 0; }
        // samo za automatske testove bez logind-a: agent za jedan proces istog korisnika
        if (!std::strcmp(argv[i], "--subject-pid") && i + 1 < argc) subjectPid = std::atoll(argv[++i]);
    }
    if (geteuid() == 0) {
        std::fputs("wavewm-polkit: refusing to run as root (the agent runs in the user's session)\n", stderr);
        return 2;
    }

    QGuiApplication app(argc, argv);
    wavei18n::PoTranslator translator;
    wavei18n::install(app, translator);
    wavemigrate::ensure();   // stari ~/.config/linuxwm → ~/.config/wavewm
    app.setApplicationName(QStringLiteral("wavewm-polkit"));
    app.setQuitOnLastWindowClosed(false);
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    // libpolkit-agent radi preko GLib petlje; Qt na Linuxu obično koristi istu. Ako ne (QT_NO_GLIB),
    // GLib se vrti iz Qt tajmera.
    const auto* dispatcher = QAbstractEventDispatcher::instance();
    if (!dispatcher || !dispatcher->inherits("QEventDispatcherGlib")) {
        auto* pump = new QTimer(&app);
        QObject::connect(pump, &QTimer::timeout, [] { while (g_main_context_iteration(nullptr, FALSE)) {} });
        pump->start(20);
    }

    PolkitAgent agent;
    QString error;
    if (!agent.registerAgent(subjectPid, &error)) {
        std::fprintf(stderr, "wavewm-polkit: registering with polkitd failed: %s\n", qPrintable(error));
        return 1;
    }
    std::fprintf(stderr, "wavewm-polkit: ready\n");

    IconProvider::pickIconTheme();
    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("icons"), new IconProvider);
    auto* backdrop = new BackdropProvider;                   // vlasnik je engine
    engine.addImageProvider(QStringLiteral("backdrop"), backdrop);
    engine.rootContext()->setContextProperty(QStringLiteral("agent"), &agent);
    engine.load(QUrl(QStringLiteral("qrc:/ui/Polkit.qml")));
    if (engine.rootObjects().isEmpty()) return 1;
    auto* window = qobject_cast<QQuickWindow*>(engine.rootObjects().first());

    // Dok je prozor otvoren, tastatura je njegova: lozinka ne može otići u drugi prozor ako neko
    // u međuvremenu „ukrade“ fokus. Grab se pokušava dok prozor ne bude mapiran.
    auto* grabRetry = new QTimer(&app);
    grabRetry->setInterval(100);
    int tries = 0;
    QObject::connect(grabRetry, &QTimer::timeout, [&] {
        if (!agent.active() || window->setKeyboardGrabEnabled(true) || ++tries > 30) grabRetry->stop();
    });
    // Prozor je preko celog monitora sa mišem (kao zaključavanje), van WM-a (override-redirect):
    // kartica je uvek u sredini, a panel ili novi prozor ne mogu da stanu preko nje.
    auto* keepOnTop = new QTimer(&app);
    keepOnTop->setInterval(700);
    QObject::connect(keepOnTop, &QTimer::timeout, window, [window] { window->raise(); });
    QObject::connect(&agent, &PolkitAgent::stateChanged, window, [&] {
        if (agent.active()) {
            if (!window->isVisible()) {
                QScreen* screen = QGuiApplication::screenAt(QCursor::pos());
                if (!screen) screen = QGuiApplication::primaryScreen();
                backdrop->set(blurredScreen(screen));        // pre prikaza: na slici nema nas
                agent.newBackdrop();
                window->setScreen(screen);
                window->setGeometry(screen->geometry());
                window->show();
                tries = 0;
                grabRetry->start();
                keepOnTop->start();
            }
            window->raise();
            window->requestActivate();
        } else if (window->isVisible()) {
            grabRetry->stop();
            keepOnTop->stop();
            window->setKeyboardGrabEnabled(false);
            window->hide();
        }
    });
    return app.exec();
}
