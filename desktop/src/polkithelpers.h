// desktop/src/polkithelpers.h — delovi wavewm-polkit bez polkita (testiraju se u desktop_tests).
#pragma once

#include <QMap>
#include <QString>
#include <QStringList>
#include <QVariantMap>

namespace polkithelpers {

struct Identity {
    QString key;       // "unix-user:alen" (polkit_identity_to_string)
    QString user;      // "alen"
    QString display;   // "Alen Petrović (alen)" ili "alen"
    uint uid = 0;
    QString name;      // puno ime (GECOS) ili korisničko ime — veliki natpis na kartici
    QString avatar;    // putanja slike korisnika ili ""
};

/// Redosled ponude: trenutni korisnik prvi, root poslednji, ostali po imenu.
QList<Identity> orderIdentities(QList<Identity> ids, uint currentUid);

/// Šta traži lozinku, da korisnik ne kuca naslepo: komandna linija iz pkexec-a, inače program
/// procesa koji traži (polkit.subject-pid / polkit.caller-pid → /proc/PID/cmdline). `procRoot` za testove.
QString callerDescription(const QMap<QString, QString>& details, const QString& procRoot = QStringLiteral("/proc"));

/// Poruka PAM-a / polkita na srpskom kad je poznata (inače original).
QString translatePrompt(const QString& prompt);

/// Boje teme kao u wavewm-desktop: ime iz appearance.toml (`theme`) ili config.toml ([theme] name),
/// slojevi themes.toml (kasniji nadjačava raniji).
QVariantMap themeColors(const QString& appearancePath, const QStringList& themeFiles);
QVariantMap themeColorsNamed(QString name, const QStringList& themeFiles);   // isto, za poznato ime teme
QStringList defaultThemeFiles();
QString defaultAppearancePath();

/// Slika korisnika kao u wavewm-lock: ~/.face, ~/.face.icon, /var/lib/AccountsService/icons/<user>; "" ako je nema.
QString avatarPath(const QString& user, const QString& home,
                   const QString& accountsDir = QStringLiteral("/var/lib/AccountsService/icons"));

}  // namespace polkithelpers
