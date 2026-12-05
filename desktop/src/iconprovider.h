// desktop/src/iconprovider.h — image://icons/<ime-ili-putanja>: ikonice iz teme ili iz fajla.
#pragma once

#include <QQuickImageProvider>

class IconProvider : public QQuickImageProvider {
public:
    IconProvider() : QQuickImageProvider(QQuickImageProvider::Pixmap) {}
    QPixmap requestPixmap(const QString& id, QSize* size, const QSize& requestedSize) override;

    /// Postavi temu ikonica: iz GTK postavki, inače prva poznata koja je instalirana.
    static void pickIconTheme();
};
