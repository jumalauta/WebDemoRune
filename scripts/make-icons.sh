#!/bin/bash
# Regenerates the app icons in packaging/ from packaging/icon.svg:
#   icon.ico       Windows, embedded in webdemorune.exe (16-256 px)
#   AppIcon.icns   macOS bundle icon (16-1024 px, with Apple's ~10% margin)
#   icon.png       Linux, shipped in the zip for .desktop files (256 px)
#   icon-64.rgba   Linux player window icon, raw 64x64 RGBA pixels
# Needs Docker (librsvg, ImageMagick, Pillow) and, for the .icns, macOS's iconutil.
set -euo pipefail
cd "$(dirname "$0")/../packaging"

docker run --rm -v "$PWD":/p -w /p ubuntu:24.04 bash -c '
  set -euo pipefail
  apt-get update -qq >/dev/null
  apt-get install -y -qq --no-install-recommends librsvg2-bin imagemagick python3-pil >/dev/null
  t=$(mktemp -d)
  for s in 16 24 32 48 64 128 256; do rsvg-convert -w $s -h $s icon.svg -o $t/$s.png; done
  convert $t/{16,24,32,48,64,128,256}.png icon.ico
  cp $t/256.png icon.png
  python3 -I -c "from PIL import Image; open(\"icon-64.rgba\", \"wb\").write(Image.open(\"$t/64.png\").convert(\"RGBA\").tobytes())"
  # macOS: the artwork fills 80% of the canvas
  sed "s/viewBox=\"[^\"]*\"/viewBox=\"-8.25 117.135 761.35 761.35\"/" icon.svg > $t/mac.svg
  mkdir -p iconset.tmp
  for s in 16 32 128 256 512; do
    rsvg-convert -w $s -h $s $t/mac.svg -o iconset.tmp/icon_${s}x${s}.png
    rsvg-convert -w $((s*2)) -h $((s*2)) $t/mac.svg -o iconset.tmp/icon_${s}x${s}@2x.png
  done
  chown -R '"$(id -u):$(id -g)"' icon.ico icon.png icon-64.rgba iconset.tmp
'
mv iconset.tmp AppIcon.iconset
iconutil -c icns AppIcon.iconset -o AppIcon.icns
rm -rf AppIcon.iconset
ls -l icon.ico icon.png icon-64.rgba AppIcon.icns
