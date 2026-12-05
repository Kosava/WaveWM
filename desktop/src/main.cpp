#include <QDir>
#include <QGuiApplication>
#include <QFileInfo>
#include <QLocalServer>
#include <QLocalSocket>
#include <QLockFile>
#include <QQmlApplicationEngine>

#include "../../common/i18n.h"
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QSGRendererInterface>
#include <QStandardPaths>

#include "../../common/migrate.h"
#include "desktopbackend.h"
#include "rootbackdrop.h"
#include "iconprovider.h"
#include "../../common/version_flag.h"

namespace {

/// Lokalni socket preko kog meni desnog klika (drugi proces) javlja „preimenuj“ / „svojstva“.
/// U `$XDG_RUNTIME_DIR` (folder samo za ovog korisnika); bez njega Qt ga pravi u /tmp sa imenom korisnika,
/// gde bi drugi korisnik mogao da zauzme to ime pre nas.
QString socketName() {
    const QString runtime = QString::fromLocal8Bit(qgetenv("XDG_RUNTIME_DIR"));
    if (runtime.startsWith(u'/') && QFileInfo(runtime).isDir())
        return runtime + QStringLiteral("/wavewm-desktop.sock");
    return QStringLiteral("wavewm-desktop-%1").arg(QString::fromLocal8Bit(qgetenv("USER")));
}

/// `wavewm-desktop --rename ID` / `--properties ID`: proslijedi zahtjev procesu koji crta ikonice.
int sendCommand(const QString& cmd, const QString& id) {
    QLocalSocket s;
    s.connectToServer(socketName());
    if (!s.waitForConnected(1000)) return 1;
    s.write((cmd + u'\n' + id + u'\n').toUtf8());
    s.flush();
    s.waitForBytesWritten(1000);
    s.disconnectFromServer();
    return 0;
}

}  // namespace

int main(int argc, char* argv[]) {
    if (wavewmHandleVersionFlag(argc, argv, "wavewm-desktop", "desktop icons and widgets (started by wavewm)")) return 0;
    if (argc == 3 && (qstrcmp(argv[1], "--rename") == 0 || qstrcmp(argv[1], "--properties") == 0)) {
        QCoreApplication app(argc, argv);
        return sendCommand(QString::fromLatin1(argv[1] + 2), QString::fromLocal8Bit(argv[2]));
    }
    // Sloj ikonica su ravne slike i tekst: softverski Qt Quick renderer troši bar nekoliko puta manje
    // memorije od GPU puta (OpenGL/Mesa konteksti). Ko želi GPU: WAVEWM_DESKTOP_RENDER=gpu;
    // QT_QUICK_BACKEND / QSG_RHI_BACKEND koje je korisnik sam postavio imaju prednost.
    if (qgetenv("WAVEWM_DESKTOP_RENDER") != "gpu" && !qEnvironmentVariableIsSet("QT_QUICK_BACKEND")
        && !qEnvironmentVariableIsSet("QSG_RHI_BACKEND"))
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
    QGuiApplication app(argc, argv);
    wavemigrate::ensure();   // stari ~/.config/linuxwm → ~/.config/wavewm
    app.setApplicationName(QStringLiteral("wavewm-desktop"));
    wavei18n::PoTranslator translator;
    QString lang = wavei18n::install(app, translator);
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    // Samo jedna instanca (WM ga pokreće provjerom pgrep, ali dvostruko pokretanje ručno ne smije praviti dva sloja ikonica)
    QString runtime = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (runtime.isEmpty()) runtime = QDir::tempPath();
    QLockFile lock(runtime + QStringLiteral("/wavewm-desktop.lock"));
    lock.setStaleLockTime(0);
    if (!lock.tryLock(0)) return 0;

    IconProvider::pickIconTheme();

    DesktopBackend backend;
    QObject::connect(&backend, &DesktopBackend::disabled, &app, &QCoreApplication::quit);
    // `disabled` se javlja i pri prvom učitavanju: ako ikonice nisu uključene, nema šta crtati
    if (!backend.enabled()) return 0;

    // zahtjevi iz menija desnog klika (drugi proces): "rename\nID\n" ili "properties\nID\n"
    QLocalServer server;
    QLocalServer::removeServer(socketName());          // ostatak od srušene instance
    server.setSocketOptions(QLocalServer::UserAccessOption);
    if (server.listen(socketName())) {
        QObject::connect(&server, &QLocalServer::newConnection, &server, [&server, &backend] {
            while (QLocalSocket* c = server.nextPendingConnection()) {
                QObject::connect(c, &QLocalSocket::disconnected, c, &QObject::deleteLater);
                QObject::connect(c, &QLocalSocket::readyRead, c, [c, &backend] {
                    if (c->bytesAvailable() > 8192) { c->abort(); return; }   // komanda je kratka; ostalo je smeće
                    if (c->peek(8192).count('\n') < 2) return;      // čekaj obje linije
                    const QStringList parts = QString::fromUtf8(c->readAll()).split(u'\n');
                    if (parts.size() >= 2) backend.handleCommand(parts[0].trimmed(), parts[1]);
                });
            }
        });
    }

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("icons"), new IconProvider);
    engine.addImageProvider(QStringLiteral("rootbg"), new RootBackdropProvider(backend.backdrop()));
    engine.rootContext()->setContextProperty(QStringLiteral("backend"), &backend);
    // jezik promenjen u postavkama (appearance.toml): prevedi ponovo bez restarta
    QObject::connect(&backend, &DesktopBackend::configChanged, &app, [&app, &translator, &engine, &lang] {
        const QString next = wavei18n::resolve(wavei18n::configuredSetting());
        if (next == lang) return;
        lang = wavei18n::installLanguage(app, translator, next);
        engine.retranslate();
    });
    engine.load(QUrl(QStringLiteral("qrc:/ui/Desktop.qml")));
    if (engine.rootObjects().isEmpty()) return 1;
    return app.exec();
}
