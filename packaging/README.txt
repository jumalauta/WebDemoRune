WebDemoRune @VERSION@ (@PLATFORM@)
https://github.com/jumalauta/webdemorune

Runs a WebGL/JavaScript demo as a native app: a launcher dialog (fullscreen, window
size, Start/Quit) drawn with Rune, then the demo in the system web view
(WKWebView on macOS, WebView2 on Windows, WebKitGTK on Linux).

Put your demo (index.html and its files) in the demo folder and edit
webdemorune.xml. macOS: both are inside the app, in
WebDemoRune.app/Contents/Resources/ (right click the app > Show Package Contents).

Launcher: Tab moves between controls, Enter or Space presses one, closing the
window quits. Demo: Escape quits. A page that sets its URL hash to
webdemoexe_exit (the jml-engine does at the end of a demo) quits too.

The app is not signed by a known developer.
- macOS: right click > Open, or System Settings > Privacy & Security > Open Anyway.
  Or remove the download quarantine: xattr -dr com.apple.quarantine WebDemoRune.app
- Windows: SmartScreen > More info > Run anyway. Needs the WebView2 runtime
  (part of Windows 10/11).
- Linux: needs WebKitGTK 4.1, GTK 3 and, on X11, libxkbcommon-x11
  (Debian/Ubuntu: libwebkit2gtk-4.1-0 libxkbcommon-x11-0).
