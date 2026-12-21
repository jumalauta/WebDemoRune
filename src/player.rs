//! The demo window: a tao window hosting the system webview (wry: WKWebView on macOS,
//! WebView2 on Windows, WebKitGTK on Linux) pointed at the loopback demo server.
//!
//! Rune draws its own UI on the GPU and has no browser engine, so the WebGL demo itself runs
//! here; the launcher dialog in `launcher.rs` is the Rune part.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tao::dpi::LogicalSize;
use tao::event::{ElementState, Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::keyboard::KeyCode;
use tao::window::{Fullscreen, WindowBuilder};
use wry::{WebContext, WebViewBuilder};

use crate::config::Config;
use crate::server;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayOptions {
    pub fullscreen: bool,
    pub width: u32,
    pub height: u32,
}

impl PlayOptions {
    pub fn from_config(cfg: &Config) -> Self {
        PlayOptions { fullscreen: cfg.fullscreen, width: cfg.width, height: cfg.height }
    }

    /// Arguments that make a child process of this executable play with these options.
    pub fn to_args(self, base: &Path) -> Vec<String> {
        vec![
            "--play".into(),
            if self.fullscreen { "--fullscreen" } else { "--windowed" }.into(),
            "--size".into(),
            format!("{}x{}", self.width, self.height),
            "--base".into(),
            base.display().to_string(),
        ]
    }
}

pub fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once(['x', 'X', '×'])?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

/// Injected into every page before its own scripts: Escape quits (unless `propagatekeys`), and
/// a URL containing `webdemoexe_exit` (the jml-engine's end-of-demo signal, WebDemoExe's exit
/// convention) or `webdemorune_exit` quits.
fn init_script(propagate_keys: bool) -> String {
    format!(
        r#"(() => {{
  if (window.__webdemorune) return;
  window.__webdemorune = true;
  const quit = () => window.ipc.postMessage('exit');
  const check = () => {{ if (/webdemo(exe|rune)_exit/.test(String(location.href))) quit(); }};
  window.addEventListener('hashchange', check);
  window.addEventListener('popstate', check);
  if (!{propagate_keys}) {{
    window.addEventListener('keydown', (e) => {{
      if (e.key === 'Escape') {{ e.preventDefault(); e.stopImmediatePropagation(); quit(); }}
    }}, true);
  }}
  check();
}})();"#
    )
}

/// `--check`: watches the page and reports what it sees; no user is involved.
const CHECK_SCRIPT: &str = r#"(() => {
  const errors = [];
  const add = (m) => { if (errors.length < 20) errors.push(String(m).slice(0, 300)); };
  window.addEventListener('error', (e) => {
    const t = e.target;
    if (t && t !== window && (t.src || t.href)) add('failed to load ' + (t.src || t.href));
    else add(e.message || e);
  }, true);
  window.addEventListener('unhandledrejection', (e) => add('unhandled rejection: ' + (e.reason && e.reason.stack || e.reason)));
  const origError = console.error.bind(console);
  console.error = (...a) => { add(a.map(String).join(' ')); origError(...a); };
  let frames = 0;
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => raf((t) => { frames++; cb(t); });
  setInterval(() => {
    // The renderer's canvas is the one that already holds a WebGL context; others (stats
    // panels, loading bars) hold 2D ones, for which these calls return null.
    let canvas = null, webgl = false;
    for (const c of document.querySelectorAll('canvas')) {
      let gl = null;
      try { gl = c.getContext('webgl2') || c.getContext('webgl'); } catch (_) {}
      if (gl) { canvas = c; webgl = true; break; }
      if (!canvas) canvas = c;
    }
    window.ipc.postMessage('status:' + JSON.stringify({
      ready: document.readyState, title: document.title, frames,
      resources: performance.getEntriesByType('resource').length,
      canvas: canvas ? [canvas.width, canvas.height] : null, webgl, errors,
    }));
  }, 500);
})();"#;

enum UserEvent {
    Exit,
    Status(String),
}

pub fn run(cfg: &Config, base: &Path, opts: PlayOptions) -> Result<(), String> {
    play(cfg, base, opts, None)
}

/// Loads the demo in a hidden window for `seconds` (or until the page asks to quit), prints the
/// page's last status as JSON and exits 0 when it shows a canvas with a WebGL context, no
/// errors and no "ERROR" title.
///
/// `visible` shows the window (run it under Xvfb, or to watch): the page then gets animation
/// frames and a real viewport, and the check also requires that frames were drawn.
pub fn check(cfg: &Config, base: &Path, opts: PlayOptions, check: Check) -> Result<(), String> {
    play(cfg, base, opts, Some(check))
}

#[derive(Clone, Copy, Debug)]
pub struct Check {
    pub seconds: f64,
    pub visible: bool,
}

fn play(cfg: &Config, base: &Path, opts: PlayOptions, check: Option<Check>) -> Result<(), String> {
    let hidden = check.is_some_and(|c| !c.visible);
    let demo = base.join("demo");
    if !demo.join("index.html").is_file() {
        return Err(format!("No demo found: {} is missing", demo.join("index.html").display()));
    }
    let srv = server::start(demo, cfg.port)?;
    let url = format!("{}index.html", srv.url);
    eprintln!("webdemorune: playing {url}");

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut wb = WindowBuilder::new()
        .with_title(&cfg.title)
        .with_inner_size(LogicalSize::new(opts.width as f64, opts.height as f64))
        .with_background_color((0, 0, 0, 255))
        .with_visible(!hidden)
        .with_focused(!hidden);
    if opts.fullscreen && !hidden {
        wb = wb.with_fullscreen(Some(Fullscreen::Borderless(None)));
    }
    if let Some(icon) = window_icon() {
        wb = wb.with_window_icon(Some(icon));
    }
    let window = wb.build(&event_loop).map_err(|e| format!("Could not open the demo window: {e}"))?;

    // A throwaway browser profile, removed on exit as WebDemoExe does: nothing is written next
    // to the executable (which may be read-only) and runs never share cached state.
    let data_dir = profile_dir();
    let mut context = WebContext::new(Some(data_dir.clone()));
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(&url)
        .with_autoplay(true)
        .with_devtools(cfg.devtools)
        .with_background_color((0, 0, 0, 255))
        .with_initialization_script(init_script(cfg.propagate_keys))
        .with_ipc_handler(move |req| {
            let body = req.body();
            if body == "exit" {
                let _ = proxy.send_event(UserEvent::Exit);
            } else if let Some(status) = body.strip_prefix("status:") {
                let _ = proxy.send_event(UserEvent::Status(status.to_string()));
            }
        });
    let builder = if check.is_some() { builder.with_initialization_script(CHECK_SCRIPT) } else { builder };
    #[cfg(target_os = "windows")]
    let builder = {
        use wry::WebViewBuilderExtWindows;
        let mut args = String::from("--autoplay-policy=no-user-gesture-required");
        if cfg.allow_running_insecure_content {
            args.push_str(" --allow-running-insecure-content");
        }
        builder.with_additional_browser_args(args)
    };

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    let webview = builder.build(&window);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().ok_or("the demo window has no GTK container")?;
        builder.build_gtk(vbox)
    };
    let webview = webview.map_err(|e| format!("Could not create the web view: {e}"))?;

    let mut webview = Some(webview);
    let mut window = Some(window);
    let propagate_keys = cfg.propagate_keys;
    let deadline = check.map(|c| Instant::now() + Duration::from_secs_f64(c.seconds));
    let need_frames = check.is_some_and(|c| c.visible);
    let mut last_status = String::from("null");
    let mut reported = false;
    event_loop.run(move |event, _, control_flow| {
        if reported {
            return; // the exit code is set; leave control_flow alone
        }
        *control_flow = match deadline {
            Some(d) => ControlFlow::WaitUntil(d),
            None => ControlFlow::Wait,
        };
        if let Event::UserEvent(UserEvent::Status(status)) = &event {
            last_status = status.clone();
        }
        let page_quit = matches!(event, Event::UserEvent(UserEvent::Exit));
        if let Some(d) = deadline
            && (Instant::now() >= d || page_quit)
        {
            reported = true;
            let ok = check_passed(&last_status, need_frames);
            println!("{last_status}");
            if page_quit {
                eprintln!("webdemorune: the page asked to quit");
            }
            eprintln!("webdemorune: check {}", if ok { "passed" } else { "FAILED" });
            *control_flow = ControlFlow::ExitWithCode(if ok { 0 } else { 1 });
            return;
        }
        let quit = match &event {
            Event::UserEvent(UserEvent::Exit) => true,
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => true,
            // Keys reach the window itself only when the page doesn't have focus.
            Event::WindowEvent { event: WindowEvent::KeyboardInput { event: key, .. }, .. } => {
                !propagate_keys && key.state == ElementState::Pressed && key.physical_key == KeyCode::Escape
            }
            _ => false,
        };
        if quit {
            *control_flow = ControlFlow::Exit;
        }
        if let Event::LoopDestroyed = event {
            webview.take();
            window.take();
            let _ = std::fs::remove_dir_all(&data_dir);
        }
    })
}

/// The page status `CHECK_SCRIPT` posts, judged without a JSON parser: the fields are fixed.
/// The Jumalauta fist for the title bar and taskbar (`scripts/make-icons.sh` makes both sources).
/// macOS windows show the bundle's icon instead.
#[cfg(windows)]
fn window_icon() -> Option<tao::window::Icon> {
    use tao::platform::windows::IconExtWindows;
    tao::window::Icon::from_resource(1, None).ok()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn window_icon() -> Option<tao::window::Icon> {
    tao::window::Icon::from_rgba(include_bytes!("../packaging/icon-64.rgba").to_vec(), 64, 64).ok()
}

#[cfg(target_os = "macos")]
fn window_icon() -> Option<tao::window::Icon> {
    None
}

fn check_passed(status: &str, need_frames: bool) -> bool {
    let after = |key: &str| status.find(key).map(|i| &status[i + key.len()..]);
    let canvas_ok = after("\"canvas\":[").and_then(|rest| rest.split(']').next()).is_some_and(|dims| {
        dims.split(',').filter_map(|d| d.trim().parse::<u64>().ok()).filter(|d| *d > 0).count() == 2
    });
    let frames = after("\"frames\":")
        .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|n| n.parse::<u64>().ok())
        .unwrap_or(0);
    status.contains("\"ready\":\"complete\"")
        && status.contains("\"webgl\":true")
        && status.contains("\"errors\":[]")
        && !status.contains("ERROR")
        && canvas_ok
        && (!need_frames || frames > 0)
}

fn profile_dir() -> PathBuf {
    std::env::temp_dir().join(format!("webdemorune-{}", std::process::id()))
}

/// Serve `base/demo` without a window and block: for headless checks with any browser.
pub fn serve(cfg: &Config, base: &Path) -> Result<(), String> {
    let demo = base.join("demo");
    if !demo.join("index.html").is_file() {
        return Err(format!("No demo found: {} is missing", demo.join("index.html").display()));
    }
    let srv = server::start(demo, cfg.port)?;
    println!("{}index.html", srv.url);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    loop {
        std::thread::park();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_child_args_round_trip() {
        assert_eq!(parse_size("1920x1080"), Some((1920, 1080)));
        assert_eq!(parse_size("1280×720"), Some((1280, 720)));
        assert_eq!(parse_size("wide"), None);
        let opts = PlayOptions { fullscreen: false, width: 800, height: 600 };
        assert_eq!(
            opts.to_args(Path::new("/x y")),
            ["--play", "--windowed", "--size", "800x600", "--base", "/x y"]
        );
    }

    #[test]
    fn check_verdicts() {
        let ok = r#"{"ready":"complete","title":"JML Engine - 3/120","frames":0,"resources":9,"canvas":[2560,1440],"webgl":true,"errors":[]}"#;
        assert!(check_passed(ok, false));
        assert!(!check_passed(ok, true), "a visible check needs drawn frames");
        assert!(check_passed(&ok.replace("\"frames\":0", "\"frames\":120"), true));
        assert!(!check_passed("null", false));
        assert!(!check_passed(&ok.replace("JML Engine - 3/120", "LOADING ERROR"), false));
        assert!(!check_passed(&ok.replace("[]", r#"["boom"]"#), false));
        assert!(!check_passed(&ok.replace("[2560,1440]", "null"), false));
        assert!(!check_passed(&ok.replace("[2560,1440]", "[0,0]"), false));
        assert!(!check_passed(&ok.replace("[2560,1440]", "[2560,0]"), false));
        assert!(!check_passed(&ok.replace("true", "false"), false));
    }

    #[test]
    fn init_script_respects_propagate_keys() {
        assert!(init_script(false).contains("if (!false)"));
        assert!(init_script(true).contains("if (!true)"));
    }
}
