// wavewm-menu — mali meni desnog klika na radnoj površini. Pokreće ga WM (klik na prazan root)
// ili wavewm-desktop (klik preko pozadine); zatvara se čim se nešto izabere ili klikne van njega.
#include <algorithm>

#include <QCursor>
#include <QGuiApplication>
#include <QProcess>
#include <QQmlApplicationEngine>

#include "../../common/i18n.h"
#include <QQmlContext>
#include <QQuickStyle>
#include <QRegion>
#include <QScreen>
#include <QWindow>

#include "desktopentry.h"
#include "iconprovider.h"
#include "menuitems.h"
#include "../../common/version_flag.h"

class MenuBackend : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantList items READ items CONSTANT)
public:
    explicit MenuBackend(const QList<menuitems::Item>& i) : m_items(menuitems::toVariant(i)) {}
    QVariantList items() const { return m_items; }
    Q_INVOKABLE void run(const QString& command) {
        QProcess::startDetached(QStringLiteral("sh"), {QStringLiteral("-c"), command});
        QGuiApplication::quit();
    }
    Q_INVOKABLE QPoint cursor() const { return QCursor::pos(); }
    Q_INVOKABLE QRect screenGeometry() const {
        const QScreen* s = QGuiApplication::screenAt(QCursor::pos());
        return s ? s->availableGeometry() : QRect(0, 0, 1280, 800);
    }
    /// Prozor menija pokriva i prazan prostor između otvorenih podmenija: maska (XShape) ostavlja
    /// vidljive samo kolone, pa radi i bez kompozitora. `rects` = [{x, y, w, h}] u koordinatama prozora.
    Q_INVOKABLE void setMask(QWindow* w, const QVariantList& rects) {
        if (!w) return;
        QRegion r;
        for (const QVariant& v : rects) {
            const QVariantMap m = v.toMap();
            r += QRect(m.value(QStringLiteral("x")).toInt(), m.value(QStringLiteral("y")).toInt(),
                       m.value(QStringLiteral("w")).toInt(), m.value(QStringLiteral("h")).toInt());
        }
        w->setMask(r);
    }
private:
    QVariantList m_items;
};

int main(int argc, char* argv[]) {
    if (wavewmHandleVersionFlag(argc, argv, "wavewm-menu", "desktop right-click menu (started by wavewm)")) return 0;
    QGuiApplication app(argc, argv);
    wavei18n::PoTranslator translator;
    wavei18n::install(app, translator);
    app.setApplicationName(QStringLiteral("wavewm-menu"));
    QQuickStyle::setStyle(QStringLiteral("Basic"));
    // `--entry "Naziv|komanda"` (ponovljivo; "-" je separator) zamjenjuje stavke iz menu.toml,
    // npr. meni desnog klika na ikonicu.
    QStringList entries;
    const QStringList args = app.arguments();
    for (int i = 1; i + 1 < args.size(); ++i)
        if (args[i] == QLatin1String("--entry")) entries << args[++i];
    const QList<menuitems::Item> items = entries.isEmpty()
        ? menuitems::load(menuitems::defaultPath(), menuitems::appearancePath()) : menuitems::parse(entries);
    const QList<menuitems::Item> base = items.isEmpty() ? menuitems::defaults() : items;
    // @kategorije / @programi: programi po kategorijama (čitaju se pri svakom otvaranju, kao Openbox pipe meni)
    const bool needsApps = std::any_of(base.begin(), base.end(), [](const menuitems::Item& i) { return !i.special.isEmpty(); });
    MenuBackend backend(needsApps ? menuitems::expandSpecials(base, desktopentry::installed()) : base);
    IconProvider::pickIconTheme();
    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("icons"), new IconProvider);
    engine.rootContext()->setContextProperty(QStringLiteral("backend"), &backend);
    // Qt.quit() iz QML-a (Esc, klik van menija) mora stvarno ugasiti program
    QObject::connect(&engine, &QQmlEngine::quit, &app, &QCoreApplication::quit, Qt::QueuedConnection);
    engine.load(QUrl(QStringLiteral("qrc:/ui/Menu.qml")));
    if (engine.rootObjects().isEmpty()) return 1;
    return app.exec();
}

#include "menu_main.moc"
