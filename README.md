# WebDemoRune

[![build](https://github.com/jumalauta/WebDemoRune/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/jumalauta/WebDemoRune/actions/workflows/release.yml?query=branch%3Amain)

Runs a WebGL/JavaScript demo as a native app on macOS, Windows, Linux and Android without Electron. It's a cross-platform take on [WebDemoExe](https://github.com/jumalauta/WebDemoExe).

- **Launcher:** a [Rune](https://github.com/anomalyco/rune) dialog with the title, a Fullscreen checkbox, window sizes, and Start and Quit buttons.
- **Player:** the system web view ([wry](https://github.com/tauri-apps/wry): WKWebView, WebView2 or WebKitGTK). It loads `demo/` from a loopback HTTP server, which supports byte ranges, and audio autoplays.
- **Quitting:** Escape quits, unless `<propagatekeys/>` is set. A URL hash of `webdemoexe_exit` also quits; jml-engine demos set it when they end.
- **Android:** no launcher; the demo plays once, fullscreen in landscape, in Android's system WebView, and the app closes when the demo ends, on Back, or when it leaves the screen. See [Android](#android).

## Compared

| | Zipped, without demo | macOS | Windows | Linux | Android |
| --- | --- | --- | --- | --- | --- |
| Electron 45 | 115–151 MB | Chromium, bundled | Chromium, bundled | Chromium, bundled | — |
| WebDemoExe | 0.4 MB | — | WebView2 | — | — |
| WebDemoRune | 0.8–1.1 MB, APK 25 KB | WKWebView | WebView2 | WebKitGTK | Android System WebView |

Each engine matches a familiar browser:
- **Chromium, WebView2 and Android System WebView:** Google Chrome, and Microsoft Edge, which WebView2 comes from.
- **WKWebView:** Safari.
- **WebKitGTK:** WebKit, Safari's engine, as in GNOME Web.

Electron ships the same Chromium version everywhere. The system web views update with the OS (WebView2 updates itself), so a demo should be tested in Chrome or Edge and in Safari. On Linux, audio and video go through the system's GStreamer codecs. WebDemoExe also needs the .NET Framework that ships with Windows.

## Release layout

| Platform | Zip contents |
| --- | --- |
| macOS | `WebDemoRune.app` (Apple Silicon); the demo goes in `Contents/Resources/{webdemorune.xml,demo/}` |
| Windows | `webdemorune.exe`, `webdemorune.xml`, `demo/` |
| Linux | `webdemorune`, `webdemorune.png` (icon), `webdemorune.xml`, `demo/`; needs WebKitGTK 4.1, GTK 3 and, on X11, libxkbcommon-x11 |
| Android | `build-apk.sh` and the player it packs with `webdemorune.xml` and `demo/` into an APK; see [Android](#android) |

jml-engine's `release-rune.sh` fills these in. The config and `demo/` are looked up next to the executable, then in the macOS bundle's `Contents/Resources`, then in the working directory.

## webdemorune.xml

It uses WebDemoExe's format, and `webdemoexe.xml` also works. An empty element such as `<autostart/>` means true. `<domain>` is ignored.

```xml
<webdemorune>
  <title>My Demo</title>
  <fullscreen>true</fullscreen>            <!-- launcher default -->
  <width>1920</width><height>1080</height> <!-- windowed size -->
  <autostart/>                             <!-- skip the launcher -->
  <propagatekeys/>                         <!-- Escape goes to the demo -->
  <devtools/>                              <!-- web inspector -->
  <allowrunninginsecurecontent/>           <!-- Windows only -->
  <port>0</port>                           <!-- 0 = any free port -->
</webdemorune>
```

## Command line

```text
webdemorune                                   launcher, or the demo with <autostart/>
webdemorune --play [--fullscreen|--windowed] [--size 1920x1080]
webdemorune --base DIR                        use DIR/webdemorune.xml and DIR/demo
webdemorune --check SECS [--visible]          load the demo headless; exit 0 if it ran cleanly
webdemorune --serve                           serve the demo for any browser
webdemorune --snap out.png [--scene NAME] [--settle]   render the launcher (--features full)
webdemorune --tree tree.json                  dump the launcher's element tree (--features full)
```

`--check` passes when the page loads a WebGL canvas without errors, failed requests or `console.error`. Under Xvfb, add `--visible` so that frames are drawn, and the check then also requires them.

## Android

An APK can't be edited like a folder, so the Android zip holds the compiled player (`classes.dex`, `AndroidManifest.xml`, `res/`) and `build-apk.sh`, which makes the APK: put the demo in `demo/`, set `<title>` (the app's name) in `webdemorune.xml` and run `./build-apk.sh`, or `./build-apk.sh DIR out.apk` for a `DIR` holding `demo/` and `webdemorune.xml`. jml-engine's `release-rune.sh` runs it for you.

- **Needs:** the Android SDK (build-tools and a platform, as Android Studio installs them), a JDK 17+ and `zip`. The app runs on Android 8.0 and newer.
- **Application id:** each demo needs its own, or installing one replaces another. It defaults to `org.jumalauta.webdemorune.<title>`; set `ANDROID_PACKAGE` to choose one.
- **Signing:** by default with the SDK's debug key (`~/.android/debug.keystore`, made if missing), which is fine for sharing an APK; updating an installed app needs the same key. Google Play needs your own key: `ANDROID_KEYSTORE`, `ANDROID_KEYSTORE_PASS`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASS`.
- **webdemorune.xml:** `<title>`, `<propagatekeys/>` (Escape on a keyboard goes to the demo) and `<devtools/>` (inspect with `chrome://inspect`) apply.
- **Serving:** the demo is served from the APK at `https://appassets.androidplatform.net/`, with byte ranges for video and audio, and needs no network permission.
- **Checking:** `adb shell am start -n <application id>/org.jumalauta.webdemorune.DemoActivity --es check 20` runs the demo in check mode; `adb logcat -s WebDemoRune` shows the page's state and `check passed` or `check FAILED`, judged as `--check` does.

## Building

Rust 1.99.1 is pinned in `rust-toolchain.toml`.

```sh
cargo test && cargo test --features full
scripts/build-macos.sh   # dist/webdemorune-macos.zip; ARCHS="aarch64 x86_64" for universal
scripts/build-linux.sh   # dist/webdemorune-linux.zip, built in Docker
cargo build --release && scripts/package.sh windows target/release/webdemorune.exe   # on Windows
scripts/build-android.sh # dist/webdemorune-android.zip; needs the Android SDK and a JDK 17+
scripts/android-check.sh # checks it on a running emulator or connected device
```

- **Icon:** the Jumalauta fist, from `packaging/icon.svg`. `scripts/make-icons.sh` regenerates the Windows, macOS, Linux and Android icons from it.
- **CI:** `.github/workflows/release.yml` builds and checks all four platforms, Android on an emulator. A `v*` tag publishes the zips and `SHA256SUMS`.

## Signing

Releases have no developer signature. The macOS app is ad hoc signed: without that seal, macOS calls a downloaded copy "damaged". Adding a demo breaks the seal, so `release-rune.sh` signs the finished app again (`codesign` on a Mac, [rcodesign](https://github.com/indygreg/apple-platform-rs) elsewhere).

- **macOS:** open the app with System Settings › Privacy & Security › Open Anyway, or run `xattr -dr com.apple.quarantine WebDemoRune.app`. With `CODESIGN_IDENTITY` set, `release-rune.sh` signs with a Developer ID instead.
- **Windows:** SmartScreen offers "Run anyway".
