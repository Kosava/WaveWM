# Maintainer: Kosava <https://github.com/Kosava>
#
# Builds the WaveWM checkout this file is in (for development and for installing from a clone):
#     git clone https://github.com/Kosava/WaveWM.git && cd WaveWM && makepkg -si
# The version comes from Cargo.toml. The AUR packages are in packaging/aur/ (wavewm: release tarball,
# wavewm-git: latest main). With rustup instead of the `rust` package: makepkg -si --nodeps
# (or install rustup, which also provides `cargo`).

pkgname=wavewm
pkgver=0.3.0
pkgrel=1
pkgdesc="Lightweight X11 window manager in Rust with a settings app, desktop widgets, launcher, lock screen and notifications"
arch=('x86_64' 'aarch64')
url="https://github.com/Kosava/WaveWM"
license=('GPL-3.0-or-later')
# Former project name: LinuxWM. This package replaces it; settings move over automatically
# (~/.config/linuxwm → ~/.config/wavewm).
provides=('linuxwm')
conflicts=('linuxwm')
replaces=('linuxwm')
depends=(
    'gcc-libs' 'glibc'
    'cairo' 'pango' 'glib2' 'fontconfig'           # drawing: WM, lock screen, notifications, capture dialog
    'libxcb' 'libx11' 'libxcursor' 'libxi' 'libxkbcommon-x11'   # X11 (wavewm-capture loads the last three at run time)
    'qt6-base' 'qt6-declarative'                    # wavewm-settings, -desktop, -menu, -polkit (Qt 6 + QML)
    'qt6-svg'                                       # SVG icons (Papirus, Adwaita, …) on the desktop and in the menu
    'pam'                                           # wavewm-lock: password check (libpam is loaded at run time)
    'polkit'                                        # wavewm-polkit (libpolkit-agent-1)
    'dbus'                                          # wavewm-notify: org.freedesktop.Notifications
    'xorg-xprop'                                    # the settings app tells the WM to reload
    'xorg-xinput' 'xorg-setxkbmap'                  # mouse (libinput) and keyboard layout settings
    'curl'                                          # weather (Open-Meteo) for the launcher and the widget
    'xdg-utils'                                     # xdg-open: opening files from the desktop
    'procps-ng'                                     # pgrep/pkill: the WM starts and stops wavewm-desktop
    'hicolor-icon-theme'                            # wavewm.svg application icon
    'wavepanel-qt'                                  # the panel (taskbar, tray, menu), started from the default autostart
)
optdepends=(
    'xorg-server: the X server for the session'
    'xorg-xinit: startx (without a display manager)'
    'xorg-server-xephyr: try WaveWM in a window without logging out'
    'picom: transparency and shadows'
    'xss-lock: lock on screen blank and suspend (xss-lock -- wavewm-lock)'
    'ffmpeg: screen recording (Ctrl+Print, wavewm --record)'
    'xclip: copy screenshots to the clipboard ([screenshot] copy = true)'
    'qt6ct: Qt application theme (Settings → Qt and GTK)'
    'kvantum: Kvantum style for Qt applications'
    'qt6-imageformats: WebP wallpaper thumbnails in Settings'
    'papirus-icon-theme: recommended icon theme'
    'adwaita-icon-theme: icon theme fallback'
    'inter-font: recommended UI font'
    'noto-fonts-emoji: colored weather symbols when the icon theme has none'
    'libcanberra: sound at the end of a Pomodoro phase (or paplay from libpulse)'
    'sound-theme-freedesktop: the "complete" sound for Pomodoro'
    'libnotify: notify-send for scripts (wavewm-notify --send works without it)'
    'network-manager-applet: nm-applet in autostart'
)
makedepends=('cargo' 'cmake' 'pkgconf')
backup=('etc/pam.d/wavewm-lock')
install=wavewm.install
options=('!lto')
source=()
sha256sums=()

_src() {
    if [ ! -f "$startdir/Cargo.toml" ] || [ ! -d "$startdir/crates" ]; then
        echo "ERROR: run makepkg from the root of the WaveWM checkout (where Cargo.toml and crates/ are)." >&2
        return 1
    fi
    cd "$startdir"
}

pkgver() {
    _src || return 1
    # [workspace.package] version; pacman does not allow "-": 0.4.0-beta.1 → 0.4.0beta1 (still sorts before 0.4.0)
    grep -Po '^version\s*=\s*"\K[^"]+' Cargo.toml | head -1 | sed -E 's/-//; s/(alpha|beta|rc)\./\1/'
}

prepare() {
    _src || return 1
    export RUSTUP_TOOLCHAIN=stable
    cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
    _src || return 1
    # build output goes to $srcdir, so the checkout stays clean
    export RUSTUP_TOOLCHAIN=stable
    export CARGO_TARGET_DIR="$srcdir/target"
    cargo build --frozen --release -p wm-core -p wm-capture -p wm-lock -p wm-notify

    # Qt 6 / QML programs; CMAKE_BUILD_TYPE=None keeps makepkg's CFLAGS/CXXFLAGS
    cmake -S settings -B "$srcdir/build/settings" -DCMAKE_BUILD_TYPE=None -DCMAKE_INSTALL_PREFIX=/usr
    cmake --build "$srcdir/build/settings"
    cmake -S desktop -B "$srcdir/build/desktop" -DCMAKE_BUILD_TYPE=None -DCMAKE_INSTALL_PREFIX=/usr \
        -DWAVEWM_REQUIRE_POLKIT=ON
    cmake --build "$srcdir/build/desktop"
}

check() {
    _src || return 1
    export RUSTUP_TOOLCHAIN=stable
    export CARGO_TARGET_DIR="$srcdir/target"
    cargo test --frozen --release --workspace --exclude wm-capture
    QT_QPA_PLATFORM=offscreen "$srcdir/build/settings"/settings_tests
    QT_QPA_PLATFORM=offscreen "$srcdir/build/desktop"/desktop_tests
}

package() {
    _src || return 1
    install -Dm755 -t "$pkgdir/usr/bin" \
        "$srcdir"/target/release/wavewm "$srcdir"/target/release/wavewm-capture \
        "$srcdir"/target/release/wavewm-lock "$srcdir"/target/release/wavewm-notify
    DESTDIR="$pkgdir" cmake --install "$srcdir/build/settings"
    DESTDIR="$pkgdir" cmake --install "$srcdir/build/desktop"

    # session
    install -Dm755 packaging/wavewm-session "$pkgdir/usr/bin/wavewm-session"
    install -Dm644 packaging/wavewm.desktop "$pkgdir/usr/share/xsessions/wavewm.desktop"
    install -Dm644 packaging/wavewm-lock.pam "$pkgdir/etc/pam.d/wavewm-lock"

    # default language for installers (Calamares) and distribution images
    install -Dm755 packaging/wavewm-set-default-language "$pkgdir/usr/bin/wavewm-set-default-language"
    install -Dm644 packaging/calamares/shellprocess@wavewm-language.conf \
        "$pkgdir/usr/share/wavewm/calamares/shellprocess@wavewm-language.conf"

    # themes shared by the WM, the panel and the settings app; artwork
    install -Dm644 data/themes.toml "$pkgdir/usr/share/wavewm/themes.toml"
    install -Dm644 data/branding/wavewm.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/wavewm.svg"
    install -Dm644 -t "$pkgdir/usr/share/backgrounds/wavewm" data/wallpapers/*.jpg

    # documentation and license
    install -Dm644 -t "$pkgdir/usr/share/doc/wavewm" README.md CHANGELOG.md docs/WaveWM.md
    install -Dm644 packaging/calamares/README.md "$pkgdir/usr/share/doc/wavewm/calamares.md"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"

    # old name: scripts and WavePanel configs that call `linuxwm-lock` keep working
    ln -s wavewm-lock "$pkgdir/usr/bin/linuxwm-lock"
}
