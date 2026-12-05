#!/bin/bash
# srcinfo.sh DIR — napiše DIR/.SRCINFO iz DIR/PKGBUILD (isti raspored polja kao `makepkg --printsrcinfo`).
# Na Arch-u je pravi alat i dalje:  cd DIR && makepkg --printsrcinfo > .SRCINFO
# Ovo postoji da bi .SRCINFO u repou mogao da se osveži i proveri (tests/packaging_check.sh) i bez pacman-a.
set -eu
dir=$1
(
    cd "$dir"
    # shellcheck disable=SC1091
    source ./PKGBUILD
    out() { local k=$1; shift; local v; for v in "$@"; do printf '\t%s = %s\n' "$k" "$v"; done; }
    printf 'pkgbase = %s\n' "$pkgname"
    out pkgdesc "$pkgdesc"
    out pkgver "$pkgver"
    out pkgrel "$pkgrel"
    out url "$url"
    [ -n "${install:-}" ] && out install "$install"
    out arch "${arch[@]}"
    out license "${license[@]}"
    out makedepends "${makedepends[@]}"
    out depends "${depends[@]}"
    out optdepends "${optdepends[@]}"
    out provides "${provides[@]}"
    out conflicts "${conflicts[@]}"
    [ -n "${replaces+x}" ] && out replaces "${replaces[@]}"
    out options "${options[@]}"
    out backup "${backup[@]}"
    out source "${source[@]}"
    out sha256sums "${sha256sums[@]}"
    printf '\npkgname = %s\n' "$pkgname"
) > "$dir/.SRCINFO"
