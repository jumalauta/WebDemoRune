#!/bin/bash
# Makes an Android app (.apk) of a demo with the WebDemoRune player:
#   ./build-apk.sh [base dir] [out.apk]
# The base directory holds demo/ (index.html and its files) and webdemorune.xml, as next to
# the desktop players; it defaults to this folder. The app is named after webdemorune.xml's
# <title>. Output defaults to <base dir>/webdemorune.apk.
#
# Needs the Android SDK (build-tools and a platform, as Android Studio installs them), a JDK
# 17 or newer and zip.
#
# Environment:
#   ANDROID_HOME            the SDK, if not in Android Studio's usual place
#   ANDROID_PACKAGE         application id, unique for each demo: installing an app with the
#                           same id replaces the other (default: org.jumalauta.webdemorune.<title>)
#   ANDROID_VERSION_CODE    must grow with each update of an installed app (default: minutes
#                           since 1970)
#   ANDROID_VERSION_NAME    the version shown in the app's info (default: 1.0)
#   ANDROID_KEYSTORE        signing key store; updating an installed app needs the same key.
#   ANDROID_KEYSTORE_PASS   Default: the SDK's debug key (~/.android/debug.keystore, made if
#   ANDROID_KEY_ALIAS       missing), fine for sharing the APK but not for Google Play.
#   ANDROID_KEY_PASS
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
BASE=$(cd "${1:-$HERE}" && pwd)
OUT="${2:-$BASE/webdemorune.apk}"
case "$OUT" in /*) ;; *) OUT="$PWD/$OUT" ;; esac

[ -f "$BASE/demo/index.html" ] || { echo "No demo found: $BASE/demo/index.html is missing" >&2; exit 1; }
command -v zip >/dev/null || { echo "zip is needed" >&2; exit 1; }
# shellcheck source=android/sdk.sh
. "$HERE/sdk.sh"

XML=""
for f in "$BASE/webdemorune.xml" "$BASE/webdemoexe.xml" "$HERE/webdemorune.xml"; do
  if [ -f "$f" ]; then
    XML="$f"
    break
  fi
done
TITLE="WebDemoRune"
if [ -n "$XML" ]; then
  t=$(tr '\n' ' ' < "$XML" | sed -n 's|.*<title>\([^<]*\)</title>.*|\1|p' |
    sed -e 's/&lt;/</g' -e 's/&gt;/>/g' -e "s/&apos;/'/g" -e 's/&quot;/"/g' -e 's/&amp;/\&/g' |
    sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//')
  [ -n "$t" ] && TITLE="$t"
fi

if [ -n "${ANDROID_PACKAGE:-}" ]; then
  PACKAGE="$ANDROID_PACKAGE"
else
  part=$(printf '%s' "$TITLE" | tr '[:upper:]' '[:lower:]' | sed -e 's/[^a-z0-9]\{1,\}/_/g' -e 's/^_//' -e 's/_$//')
  case "$part" in "") part=demo ;; [0-9]*) part="d$part" ;; esac
  PACKAGE="org.jumalauta.webdemorune.$part"
fi
if ! grep -Eq '^[A-Za-z][A-Za-z0-9_]*(\.[A-Za-z][A-Za-z0-9_]*)+$' <<<"$PACKAGE"; then
  echo "Not a valid Android application id: $PACKAGE (set ANDROID_PACKAGE)" >&2
  exit 1
fi
VERSION_CODE="${ANDROID_VERSION_CODE:-$(($(date +%s) / 60))}"
VERSION_NAME="${ANDROID_VERSION_NAME:-1.0}"

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# The app's name as an Android string resource: XML escapes, then aapt2's own.
NAME_RES=$(printf '%s' "$TITLE" | sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g' \
  -e 's/\\/\\\\/g' -e "s/'/\\\\'/g" -e 's/"/\\"/g' -e 's/^\([@?]\)/\\\1/')
cp -R "$HERE/res" "$WORK/res"
mkdir -p "$WORK/res/values"
printf '<?xml version="1.0" encoding="utf-8"?>\n<resources>\n    <string name="app_name">%s</string>\n</resources>\n' \
  "$NAME_RES" > "$WORK/res/values/strings.xml"
sed "s/@PACKAGE@/$PACKAGE/g" "$HERE/AndroidManifest.xml" > "$WORK/AndroidManifest.xml"

"$BUILD_TOOLS/aapt2" compile --dir "$WORK/res" -o "$WORK/res.zip"
"$BUILD_TOOLS/aapt2" link -o "$WORK/app.apk" -I "$ANDROID_JAR" --manifest "$WORK/AndroidManifest.xml" \
  --min-sdk-version 26 --target-sdk-version 36 \
  --version-code "$VERSION_CODE" --version-name "$VERSION_NAME" "$WORK/res.zip"

# The demo goes in as assets, added with zip so that no file is skipped. Media and images are
# stored as they are: compressing them gains nothing, and stored files can be read from any
# offset (seeking in audio and video).
mkdir -p "$WORK/apk/assets/demo"
cp -R "$BASE/demo/." "$WORK/apk/assets/demo/"
if [ -n "$XML" ]; then cp "$XML" "$WORK/apk/assets/webdemorune.xml"; fi
cp "$HERE/check.js" "$WORK/apk/assets/webdemorune-check.js"
cp "$HERE/classes.dex" "$WORK/apk/classes.dex"
STORED=".mp3:.ogg:.oga:.opus:.m4a:.aac:.flac:.mp4:.m4v:.webm:.png:.jpg:.jpeg:.gif:.webp:.avif:.woff2:.glb:.ktx2:.basis:.zip:.gz"
(cd "$WORK/apk" && zip -qrX -n "$STORED" "$WORK/app.apk" classes.dex assets)

"$BUILD_TOOLS/zipalign" -P 16 -f 4 "$WORK/app.apk" "$WORK/aligned.apk"

if [ -n "${ANDROID_KEYSTORE:-}" ]; then
  KS="$ANDROID_KEYSTORE"
  KS_PASS="env:ANDROID_KEYSTORE_PASS"
  KEY_PASS="env:ANDROID_KEY_PASS"
  [ -n "${ANDROID_KEY_PASS:-}" ] || KEY_PASS="$KS_PASS"
  ALIAS="${ANDROID_KEY_ALIAS:?set ANDROID_KEY_ALIAS too}"
  : "${ANDROID_KEYSTORE_PASS:?set ANDROID_KEYSTORE_PASS too}"
else
  KS="$HOME/.android/debug.keystore"
  KS_PASS="pass:android"
  KEY_PASS="pass:android"
  ALIAS="androiddebugkey"
  if [ ! -f "$KS" ]; then
    mkdir -p "$HOME/.android"
    keytool -genkeypair -keystore "$KS" -storepass android -keypass android -alias "$ALIAS" \
      -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US" >/dev/null 2>&1
    echo "Made a debug signing key: $KS" >&2
  fi
fi
mkdir -p "$(dirname "$OUT")"
"$BUILD_TOOLS/apksigner" sign --ks "$KS" --ks-pass "$KS_PASS" --ks-key-alias "$ALIAS" --key-pass "$KEY_PASS" \
  --v4-signing-enabled false --out "$OUT" "$WORK/aligned.apk"
"$BUILD_TOOLS/apksigner" verify "$OUT"
echo "$OUT ($PACKAGE, \"$TITLE\", version $VERSION_NAME / $VERSION_CODE)"
