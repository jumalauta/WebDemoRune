# shellcheck shell=bash
# Finds the Android SDK and a JDK; sourced by build-apk.sh and scripts/build-android.sh.
# Sets BUILD_TOOLS (a build-tools directory), ANDROID_JAR (a platform's android.jar) and puts
# a JDK 17 or newer first on PATH.

android_sdk_fail() {
  echo "$1" >&2
  echo "Install Android Studio, or the SDK command-line tools with build-tools and a platform." >&2
  exit 1
}

ANDROID_SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [ -z "$ANDROID_SDK" ]; then
  for d in "$HOME/Library/Android/sdk" "$HOME/Android/Sdk" "${LOCALAPPDATA:-/nonexistent}/Android/Sdk"; do
    if [ -d "$d/build-tools" ]; then
      ANDROID_SDK="$d"
      break
    fi
  done
fi
[ -n "$ANDROID_SDK" ] || android_sdk_fail "No Android SDK found: set ANDROID_HOME."

BUILD_TOOLS=""
for d in "$ANDROID_SDK"/build-tools/*/; do
  [ -x "${d}aapt2" ] && [ -x "${d}zipalign" ] && BUILD_TOOLS="${d%/}"
done
[ -n "$BUILD_TOOLS" ] || android_sdk_fail "No build-tools with aapt2 in $ANDROID_SDK/build-tools."

ANDROID_JAR=$(find "$ANDROID_SDK/platforms" -maxdepth 2 -name android.jar 2>/dev/null |
  sed 's|.*/android-\([0-9][0-9]*\)[^/]*/android.jar$|\1 &|' | sort -n | tail -1 | cut -d' ' -f2-)
[ -n "$ANDROID_JAR" ] || android_sdk_fail "No platform (android.jar) in $ANDROID_SDK/platforms."

# A JDK 17+: JAVA_HOME, then Android Studio's own, then java on PATH.
android_java_major() {
  "$1" -version 2>&1 | sed -n 's/.* version "\([0-9]*\)\.\{0,1\}.*/\1/p' | head -1
}
for jdk in "${JAVA_HOME:-}" "/Applications/Android Studio.app/Contents/jbr/Contents/Home" \
  "$HOME/Applications/Android Studio.app/Contents/jbr/Contents/Home" "/opt/android-studio/jbr"; do
  if [ -n "$jdk" ] && [ -x "$jdk/bin/java" ] && [ "$(android_java_major "$jdk/bin/java")" -ge 17 ] 2>/dev/null; then
    export JAVA_HOME="$jdk"
    export PATH="$jdk/bin:$PATH"
    break
  fi
done
command -v java >/dev/null || android_sdk_fail "No Java found: install a JDK 17 or newer, or set JAVA_HOME."
[ "$(android_java_major java)" -ge 17 ] 2>/dev/null || android_sdk_fail "Java 17 or newer is needed: set JAVA_HOME."
