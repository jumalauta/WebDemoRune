# WebDemoRune

Run a WebGL/JavaScript demo as a native app on macOS, Windows and Linux, without Electron. It follows [WebDemoExe](https://github.com/jumalauta/WebDemoExe), which does the same for Windows.

- **Launcher dialog in [Rune](https://github.com/anomalyco/rune).** It shows the demo title, a Fullscreen checkbox, a window size (WebDemoExe only lists this as an idea), and Start/Quit buttons. Tab moves between controls and Enter or Space presses one.
- **Small.** Releases use Rune's lean flat-core runtime, which draws straight on Metal, DX12 or Vulkan with system fonts. The whole app is about 1.7 MB (macOS) to 2 MB (Linux), and its zip is about 1 MB. An empty Electron app is 115–151 MB zipped.
- **Demo in the system web view.** It uses WKWebView on macOS, WebView2 on Windows and WebKitGTK on Linux, through [wry](https://github.com/tauri-apps/wry). Rune draws its own UI on the GPU and has no browser engine, so the WebGL part runs here. The web view gets `demo/` from a loopback HTTP server (`http://127.0.0.1:<port>/`), which plays the role of WebDemoExe's virtual host. That server is a secure context and supports byte ranges, so video and audio seeking work. Audio autoplays without a click.
- **Quitting.** Escape quits, unless `<propagatekeys/>` is set. Setting the URL hash to `webdemoexe_exit` also quits, which jml-engine demos do when they end. Each run uses a throwaway browser profile, deleted on exit.

## Layout

| Platform | Release zip contents |
| --- | --- |
| macOS | `WebDemoRune.app` (Apple Silicon). The demo is in `Contents/Resources/{webdemorune.xml,demo/}`. |
| Windows | `webdemorune.exe`, `webdemorune.xml`, `demo/` |
| Linux | `webdemorune`, `webdemorune.xml`, `demo/`. Needs WebKitGTK 4.1 and GTK 3. |

Put the demo's `index.html` and files in `demo/`. On macOS, `demo/` sits inside the bundle so that Gatekeeper's App Translocation can never separate the app from its demo. The [jml-engine](https://github.com/jumalauta/jml-engine-webgl) script `release-rune.sh` does this for all three platforms.

## webdemorune.xml

This file uses WebDemoExe's format, so an existing `webdemoexe.xml` also works. Writing a boolean as an empty element, like `<autostart/>`, means true.

```xml
<webdemorune>
  <title>My Demo</title>              <!-- launcher and window title -->
  <fullscreen>true</fullscreen>       <!-- launcher default; used by autostart -->
  <width>1920</width><height>1080</height>  <!-- window size when not fullscreen -->
  <autostart/>                        <!-- skip the launcher -->
  <propagatekeys/>                    <!-- Escape goes to the demo -->
  <devtools/>                         <!-- allow the web inspector -->
  <allowrunninginsecurecontent/>      <!-- Windows only -->
  <port>0</port>                      <!-- loopback port, 0 = any free -->
</webdemorune>
```

WebDemoExe's `<domain>` setting is ignored here, because the demo is served from `127.0.0.1`.

## Command line

```text
webdemorune                    launcher (or the demo at once with <autostart/>)
webdemorune --play [--fullscreen|--windowed] [--size 1920x1080]
webdemorune --base DIR         read DIR/webdemorune.xml and DIR/demo instead of the default lookup
webdemorune --check SECONDS [--visible]   load the demo in a hidden web view, print its status, exit 0/1
webdemorune --serve            print the demo URL and serve it, for testing in any browser
webdemorune --snap out.png [--scene windowed|missing] [--settle]   render the launcher headless (full builds)
webdemorune --tree tree.json   dump the launcher's element and accessibility tree (full builds)
```

`--check` passes when the page finishes loading with a WebGL canvas, no uncaught errors, no failed resource loads, no `console.error` output, and no "ERROR" in the title. A page that asks to quit ends the check early. A hidden window gets no animation frames, so `frames` stays 0 there. On Linux, a hidden GTK window also has a 0×0 viewport. Under Xvfb, use `xvfb-run -a webdemorune --check 20 --visible`: the window is still headless, gets real frames, and the check then also requires that frames were drawn. For pixels, use `--serve` and a headless browser, or `xwd` on the Xvfb display.

By default the config and `demo/` are looked up in this order: next to the executable, then the macOS bundle's `Contents/Resources`, then the working directory.

## Lean and full builds

Releases are lean. Flat-core keeps a few element properties (layout, fills, borders, text, hover, focus, press) and leaves out Rune's component kit, app-level key handlers, quit call and headless tooling. So the launcher draws its controls from plain elements, and Start and Quit end the process themselves. Escape doesn't close the dialog, but the window's close button does.

The view uses only what flat-core shares with Rune's full runtime, so `--features full` builds the same dialog on the full runtime (about 13 MB). That build adds the unit tests, `--snap`, `--tree` and `--list-scenes`, plus Enter to start and Escape to quit. A lean build given those flags says it needs `--features full`. On Linux, the lean launcher itself can be checked headless under Xvfb, where Mesa provides Vulkan.

Rune comes from the [mrautio/rune](https://github.com/mrautio/rune/tree/draw-when-visible) fork, pinned to a commit that makes flat-core draw when its window becomes visible. Without it the macOS launcher, whose first frames come before the window is shown, stays empty.


## Building

All builds need Rust 1.99.1 (pinned in `rust-toolchain.toml`) and Rune, pinned to a `dev` revision in `Cargo.toml`.

```sh
cargo test && cargo test --features full
cargo run --features full -- --base tests/fixtures/webgl --snap launcher.png --settle
scripts/build-macos.sh                     # dist/webdemorune-macos.zip (Apple Silicon; ARCHS="aarch64 x86_64" for universal)
scripts/build-linux.sh                     # dist/webdemorune-linux.zip, built in Docker (PLATFORM=linux/arm64 also works)
cargo build --release && scripts/package.sh windows target/release/webdemorune.exe   # on Windows
```

CI (`.github/workflows/release.yml`) builds all three platforms, runs the headless checks against `tests/fixtures`, and publishes the zips and `SHA256SUMS` when a `v*` tag is pushed.

## Signing

The macOS app is not signed. Its binary keeps only the ad-hoc linker signature that Apple Silicon needs. Signing the bundle would also seal the demo files, and the demo is added later. So users get "Open Anyway" in System Settings › Privacy & Security, or right click › Open. Running `xattr -dr com.apple.quarantine WebDemoRune.app` also works. `release-rune.sh` can sign the finished demo app on a Mac when `CODESIGN_IDENTITY` is set. Windows shows SmartScreen's "Run anyway".
