#!/bin/sh
# Social preview / README zaglavlje (1280×640): tools/artwork/make_banner.sh  (treba ImageMagick, rsvg-convert, Inter)
set -eu
cd "$(dirname "$0")/../.."
out=data/branding
rsvg-convert -w 168 data/branding/wavewm.svg -o /tmp/wavewm-logo-168.png
convert data/wallpapers/wavewm-dusk.jpg -resize 1280x720^ -gravity south -crop 1280x640+0+0 +repage \
    \( -size 1280x640 gradient:'rgba(10,11,22,0.55)-rgba(10,11,22,0.05)' -rotate 90 -resize 1280x640! \) -compose over -composite \
    /tmp/wavewm-logo-168.png -gravity northwest -geometry +96+176 -compose over -composite \
    -font Inter-Bold -pointsize 92 -fill '#ffffff' -annotate +292+176 'WaveWM' \
    -font Inter-Regular -pointsize 30 -fill '#d6dcf5' -annotate +296+292 'A lightweight X11 window manager in Rust' \
    -font Inter-Regular -pointsize 24 -fill '#aab4dd' -annotate +296+340 'Themes · widgets · launcher · lock screen · settings app' \
    -font Inter-Medium -pointsize 20 -fill '#8b93bd' -annotate +98+560 'Rust · Qt 6 / QML · GPL-3.0-or-later' \
    -quality 92 "$out/social-preview.jpg"
echo "$out/social-preview.jpg"
