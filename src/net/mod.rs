pub mod digest;
pub mod download;
pub mod inflate;
pub mod md5;
use crate::{
    Result,
    json::{self, Value},
};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
};
/// Bounded system-curl transport. Workers, never the UI thread. No shell and no
/// custom endpoint/headers from user text. TLS cert checking stays enabled.
pub fn json_request(url: &str, body: Option<&Value>) -> Result<Value> {
    json::parse(&request(url, body, "application/json", 4 * 1024 * 1024)?)
}
/// Small text documents from Roblox's deployment service (package manifests).
pub fn text_request(url: &str, limit: usize) -> Result<String> {
    if !url.starts_with("https://setup.rbxcdn.com/") {
        return Err("HTTP host is not permitted".into());
    }
    request(url, None, "text/plain", limit)
}
fn request(url: &str, body: Option<&Value>, accept: &str, limit: usize) -> Result<String> {
    let allowed = [
        "https://clientsettingscdn.roblox.com/",
        "https://setup.rbxcdn.com/",
        "https://apis.roblox.com/",
        "https://games.roblox.com/",
        "https://users.roblox.com/",
        "https://thumbnails.roblox.com/",
        "https://api.github.com/",
        "https://catalog.roblox.com/",
    ];
    if !allowed.iter().any(|p| url.starts_with(p)) {
        return Err("HTTP host is not permitted".into());
    }
    let mut c = Command::new("curl");
    c.args([
        "--disable",
        "--silent",
        "--show-error",
        "--fail-with-body",
        "--proto",
        "=https",
        "--connect-timeout",
        "8",
        "--max-time",
        "20",
        "--max-filesize",
    ])
    .arg(limit.to_string())
    .args([
        "--user-agent",
        concat!("XylarBlox/", env!("CARGO_PKG_VERSION")),
    ])
    .arg("--header")
    .arg(format!("Accept: {accept}"));
    if body.is_some() {
        c.args([
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
        ]);
    }
    c.arg(url)
        .stdin(if body.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("curl is required: {e}"))?;
    if let Some(body) = body {
        child
            .stdin
            .take()
            .ok_or("Missing request pipe")?
            .write_all(body.stringify().as_bytes())
            .map_err(|e| e.to_string())?;
    }
    // Drain both pipes concurrently; a full stderr pipe must not deadlock stdout.
    let mut out = child.stdout.take().ok_or("Missing HTTP response pipe")?;
    let err = child.stderr.take().ok_or("Missing error pipe")?;
    let errors = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err.take(8192).read_to_string(&mut s);
        s
    });
    let mut bytes = vec![];
    out.by_ref()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("HTTP response exceeded {limit} bytes"));
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let err = errors.join().unwrap_or_default();
    if !status.success() {
        return Err(format!(
            "Network request failed ({}). {}",
            status.code().unwrap_or(-1),
            err.trim().chars().take(400).collect::<String>()
        ));
    }
    String::from_utf8(bytes).map_err(|_| "HTTP response was not UTF-8".into())
}
