//! Loopback HTTP server for the `demo/` folder, the counterpart of WebDemoExe's WebView2
//! virtual host mapping. Serving over `http://127.0.0.1` (a secure context in every engine)
//! behaves the same in WKWebView, WebView2 and WebKitGTK, including `fetch`, ES modules,
//! audio/video with byte-range seeking, and WebAssembly.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::thread;

use tiny_http::{Header, Method, Request, Response, StatusCode};

const WORKERS: usize = 4;

pub struct DemoServer {
    pub url: String,
    #[allow(dead_code)] // read by tests
    pub port: u16,
}

/// Binds `127.0.0.1:port` (0 = any free port) and serves `root` on background threads.
pub fn start(root: PathBuf, port: u16) -> Result<DemoServer, String> {
    let server = tiny_http::Server::http(("127.0.0.1", port))
        .map_err(|e| format!("Could not start the local demo server on port {port}: {e}"))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).ok_or("the demo server has no IP address")?;
    let server = Arc::new(server);
    let root = Arc::new(root);
    for i in 0..WORKERS {
        let (server, root) = (Arc::clone(&server), Arc::clone(&root));
        thread::Builder::new()
            .name(format!("demo-http-{i}"))
            .spawn(move || {
                while let Ok(req) = server.recv() {
                    handle(&root, req);
                }
            })
            .map_err(|e| format!("Could not start a demo server thread: {e}"))?;
    }
    Ok(DemoServer { url: format!("http://127.0.0.1:{port}/"), port })
}

fn handle(root: &Path, req: Request) {
    let head = *req.method() == Method::Head;
    if !head && *req.method() != Method::Get {
        let _ = req.respond(Response::empty(405).with_header(header("Allow", "GET, HEAD")));
        return;
    }
    let Some(path) = resolve(root, req.url()) else {
        eprintln!("webdemorune: 404 {}", req.url());
        // Empty, as WebView2's virtual host answers: engines that eval a fetched script without
        // checking the status then run nothing instead of a syntax error.
        let _ = req.respond(Response::empty(404));
        return;
    };
    let file = match File::open(&path) {
        Ok(f) => f,
        Err(_) => {
            let _ = req.respond(Response::empty(404));
            return;
        }
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let range =
        req.headers().iter().find(|h| h.field.equiv("Range")).map(|h| parse_range(h.value.as_str(), len));
    let base_headers = [
        header("Content-Type", mime_for(&path)),
        header("Accept-Ranges", "bytes"),
        header("Cache-Control", "no-cache"),
        header("X-Content-Type-Options", "nosniff"),
    ];
    let (status, start, count, extra) = match range {
        None | Some(ByteRange::Ignore) => (200, 0, len, None),
        Some(ByteRange::Partial(a, b)) => {
            (206, a, b - a + 1, Some(header("Content-Range", &format!("bytes {a}-{b}/{len}"))))
        }
        Some(ByteRange::Unsatisfiable) => {
            let _ = req.respond(
                Response::empty(416).with_header(header("Content-Range", &format!("bytes */{len}"))),
            );
            return;
        }
    };
    let body: Box<dyn Read + Send> = if head {
        Box::new(io::empty())
    } else {
        let mut file = file;
        if file.seek(SeekFrom::Start(start)).is_err() {
            let _ = req.respond(Response::empty(500));
            return;
        }
        Box::new(file.take(count))
    };
    let mut headers: Vec<Header> = base_headers.into();
    headers.extend(extra);
    let resp = Response::new(StatusCode(status), headers, body, Some(count as usize), None);
    let _ = req.respond(resp);
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static header is valid")
}

/// Maps a request URL to a file under `root`, never outside it: `..`, absolute paths, drive
/// prefixes and backslashes are refused. Directories resolve to their `index.html`.
pub fn resolve(root: &Path, url: &str) -> Option<PathBuf> {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let decoded = percent_decode(path)?;
    if decoded.contains('\\') || decoded.contains('\0') {
        return None;
    }
    let mut out = root.to_path_buf();
    for comp in Path::new(decoded.trim_start_matches('/')).components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.is_dir() {
        out.push("index.html");
    }
    out.is_file().then_some(out)
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[derive(Debug, PartialEq)]
pub enum ByteRange {
    /// Serve the whole file (malformed or multi-range header).
    Ignore,
    /// Inclusive byte range.
    Partial(u64, u64),
    Unsatisfiable,
}

/// One `bytes=` range per RFC 9110: `a-b`, `a-` or `-suffix`.
pub fn parse_range(value: &str, len: u64) -> ByteRange {
    let Some(spec) = value.trim().strip_prefix("bytes=") else { return ByteRange::Ignore };
    if spec.contains(',') {
        return ByteRange::Ignore;
    }
    let Some((a, b)) = spec.trim().split_once('-') else { return ByteRange::Ignore };
    let (a, b) = (a.trim(), b.trim());
    let parsed = match (a.is_empty(), b.is_empty()) {
        (true, true) => return ByteRange::Ignore,
        (true, false) => match b.parse::<u64>() {
            Ok(0) => return ByteRange::Unsatisfiable,
            Ok(n) => (len.saturating_sub(n), len.saturating_sub(1)),
            Err(_) => return ByteRange::Ignore,
        },
        (false, _) => {
            let Ok(start) = a.parse::<u64>() else { return ByteRange::Ignore };
            let end = if b.is_empty() {
                len.saturating_sub(1)
            } else {
                match b.parse::<u64>() {
                    Ok(e) if e >= start => e.min(len.saturating_sub(1)),
                    _ => return ByteRange::Ignore,
                }
            };
            (start, end)
        }
    };
    if len == 0 || parsed.0 >= len {
        return ByteRange::Unsatisfiable;
    }
    ByteRange::Partial(parsed.0, parsed.1)
}

pub fn mime_for(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" | "gltf" => "application/json",
        "wasm" => "application/wasm",
        "txt" | "glsl" | "frag" | "vert" | "fs" | "vs" | "obj" | "mtl" | "csv" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "ktx2" => "image/ktx2",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "m4a" | "aac" => "audio/mp4",
        "mid" | "midi" => "audio/midi",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_root() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("webdemorune-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("data/sub dir")).unwrap();
        std::fs::write(dir.join("index.html"), "<!doctype html>").unwrap();
        std::fs::write(dir.join("data/sub dir/a.js"), "1").unwrap();
        dir
    }

    #[test]
    fn resolves_inside_root_only() {
        let root = tmp_root();
        assert_eq!(resolve(&root, "/"), Some(root.join("index.html")));
        assert_eq!(resolve(&root, "/index.html?x=1#y"), Some(root.join("index.html")));
        assert_eq!(resolve(&root, "/data/sub%20dir/a.js"), Some(root.join("data/sub dir/a.js")));
        assert_eq!(resolve(&root, "/../Cargo.toml"), None);
        assert_eq!(resolve(&root, "/data/%2e%2e/%2e%2e/etc/passwd"), None);
        assert_eq!(resolve(&root, "/data\\..\\index.html"), None);
        assert_eq!(resolve(&root, "/missing.js"), None);
        assert_eq!(resolve(&root, "/%zz"), None);
    }

    #[test]
    fn byte_ranges() {
        use ByteRange::*;
        assert_eq!(parse_range("bytes=0-99", 1000), Partial(0, 99));
        assert_eq!(parse_range("bytes=500-", 1000), Partial(500, 999));
        assert_eq!(parse_range("bytes=-100", 1000), Partial(900, 999));
        assert_eq!(parse_range("bytes=900-5000", 1000), Partial(900, 999));
        assert_eq!(parse_range("bytes=-5000", 1000), Partial(0, 999));
        assert_eq!(parse_range("bytes=1000-", 1000), Unsatisfiable);
        assert_eq!(parse_range("bytes=0-1,5-6", 1000), Ignore);
        assert_eq!(parse_range("items=0-1", 1000), Ignore);
        assert_eq!(parse_range("bytes=5-1", 1000), Ignore);
    }

    #[test]
    fn serves_files_and_ranges_over_http() {
        let root = tmp_root();
        let srv = start(root, 0).unwrap();
        let get = |path: &str, range: Option<&str>| {
            use std::io::Write;
            let mut s = std::net::TcpStream::connect(("127.0.0.1", srv.port)).unwrap();
            let range = range.map(|r| format!("Range: {r}\r\n")).unwrap_or_default();
            write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n{range}Connection: close\r\n\r\n").unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        };
        let full = get("/", None);
        assert!(full.starts_with("HTTP/1.1 200"), "{full}");
        assert!(full.contains("text/html") && full.ends_with("<!doctype html>"));
        let part = get("/index.html", Some("bytes=2-4"));
        assert!(part.starts_with("HTTP/1.1 206"), "{part}");
        assert!(part.contains("Content-Range: bytes 2-4/15") && part.ends_with("doc"));
        assert!(get("/../x", None).starts_with("HTTP/1.1 404"));
    }
}
