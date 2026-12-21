//! WebDemoRune: run a WebGL/JavaScript demo as a native app, after
//! [WebDemoExe](https://github.com/jumalauta/WebDemoExe), on macOS, Windows and Linux.
//!
//! ```text
//! webdemorune                 launcher dialog (or the demo at once with <autostart/>)
//! webdemorune --play [--fullscreen|--windowed] [--size WxH]   the demo, no dialog
//! webdemorune --serve         print the demo's local URL and serve it (headless checks)
//! webdemorune --check SECS [--visible]   load the demo in a (hidden) webview, print its status,
//!                             exit 0/1; --visible (under Xvfb) also requires drawn frames
//! webdemorune --base DIR ...  use DIR instead of looking for demo/ and webdemorune.xml
//! webdemorune --snap out.png  Rune headless tooling for the launcher (--tree, --scene, ...);
//!                             only in builds with `--features full`
//! ```

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod config;
mod launcher;
mod paths;
mod player;
mod server;

use std::path::PathBuf;

use config::Config;
use player::PlayOptions;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg_value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
    let has = |flag: &str| args.iter().any(|a| a == flag);

    let base = arg_value("--base").map(PathBuf::from).unwrap_or_else(paths::base_dir);
    let cfg = match Config::load(&base) {
        Ok((cfg, _)) => cfg,
        Err(e) => fail(&e),
    };

    if has("--serve") {
        if let Err(e) = player::serve(&cfg, &base) {
            fail(&e);
        }
        return;
    }

    let check =
        arg_value("--check").map(|s| s.parse::<f64>().unwrap_or_else(|_| fail("--check takes seconds")));
    if has("--play") || check.is_some() || (cfg.autostart && !is_tooling(&args)) {
        let mut opts = PlayOptions::from_config(&cfg);
        if has("--fullscreen") {
            opts.fullscreen = true;
        }
        if has("--windowed") {
            opts.fullscreen = false;
        }
        if let Some((w, h)) = arg_value("--size").and_then(|s| player::parse_size(s)) {
            (opts.width, opts.height) = (w, h);
        }
        let result = match check {
            Some(seconds) => {
                player::check(&cfg, &base, opts, player::Check { seconds, visible: has("--visible") })
            }
            None => player::run(&cfg, &base, opts),
        };
        if let Err(e) = result {
            fail(&e);
        }
        return;
    }

    if !cfg!(feature = "full") && is_tooling(&args) {
        fail("Rune's headless tooling (--snap, --tree, ...) needs a build with --features full");
    }
    launcher::run(launcher::LaunchContext { cfg, base });
}

fn is_tooling(args: &[String]) -> bool {
    args.iter().any(|a| launcher::TOOLING_FLAGS.contains(&a.as_str()))
}

fn fail(message: &str) -> ! {
    eprintln!("webdemorune: {message}");
    std::process::exit(1);
}
