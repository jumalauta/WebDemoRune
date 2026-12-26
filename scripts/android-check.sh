#!/bin/bash
# Checks the Android player on a running emulator or connected device, as the desktop CI checks
# do: builds apps of the test fixtures and the placeholder page, installs them and runs each in
# check mode, reading the verdict from logcat.
#   scripts/android-check.sh            (after scripts/build-android.sh)
# With several devices attached, pick one with ANDROID_SERIAL.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=android/sdk.sh
. android/sdk.sh
ADB="$ANDROID_SDK/platform-tools/adb"
[ -x "$ADB" ] || ADB=adb

RT=dist/webdemorune-android
OUT=target/android/apk
mkdir -p "$OUT"
for app in webgl quit placeholder; do
  base="tests/fixtures/$app"
  [ "$app" = placeholder ] && base="$RT"
  ANDROID_PACKAGE="org.jumalauta.webdemorune.test_$app" "$RT/build-apk.sh" "$base" "$OUT/$app.apk" | tail -1
  "$ADB" install -r "$OUT/$app.apk" >/dev/null
done
# Android explains immersive mode in a dialog the first time an app hides the system bars.
"$ADB" shell settings put secure immersive_mode_confirmations confirmed

# Runs a fixture's app in check mode and prints its WebDemoRune log; fails if no verdict comes.
run_check() {
  local app="$1" seconds="$2" log
  "$ADB" shell am force-stop "org.jumalauta.webdemorune.test_$app"
  "$ADB" logcat -c
  "$ADB" shell am start -W -n "org.jumalauta.webdemorune.test_$app/org.jumalauta.webdemorune.DemoActivity" \
    --es check "$seconds" >/dev/null
  for _ in $(seq 1 $((seconds + 60))); do
    log=$("$ADB" logcat -d -s WebDemoRune:V)
    if grep -q "check \(passed\|FAILED\)" <<<"$log"; then
      echo "$log" | grep -v "^---" | sed "s/^/  [$app] /"
      return 0
    fi
    sleep 1
  done
  echo "$log" | grep -v "^---" | sed "s/^/  [$app] /"
  echo "$app: no check result in $((seconds + 60)) s" >&2
  return 1
}

fail=0
echo "WebGL page loads and draws"
log=$(run_check webgl 10) && echo "$log"
grep -q "check passed" <<<"$log" || { echo "FAIL: webgl"; fail=1; }

echo "A page ending with WebDemoExe's exit signal quits"
log=$(run_check quit 30) && echo "$log"
grep -q "check passed (the page asked to quit)" <<<"$log" || { echo "FAIL: quit"; fail=1; }

echo "The check fails on the placeholder page (no WebGL)"
log=$(run_check placeholder 5) && echo "$log"
grep -q "check FAILED" <<<"$log" || { echo "FAIL: placeholder passed"; fail=1; }

[ "$fail" = 0 ] && echo "android checks passed"
exit "$fail"
