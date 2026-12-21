//! `webdemorune.xml`: the same flat format as WebDemoExe's `webdemoexe.xml`, plus a few extras.
//!
//! ```xml
//! <webdemorune>
//!   <title>My Demo</title>
//!   <autostart/>                      <!-- skip the launcher dialog -->
//!   <propagatekeys/>                  <!-- Escape goes to the demo instead of quitting -->
//!   <allowrunninginsecurecontent/>    <!-- Windows/WebView2 only -->
//!   <fullscreen>true</fullscreen>     <!-- launcher default (and autostart mode) -->
//!   <width>1920</width><height>1080</height>  <!-- windowed size -->
//!   <port>0</port>                    <!-- local HTTP port, 0 = any free port -->
//!   <devtools/>                       <!-- allow the web inspector -->
//! </webdemorune>
//! ```
//!
//! A boolean element written empty (`<autostart/>`) means true, as in WebDemoExe; it also accepts
//! `true`/`false`, `1`/`0`, `yes`/`no`. Unknown elements (such as WebDemoExe's `<domain>`) are
//! ignored, so an existing `webdemoexe.xml` works unchanged.

use std::path::{Path, PathBuf};

/// File names looked up in the base directory, first match wins.
pub const FILE_NAMES: [&str; 2] = ["webdemorune.xml", "webdemoexe.xml"];

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub title: String,
    pub autostart: bool,
    pub propagate_keys: bool,
    pub allow_running_insecure_content: bool,
    pub fullscreen: bool,
    pub width: u32,
    pub height: u32,
    pub port: u16,
    pub devtools: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            title: "WebDemoRune".into(),
            autostart: false,
            propagate_keys: false,
            allow_running_insecure_content: false,
            fullscreen: true,
            width: 1280,
            height: 720,
            port: 0,
            devtools: false,
        }
    }
}

impl Config {
    /// Loads the first config file found in `base`, or defaults when there is none.
    pub fn load(base: &Path) -> Result<(Config, Option<PathBuf>), String> {
        for name in FILE_NAMES {
            let path = base.join(name);
            if path.is_file() {
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
                let cfg =
                    Config::parse(&text).map_err(|e| format!("Could not parse {}: {e}", path.display()))?;
                return Ok((cfg, Some(path)));
            }
        }
        Ok((Config::default(), None))
    }

    pub fn parse(xml: &str) -> Result<Config, String> {
        let mut cfg = Config::default();
        for (name, value) in elements(xml)? {
            let flag = || parse_bool(&name, value.as_deref());
            let number = || -> Result<u32, String> {
                value
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or("")
                    .parse::<u32>()
                    .map_err(|_| format!("<{name}> must be a whole number"))
            };
            match name.as_str() {
                "title" => cfg.title = value.unwrap_or_default().trim().to_string(),
                "autostart" => cfg.autostart = flag()?,
                "propagatekeys" => cfg.propagate_keys = flag()?,
                "allowrunninginsecurecontent" => cfg.allow_running_insecure_content = flag()?,
                "fullscreen" => cfg.fullscreen = flag()?,
                "devtools" => cfg.devtools = flag()?,
                "width" => cfg.width = number()?.clamp(160, 16384),
                "height" => cfg.height = number()?.clamp(120, 16384),
                "port" => {
                    cfg.port = u16::try_from(number()?).map_err(|_| "<port> is out of range".to_string())?
                }
                _ => {}
            }
        }
        if cfg.title.is_empty() {
            cfg.title = Config::default().title;
        }
        Ok(cfg)
    }
}

fn parse_bool(name: &str, value: Option<&str>) -> Result<bool, String> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("true") | Some("1") | Some("yes") | Some("on") => Ok(true),
        Some("false") | Some("0") | Some("no") | Some("off") => Ok(false),
        Some(other) => Err(format!("<{name}> must be true or false, not {other:?}")),
    }
}

/// Every element below the root as `(lowercase name, text)`; `None` text for `<empty/>`.
/// A deliberately small reader for the flat config format: it skips the XML declaration,
/// comments, CDATA-free text and attributes, and decodes the five predefined entities.
fn elements(xml: &str) -> Result<Vec<(String, Option<String>)>, String> {
    let mut out = Vec::new();
    let mut stack: Vec<(String, usize)> = Vec::new(); // (name, text start)
    let mut rest = xml;
    let mut offset = 0usize;
    while let Some(lt) = rest.find('<') {
        let tag_start = offset + lt;
        let after = &rest[lt + 1..];
        let (consumed, kind) = if after.starts_with("!--") {
            let end = after.find("-->").ok_or("unterminated comment")?;
            (lt + 1 + end + 3, Tag::Skip)
        } else if after.starts_with('?') || after.starts_with('!') {
            let end = after.find('>').ok_or("unterminated declaration")?;
            (lt + 1 + end + 1, Tag::Skip)
        } else {
            let end = after.find('>').ok_or("unterminated tag")?;
            let inner = &after[..end];
            let kind = if let Some(name) = inner.strip_prefix('/') {
                Tag::Close(name.trim().to_ascii_lowercase())
            } else if let Some(body) = inner.strip_suffix('/') {
                Tag::Empty(tag_name(body)?)
            } else {
                Tag::Open(tag_name(inner)?)
            };
            (lt + 1 + end + 1, kind)
        };
        let tag_end = offset + consumed;
        match kind {
            Tag::Skip => {}
            Tag::Open(name) => stack.push((name, tag_end)),
            Tag::Empty(name) => {
                if !stack.is_empty() {
                    out.push((name, None));
                }
            }
            Tag::Close(name) => {
                let (open, text_start) = stack.pop().ok_or_else(|| format!("unexpected </{name}>"))?;
                if open != name {
                    return Err(format!("<{open}> closed by </{name}>"));
                }
                if !stack.is_empty() {
                    out.push((name, Some(decode(&xml[text_start..tag_start])?)));
                }
            }
        }
        rest = &rest[consumed..];
        offset = tag_end;
    }
    if let Some((open, _)) = stack.pop() {
        return Err(format!("<{open}> is never closed"));
    }
    Ok(out)
}

enum Tag {
    Skip,
    Open(String),
    Empty(String),
    Close(String),
}

fn tag_name(inner: &str) -> Result<String, String> {
    let name = inner.split_whitespace().next().unwrap_or("");
    if name.is_empty() {
        return Err("empty tag".into());
    }
    Ok(name.to_ascii_lowercase())
}

fn decode(text: &str) -> Result<String, String> {
    if text.contains('<') {
        // Nested elements inside a value element: not part of this format.
        return Err("nested elements are not supported".into());
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let semi = rest[amp..].find(';').ok_or("unterminated entity")?;
        let entity = &rest[amp + 1..amp + semi];
        let ch = match entity {
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            "amp" => '&',
            _ => {
                let code = if let Some(hex) = entity.strip_prefix("#x").or(entity.strip_prefix("#X")) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    entity.strip_prefix('#').and_then(|d| d.parse::<u32>().ok())
                };
                code.and_then(char::from_u32).ok_or_else(|| format!("unknown entity &{entity};"))?
            }
        };
        out.push(ch);
        rest = &rest[amp + semi + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webdemoexe_files_parse_unchanged() {
        let cfg = Config::parse(
            r#"<?xml version="1.0" encoding="utf-8"?>
            <!-- WebDemoExe settings -->
            <webdemoexe>
              <title>Le R&#233;seau &amp; Mort</title>
              <domain>yourdomain.localhost</domain>
              <autostart/>
              <propagatekeys />
              <allowrunninginsecurecontent>true</allowrunninginsecurecontent>
            </webdemoexe>"#,
        )
        .unwrap();
        assert_eq!(cfg.title, "Le R\u{e9}seau & Mort");
        assert!(cfg.autostart && cfg.propagate_keys && cfg.allow_running_insecure_content);
        assert!(cfg.fullscreen, "fullscreen defaults on");
    }

    #[test]
    fn extras_and_defaults() {
        let cfg = Config::parse(
            "<webdemorune><title> Demo </title><fullscreen>false</fullscreen>\
             <width>1920</width><height>1080</height><port>8123</port></webdemorune>",
        )
        .unwrap();
        assert_eq!(
            cfg,
            Config {
                title: "Demo".into(),
                fullscreen: false,
                width: 1920,
                height: 1080,
                port: 8123,
                ..Config::default()
            }
        );
        assert_eq!(Config::parse("<x/>").unwrap(), Config::default());
        assert_eq!(Config::parse("<x><title></title></x>").unwrap().title, "WebDemoRune");
    }

    #[test]
    fn bad_files_are_reported() {
        assert!(Config::parse("<x><autostart>maybe</autostart></x>").is_err());
        assert!(Config::parse("<x><title>a</x>").is_err());
        assert!(Config::parse("<x><width>wide</width></x>").is_err());
        assert!(Config::parse("<x><port>70000</port></x>").is_err());
    }
}
