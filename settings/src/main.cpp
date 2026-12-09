#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QLocalServer>
#include <QLocalSocket>
#include <QCoreApplication>
#include <QFileInfo>
#include <QProcess>
#include <QStandardPaths>
#include <unistd.h>

#include "../../common/migrate.h"
#include "backend.h"
#include "iconprovider.h"
#include "../../common/version_flag.h"
#include "../../common/i18n.h"

int main(int argc, char* argv[]) {
    if (wavewmHandleVersionFlag(argc, argv, "wavewm-settings", "WaveWM settings (themes, wallpaper, keyboard, mouse, widgets, language…)")) return 0;
    QGuiApplication app(argc, argv);
    wavemigrate::ensure();   // stari ~/.config/linuxwm → ~/.config/wavewm
    wavei18n::PoTranslator translator;
    wavei18n::install(app, translator);
    app.setApplicationName(QStringLiteral("wavewm-settings"));
    QQuickStyle::setStyle(QStringLiteral("Basic"));   // naš vlastiti izgled, bez sistemske teme

    // Samo jedan prozor postavki: drugo pokretanje samo pokaže postojeći i izađe.
    const QString serverName = QStringLiteral("wavewm-settings-%1-%2")
        .arg(getuid()).arg(QString::fromLocal8Bit(qgetenv("DISPLAY")).remove(u':').remove(u'.'));
    {
        QLocalSocket probe;
        probe.connectToServer(serverName);
        if (probe.waitForConnected(300)) {
            probe.write("show\n");
            probe.waitForBytesWritten(300);
            probe.disconnectFromServer();
            return 0;
        }
    }
    QLocalServer::removeServer(serverName);          // ostatak od srušenog procesa
    QLocalServer server;
    server.setSocketOptions(QLocalServer::UserAccessOption);
    server.listen(serverName);

    Backend backend;
    QQmlApplicationEngine engine;
    IconProvider::pickIconTheme();
    engine.addImageProvider(QStringLiteral("icons"), new IconProvider);   // ikonice programa
    engine.rootContext()->setContextProperty(QStringLiteral("backend"), &backend);
    // izbor jezika u postavkama odmah menja i sam prozor postavki
    QObject::connect(&backend, &Backend::languagePreview, &app, [&app, &translator, &engine](const QString& lang) {
        wavei18n::installLanguage(app, translator, lang);
        engine.retranslate();
    });
    engine.load(QUrl(QStringLiteral("qrc:/ui/Main.qml")));
    if (engine.rootObjects().isEmpty()) return 1;
    auto* window = qobject_cast<QQuickWindow*>(engine.rootObjects().first());
    // otvori zadatu stranicu (testovi i snimci ekrana): WAVEWM_SETTINGS_PAGE=1 = Pozadina
    if (bool ok = false; window) {
        const int page = qEnvironmentVariableIntValue("WAVEWM_SETTINGS_PAGE", &ok);
        if (ok) QMetaObject::invokeMethod(window, "openPage", Q_ARG(QVariant, page));
    }
    QObject::connect(&server, &QLocalServer::newConnection, &app, [&server, window] {
        while (QLocalSocket* c = server.nextPendingConnection()) {
            QObject::connect(c, &QLocalSocket::disconnected, c, &QObject::deleteLater);
            if (!window) continue;
            window->show();
            window->raise();
            window->requestActivate();
            // WM: aktiviraj kao iz panela (vraća i minimizovan prozor, prebacuje radni prostor)
            const QString own = QCoreApplication::applicationDirPath() + QStringLiteral("/wavewm");
            const QString wm = QFileInfo(own).isExecutable() ? own : QStandardPaths::findExecutable(QStringLiteral("wavewm"));
            if (!wm.isEmpty())
                QProcess::startDetached(wm, {QStringLiteral("--ctl"), QStringLiteral("activate"), QString::number(window->winId())});
        }
    });
    return app.exec();
}
