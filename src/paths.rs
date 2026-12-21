//! Where the demo lives: the folder holding `demo/` and `webdemorune.xml`.

use std::path::{Path, PathBuf};

use crate::config::FILE_NAMES;

fn looks_like_base(dir: &Path) -> bool {
    dir.join("demo").is_dir() || FILE_NAMES.iter().any(|n| dir.join(n).is_file())
}

/// First match of: next to the executable (Windows and Linux releases), the macOS bundle's
/// `Contents/Resources` (inside the `.app`, so Gatekeeper's App Translocation never separates the
/// app from its demo), then the working directory (WebDemoExe's behaviour).
pub fn base_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let mut candidates = Vec::new();
    if let Some(dir) = &exe_dir {
        candidates.push(dir.clone());
        if let Some(contents) = dir.parent() {
            candidates.push(contents.join("Resources"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd);
    }
    candidates.iter().find(|d| looks_like_base(d)).cloned().or(exe_dir).unwrap_or_else(|| PathBuf::from("."))
}
