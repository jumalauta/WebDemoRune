WebDemoRune @VERSION@ (android)
https://github.com/jumalauta/webdemorune

Makes an Android app of a WebGL/JavaScript demo: the demo plays once, fullscreen, in
Android's system WebView (Chromium), and the app closes when the demo ends, on Back
or Escape, or when the app leaves the screen.

Put your demo (index.html and its files) in the demo folder, set its <title> in
webdemorune.xml (the app's name), then run
  ./build-apk.sh
to get webdemorune.apk. ./build-apk.sh <dir> <out.apk> takes the demo/ folder and
webdemorune.xml from another directory. The script's header lists the settings:
application id, version and signing key.

Needs the Android SDK (build-tools and a platform: Android Studio installs both),
a JDK 17 or newer and zip. The app runs on Android 8.0 or newer.

Installing: adb install webdemorune.apk, or open the file on the device and allow
installing apps from that source. By default the app is signed with the SDK's debug
key, which is fine for sharing an APK; Google Play needs your own key.

Testing without watching: adb shell am start -n <application id>/org.jumalauta.webdemorune.DemoActivity --es check 20
then adb logcat -s WebDemoRune shows the page's state and "check passed" or "check FAILED".
