#!/bin/bash
# Pakovanje: tri PKGBUILD-a (lokalni u korenu, AUR wavewm i wavewm-git) imaju iste zavisnosti i iste korake,
# verzija je ista kao u Cargo.toml, .SRCINFO je osvežen, a svaka deljena biblioteka koju programi traže
# (readelf NEEDED) dolazi iz nekog paketa u depends. Ne treba ni X server ni pacman.
#   BIN_DIRS="target/release build/settings build/desktop"  — gde su izgrađeni programi (za proveru biblioteka)
cd "$(dirname "$0")/.."
fail=0
check() { if eval "$2"; then echo "OK   $1"; else echo "FAIL $1"; fail=1; fi; }
P=(PKGBUILD packaging/aur/wavewm/PKGBUILD packaging/aur/wavewm-git/PKGBUILD)

for f in "${P[@]}"; do check "bash -n $f" "bash -n '$f'"; done

field() {   # field PKGBUILD IME → elementi niza, jedan po redu
    (startdir=$PWD; source "$1" >/dev/null 2>&1; eval "printf '%s\n' \"\${$2[@]}\"")
}
for k in depends optdepends backup license arch options; do
    a=$(field "${P[0]}" $k); b=$(field "${P[1]}" $k); c=$(field "${P[2]}" $k)
    check "isti $k u sva tri PKGBUILD-a" "[ \"\$a\" = \"\$b\" ] && [ \"\$b\" = \"\$c\" ]"
done
check "makedepends: git samo u -git paketu" \
    "[ \"\$(field ${P[0]} makedepends)\" = \"\$(field ${P[1]} makedepends)\" ] && [ \"\$(field ${P[2]} makedepends | grep -vx git)\" = \"\$(field ${P[1]} makedepends)\" ]"

# isti build/check/package (osim cd i putanja izgradnje u lokalnom)
body() { (startdir=$PWD; source "$1" >/dev/null 2>&1; declare -f "$2") | sed -E '1,2d; /^\s*(cd |_src |_cd;?$)/d; s#"\$srcdir"/?##g; s#\$srcdir/##g; s#"\$srcdir/target"#target#g; s#"(target|build/[a-z]+)"#\1#g'; }
for fn in build check package; do
    a=$(body "${P[0]}" $fn); b=$(body "${P[1]}" $fn); c=$(body "${P[2]}" $fn)
    check "isti $fn() u sva tri PKGBUILD-a" "[ \"\$a\" = \"\$b\" ] && [ \"\$b\" = \"\$c\" ]"
done

ver=$(grep -Po '^version\s*=\s*"\K[^"]+' Cargo.toml | head -1 | sed -E 's/-//; s/(alpha|beta|rc)\./\1/')
check "pkgver = verzija iz Cargo.toml ($ver)" "[ \"\$(field ${P[0]} pkgver)\" = $ver ] && [ \"\$(field ${P[1]} pkgver)\" = $ver ]"
check "pkgver -git paketa počinje verzijom ($ver.r…)" "field ${P[2]} pkgver | grep -q '^$ver\.r'"
check "wavewm.install je isti u sva tri" "cmp -s wavewm.install packaging/aur/wavewm/wavewm.install && cmp -s wavewm.install packaging/aur/wavewm-git/wavewm.install"
for d in packaging/aur/wavewm packaging/aur/wavewm-git; do
    tmp=$(mktemp -d); cp "$d/PKGBUILD" "$tmp/"; tools/packaging/srcinfo.sh "$tmp"
    check "$d/.SRCINFO je osvežen" "cmp -s '$tmp/.SRCINFO' '$d/.SRCINFO'"
    rm -rf "$tmp"
done

# svaki fajl koji package() instalira iz izvora postoji
for src in $(body "${P[1]}" package | grep -oE '(packaging|data|docs)/[^ ";]+|README.md|CHANGELOG.md|LICENSE' | sort -u); do
    check "postoji $src" "ls $src >/dev/null 2>&1"
done

# deljene biblioteke → Arch paketi (ako su programi izgrađeni)
declare -A LIB=(
  [libc]=glibc [libm]=glibc [ld-linux-x86-64]=glibc [ld-linux-aarch64]=glibc [libgcc_s]=gcc-libs [libstdc++]=gcc-libs
  [libcairo]=cairo [libpango-1.0]=pango [libpangocairo-1.0]=pango [libglib-2.0]=glib2 [libgobject-2.0]=glib2
  [libgio-2.0]=glib2 [libfontconfig]=fontconfig [libxcb]=libxcb [libX11]=libx11
  [libQt6Core]=qt6-base [libQt6Gui]=qt6-base [libQt6Network]=qt6-base
  [libQt6Qml]=qt6-declarative [libQt6Quick]=qt6-declarative [libQt6QuickControls2]=qt6-declarative
  [libpolkit-agent-1]=polkit [libpolkit-gobject-1]=polkit
)
deps=" $(field "${P[1]}" depends | tr '\n' ' ') "
BIN_DIRS=${BIN_DIRS:-"target/release build/settings build/desktop"}
nbin=0
for d in $BIN_DIRS; do
    for b in "$d"/wavewm*; do
        [ -f "$b" ] && [ -x "$b" ] && [ "$(head -c4 "$b" | tail -c3)" = ELF ] || continue
        nbin=$((nbin + 1))
        for so in $(readelf -d "$b" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p'); do
            base=${so%%.so*}; pkg=${LIB[$base]:-}
            if [ -z "$pkg" ]; then echo "FAIL $(basename "$b"): $so nije u tabeli LIB (dodaj paket u depends i u tabelu)"; fail=1
            elif [[ $deps != *" $pkg "* ]]; then echo "FAIL $(basename "$b"): $so → $pkg nije u depends"; fail=1; fi
        done
    done
done
[ $nbin -gt 0 ] && echo "OK   biblioteke $nbin programa su pokrivene paketima iz depends" || echo "SKIP biblioteke (programi nisu izgrađeni u $BIN_DIRS)"
# biblioteke koje se učitavaju tek pri radu (dlopen), pa ih readelf ne vidi
for p in pam libxcursor libxi libxkbcommon-x11 qt6-svg; do check "depends ima $p (dlopen/plugin)" "[[ \"\$deps\" == *' $p '* ]]"; done

echo; [ $fail = 0 ] && echo "ALL OK" || echo "IMA GREŠAKA"
exit $fail
