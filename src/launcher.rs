//! The launcher dialog, drawn with Rune: demo title, Fullscreen checkbox, window size, and
//! Start / Quit. WebDemoExe's `DemoDialog`, plus the resolution choice its README lists as an
//! idea. Closing the dialog quits.
//!
//! Releases use Rune's lean flat-core runtime, which has a handful of element properties, no
//! component kit, no app-level keys (Tab moves focus, Enter/Space press the focused control)
//! and no quit call, so Start and Quit end the process themselves. The view sticks to the API
//! flat-core shares with the full runtime, so `--features full` runs the same view for unit
//! tests and Rune's headless snapshots, and adds Enter = Start, Escape = Quit.
//!
//! Starting runs this executable again as `--play ...` (see `player.rs`) and exits, so Rune's
//! event loop and the web view's event loop never share one process.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use rune::{AppSpec, Cx, El, col, el, row, text};
use rune_core::{Color, TextStyle, hex};

use crate::config::Config;
use crate::player::PlayOptions;

pub const WINDOW: (f32, f32) = (460.0, 300.0);
const PAD: f32 = 24.0;
const BUTTON: (f32, f32) = (76.0, 32.0);
const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1440)];

/// What `main` found before opening the dialog: read by `init`, which takes no arguments.
pub struct LaunchContext {
    pub cfg: Config,
    pub base: PathBuf,
}

static CONTEXT: OnceLock<LaunchContext> = OnceLock::new();

/// Set when the dialog's view is first built, which Rune does only once its window and GPU are
/// up. Rune's lean runtime returns without a word when it cannot open a window.
static SHOWN: AtomicBool = AtomicBool::new(false);

/// Printed when the dialog could not open; CI checks for it.
pub const NO_WINDOW: &str = "the launcher window could not be opened";

pub struct Launcher {
    pub title: String,
    pub base: PathBuf,
    pub fullscreen: bool,
    pub sizes: Vec<(u32, u32)>,
    pub size: usize,
    /// `Some(message)` when the demo can't start: Start is disabled.
    pub problem: Option<String>,
    /// The options Start chose; set even in `dry_run`.
    pub started: Option<PlayOptions>,
    /// Record the choice without starting a player or exiting (tests and headless scenes).
    pub dry_run: bool,
}

impl Launcher {
    pub fn new(cfg: &Config, base: PathBuf) -> Self {
        let mut sizes = SIZES.to_vec();
        let wanted = (cfg.width, cfg.height);
        if !sizes.contains(&wanted) {
            sizes.insert(0, wanted);
        }
        let problem = (!base.join("demo").join("index.html").is_file())
            .then(|| "No demo: demo/index.html is missing".to_string());
        Launcher {
            title: cfg.title.clone(),
            base,
            fullscreen: cfg.fullscreen,
            size: sizes.iter().position(|s| *s == wanted).unwrap_or(0),
            sizes,
            problem,
            started: None,
            dry_run: false,
        }
    }

    pub fn options(&self) -> PlayOptions {
        let (width, height) = self.sizes[self.size];
        PlayOptions { fullscreen: self.fullscreen, width, height }
    }

    pub fn start(&mut self) {
        if self.problem.is_some() || self.started.is_some() {
            return;
        }
        let opts = self.options();
        if !self.dry_run {
            let spawned = std::env::current_exe()
                .and_then(|exe| std::process::Command::new(exe).args(opts.to_args(&self.base)).spawn());
            if let Err(e) = spawned {
                self.problem = Some(format!("Could not start: {e}"));
                return;
            }
            std::process::exit(0);
        }
        self.started = Some(opts);
    }

    fn quit(&mut self) {
        if !self.dry_run {
            std::process::exit(0);
        }
    }
}

fn init() -> Launcher {
    let mut s = match CONTEXT.get() {
        Some(ctx) => Launcher::new(&ctx.cfg, ctx.base.clone()),
        None => Launcher::new(&Config::default(), PathBuf::from(".")),
    };
    // Headless tooling (`--snap`, `--tree`, `--script`) must never launch a player.
    s.dry_run = std::env::args().any(|a| TOOLING_FLAGS.contains(&a.as_str()));
    s
}

pub const TOOLING_FLAGS: [&str; 8] =
    ["--snap", "--tree", "--script", "--strip", "--video", "--html", "--list-scenes", "--trace"];

/// The dark colours the dialog uses whatever the system appearance: it sits in front of a demo.
struct Palette {
    bg: Color,
    text: Color,
    muted: Color,
    faint: Color,
    accent: Color,
    control: Color,
    control_hover: Color,
    selected: Color,
    border: Color,
    primary: Color,
    primary_hover: Color,
    primary_text: Color,
    danger: Color,
}

fn palette() -> Palette {
    let c = |s: &str| hex(s).unwrap_or(Color::BLACK);
    Palette {
        bg: c("#101014"),
        text: c("#ececf1"),
        muted: c("#a1a1ad"),
        faint: c("#5c5c68"),
        accent: c("#ff3d6e"),
        control: c("#1c1c22"),
        control_hover: c("#26262e"),
        selected: c("#34343e"),
        border: c("#3a3a44"),
        primary: c("#ececf1"),
        primary_hover: c("#ffffff"),
        primary_text: c("#101014"),
        danger: c("#ff6b6b"),
    }
}

fn size_label((w, h): (u32, u32)) -> String {
    format!("{w}×{h}")
}

pub fn view(s: &Launcher, _cx: &mut Cx<Launcher>) -> El {
    SHOWN.store(true, Ordering::Relaxed);
    let p = palette();

    let header = col()
        .gap(6.0)
        .child(text("WEBDEMORUNE").font(TextStyle::new(10.5, 700.0)).color(p.accent))
        .child(text(s.title.as_str()).key("title").font(TextStyle::new(22.0, 700.0)).color(p.text));

    let tick = if s.fullscreen {
        text("✓").font(TextStyle::new(13.0, 800.0)).color(p.primary_hover)
    } else {
        el()
    };
    let fullscreen = row()
        .key("fullscreen")
        .role("checkbox")
        .label("Fullscreen")
        .checked(s.fullscreen)
        .focusable(true)
        .gap(10.0)
        .center_y()
        .on_press(|s: &mut Launcher| s.fullscreen = !s.fullscreen)
        .child(
            el().key("fullscreen-box")
                .size(18.0, 18.0)
                .radius(5.0)
                .fill(if s.fullscreen { p.accent } else { p.control })
                .hover(if s.fullscreen { p.accent } else { p.control_hover })
                .border(1.5, if s.fullscreen { p.accent } else { p.border })
                .center()
                .child(tick),
        )
        .child(text("Fullscreen").font(TextStyle::new(14.0, 500.0)).color(p.text));

    let windowed = !s.fullscreen;
    let mut sizes = row()
        .key("size")
        .role("radiogroup")
        .label("Window size")
        .gap(2.0)
        .px(3.0)
        .py(3.0)
        .radius(8.0)
        .fill(p.control)
        .border(1.0, p.border);
    for (i, size) in s.sizes.iter().copied().enumerate() {
        let selected = i == s.size;
        let label = size_label(size);
        let ink = match (windowed, selected) {
            (false, _) => p.faint,
            (true, true) => p.text,
            (true, false) => p.muted,
        };
        let mut segment = row()
            .key(format!("size{i}"))
            .role("radio")
            .label(label.as_str())
            .checked(selected)
            .focusable(windowed)
            .px(10.0)
            .py(5.0)
            .radius(6.0)
            .fill(if selected && windowed { p.selected } else { p.control })
            .child(text(label.as_str()).font(TextStyle::new(13.0, 500.0)).color(ink));
        if windowed {
            segment = segment
                .hover(if selected { p.selected } else { p.control_hover })
                .on_press(move |s: &mut Launcher| s.size = i);
        }
        sizes = sizes.child(segment);
    }
    let size_row = row()
        .gap(12.0)
        .center_y()
        .child(text("Window").font(TextStyle::new(13.0, 500.0)).color(if windowed {
            p.muted
        } else {
            p.faint
        }))
        .child(sizes);

    let status = match &s.problem {
        Some(problem) => {
            text(problem.as_str()).key("problem").font(TextStyle::new(12.0, 500.0)).color(p.danger)
        }
        None => text(if s.fullscreen { "Fullscreen on the current display" } else { "Plays in a window" })
            .key("hint")
            .font(TextStyle::new(12.0, 400.0))
            .color(p.faint),
    };
    let can_start = s.problem.is_none();
    let quit = button("quit", "Quit", p.control, p.control_hover, p.text, true)
        .on_press(|s: &mut Launcher| s.quit());
    let mut start = button(
        "start",
        "Start",
        if can_start { p.primary } else { p.selected },
        p.primary_hover,
        if can_start { p.primary_text } else { p.faint },
        can_start,
    );
    if can_start {
        start = start.on_press(|s: &mut Launcher| s.start());
    }
    let inner_w = WINDOW.0 - 2.0 * PAD;
    let footer = row()
        .absolute(PAD, WINDOW.1 - PAD - BUTTON.1)
        .size(inner_w, BUTTON.1)
        .gap(8.0)
        .center_y()
        .child(row().size(inner_w - 2.0 * BUTTON.0 - 16.0, BUTTON.1).center_y().child(status))
        .child(quit)
        .child(start);

    let body = col().absolute(PAD, PAD).gap(22.0).child(header).child(fullscreen).child(size_row);

    // A fixed-size dialog, kept centred if the window is made larger.
    el().key("launcher")
        .w_full()
        .h_full()
        .fill(p.bg)
        .center()
        .child(el().size(WINDOW.0, WINDOW.1).child(body).child(footer))
}

fn button(
    key: &'static str,
    label: &'static str,
    fill: Color,
    hover: Color,
    ink: Color,
    enabled: bool,
) -> El {
    let b = row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(enabled)
        .size(BUTTON.0, BUTTON.1)
        .radius(8.0)
        .fill(fill)
        .center()
        .child(text(label).font(TextStyle::new(14.0, 600.0)).color(ink));
    if enabled { b.hover(hover) } else { b }
}

#[cfg(feature = "full")]
fn on_key(s: &mut Launcher, e: &rune::KeyEvent, _: &mut rune::Tx) -> bool {
    match e.key {
        rune::Key::Enter => {
            s.start();
            true
        }
        rune::Key::Escape => {
            s.quit();
            true
        }
        _ => false,
    }
}

pub fn spec() -> AppSpec<Launcher> {
    #[allow(unused_mut)]
    let mut spec = AppSpec {
        min_size: Some(WINDOW),
        scenes: &[
            ("windowed", |s: &mut Launcher| s.fullscreen = false),
            ("missing", |s: &mut Launcher| s.problem = Some("No demo: demo/index.html is missing".into())),
        ],
        ..AppSpec::new("WebDemoRune", WINDOW, init, view)
    };
    #[cfg(feature = "full")]
    {
        spec.on_key = Some(on_key);
    }
    spec
}

pub fn run(ctx: LaunchContext) {
    let title = ctx.cfg.title.clone();
    let _ = CONTEXT.set(ctx);
    rune::run(AppSpec { title: title.into(), ..spec() });
    if !SHOWN.load(Ordering::Relaxed) {
        play_without_launcher();
    }
}

/// The dialog never opened (on Linux: no Wayland session and no libxkbcommon-x11 for X11, or no
/// GPU surface). Play the demo with its configured settings instead of quitting silently.
fn play_without_launcher() -> ! {
    let Some(ctx) = CONTEXT.get() else { std::process::exit(1) };
    let s = Launcher::new(&ctx.cfg, ctx.base.clone());
    eprintln!(
        "webdemorune: {NO_WINDOW} (Linux needs a Wayland session or libxkbcommon-x11-0); playing the demo with its configured settings"
    );
    if let Some(problem) = &s.problem {
        eprintln!("webdemorune: {problem}");
        std::process::exit(1);
    }
    let status = std::env::current_exe()
        .and_then(|exe| std::process::Command::new(exe).args(s.options().to_args(&s.base)).status());
    match status {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("webdemorune: could not start the player: {e}");
            std::process::exit(1)
        }
    }
}

#[cfg(all(test, feature = "full"))]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn launcher(cfg: &Config) -> Launcher {
        let dir = std::env::temp_dir().join(format!("webdemorune-launcher-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("demo")).unwrap();
        std::fs::write(dir.join("demo/index.html"), "").unwrap();
        let mut s = Launcher::new(cfg, dir);
        s.dry_run = true;
        s
    }

    fn runtime(s: Launcher) -> Runtime<Launcher> {
        let mut rt = Runtime::new(s, view, WINDOW, Env { system_dark: true, scale: 2.0 });
        rt.frame(0.0);
        rt
    }

    fn click(rt: &mut Runtime<Launcher>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn start_plays_fullscreen_by_default() {
        let mut rt = runtime(launcher(&Config { title: "Le Réseau Mort".into(), ..Config::default() }));
        click(&mut rt, "start");
        assert_eq!(rt.state.started, Some(PlayOptions { fullscreen: true, width: 1280, height: 720 }));
    }

    #[test]
    fn windowed_with_a_picked_size() {
        let mut rt = runtime(launcher(&Config::default()));
        click(&mut rt, "size1");
        assert_eq!(rt.state.size, 0, "sizes can't be picked while fullscreen is on");
        click(&mut rt, "fullscreen");
        assert!(!rt.state.fullscreen);
        click(&mut rt, "size1");
        click(&mut rt, "start");
        assert_eq!(rt.state.started, Some(PlayOptions { fullscreen: false, width: 1920, height: 1080 }));
    }

    #[test]
    fn config_size_outside_the_presets_is_offered_first() {
        let s = launcher(&Config { width: 1024, height: 768, fullscreen: false, ..Config::default() });
        assert_eq!(s.sizes[0], (1024, 768));
        assert_eq!(s.options(), PlayOptions { fullscreen: false, width: 1024, height: 768 });
    }

    #[test]
    fn missing_demo_disables_start() {
        let mut s = Launcher::new(&Config::default(), PathBuf::from("/nonexistent"));
        s.dry_run = true;
        assert!(s.problem.is_some());
        let mut rt = runtime(s);
        click(&mut rt, "start");
        assert_eq!(rt.state.started, None);
    }
}
