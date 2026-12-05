// Prelazak sa LinuxWM na WaveWM za Qt programe: ako postoji stari ~/.config/linuxwm (ili state/share/cache), a novi
// ne, pozove se `wavewm --migrate` (jedna implementacija, u Rustu: crates/wm-config/src/migrate.rs).
#pragma once
#include <QDir>
#include <QFileInfo>
#include <QProcess>
#include <QStandardPaths>

namespace wavemigrate {

inline void ensure() {
    const QString home = QDir::homePath();
    auto base = [&](const char* var, const char* def) {
        const QString v = qEnvironmentVariable(var);
        return v.isEmpty() ? home + u'/' + QLatin1String(def) : v;
    };
    for (const QString& b : {base("XDG_CONFIG_HOME", ".config"), base("XDG_STATE_HOME", ".local/state"),
                             base("XDG_DATA_HOME", ".local/share"), base("XDG_CACHE_HOME", ".cache")}) {
        const QFileInfo old(b + QStringLiteral("/linuxwm"));
        if (old.isDir() && !old.isSymLink() && !QFileInfo::exists(b + QStringLiteral("/wavewm"))) {
            QProcess::execute(QStringLiteral("wavewm"), {QStringLiteral("--migrate")});
            return;
        }
    }
}

}  // namespace wavemigrate
