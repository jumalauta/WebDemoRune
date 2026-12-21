#!/bin/bash
# Lays out and zips one platform's runtime release:
#   scripts/package.sh <macos|windows|linux> <built binary> [out dir, default dist]
# producing <out>/webdemorune-<platform>/ and <out>/webdemorune-<platform>.zip.
# A demo release (see jml-engine-webgl's release-rune.sh) replaces the demo/ folder.
set -euo pipefail

PLATFORM="$1"
BINARY="$2"
OUT="${3:-dist}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
NAME="webdemorune-${PLATFORM}"
STAGE="${OUT}/${NAME}"

rm -rf "$STAGE" "${OUT}/${NAME}.zip"
mkdir -p "$STAGE"

case "$PLATFORM" in
  macos)
    APP="$STAGE/WebDemoRune.app/Contents"
    mkdir -p "$APP/MacOS" "$APP/Resources/demo"
    cp "$BINARY" "$APP/MacOS/webdemorune"
    sed -e "s/@NAME@/WebDemoRune/g" -e "s/@BUNDLE_ID@/fi.jumalauta.webdemorune/g" -e "s/@VERSION@/${VERSION}/g" \
      "$ROOT/packaging/Info.plist" > "$APP/Info.plist"
    cp "$ROOT/packaging/AppIcon.icns" "$APP/Resources/AppIcon.icns"
    RES="$APP/Resources"
    ;;
  windows)
    cp "$BINARY" "$STAGE/webdemorune.exe"
    RES="$STAGE"
    ;;
  linux)
    cp "$BINARY" "$STAGE/webdemorune"
    cp "$ROOT/packaging/icon.png" "$STAGE/webdemorune.png"
    RES="$STAGE"
    ;;
  *)
    echo "unknown platform: $PLATFORM (macos, windows or linux)" >&2
    exit 1
    ;;
esac

chmod +x "$BINARY" 2>/dev/null || true
mkdir -p "$RES/demo"
cp "$ROOT/packaging/webdemorune.xml" "$RES/webdemorune.xml"
cp "$ROOT/packaging/demo-placeholder.html" "$RES/demo/index.html"
sed -e "s/@VERSION@/${VERSION}/g" -e "s/@PLATFORM@/${PLATFORM}/g" "$ROOT/packaging/README.txt" > "$STAGE/README.txt"
find "$STAGE" -name webdemorune -type f -exec chmod 755 {} +

if [ "$PLATFORM" = macos ]; then
  # Seal the bundle with an ad-hoc signature: without it a downloaded copy is "damaged".
  codesign --force --sign - "$STAGE/WebDemoRune.app"
  codesign --verify --strict "$STAGE/WebDemoRune.app"
fi

if command -v zip >/dev/null; then
  # -y keeps symlinks, -X drops macOS extended attributes; unix permissions are kept.
  (cd "$OUT" && zip -qryX "${NAME}.zip" "$NAME")
else
  # Windows runners' Git Bash has no zip, but 7-Zip.
  (cd "$OUT" && 7z a -tzip -r "${NAME}.zip" "$NAME" >/dev/null)
fi
echo "${OUT}/${NAME}.zip"
