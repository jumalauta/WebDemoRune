#!/bin/bash
# Builds the Android player and packages dist/webdemorune-android.zip: the compiled player
# and android/build-apk.sh, which makes an app of a demo with it.
# Needs the Android SDK and a JDK 17 or newer (see android/sdk.sh).
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=android/sdk.sh
. android/sdk.sh

OUT=target/android
rm -rf "$OUT"
mkdir -p "$OUT/classes" "$OUT/dex"
# Java 11 bytecode against the platform's API; d8 turns it into Android's dex format.
find android/src -name '*.java' > "$OUT/sources.txt"
javac -source 11 -target 11 -Xlint:-options -Xlint:deprecation -encoding UTF-8 \
  -classpath "$ANDROID_JAR" -d "$OUT/classes" @"$OUT/sources.txt"
find "$OUT/classes" -name '*.class' > "$OUT/classes.txt"
"$BUILD_TOOLS/d8" --release --min-api 26 --lib "$ANDROID_JAR" --output "$OUT/dex" @"$OUT/classes.txt"
echo "$(wc -c < "$OUT/dex/classes.dex") bytes of dex"

scripts/package.sh android "$OUT/dex/classes.dex" dist
