//! Shows the app in a window of the browser that is on the computer.
//!
//! The page is served to this computer only, on a free port. Every command has to carry a key that
//! only the opened page knows, so no other site or user can ask for anything.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server};

use super::{App, PAGE};

/// After the last window is closed the program waits this long, as a page also goes away to load again.
const LEAVE_AFTER: Duration = Duration::from_secs(4);
const FIRST_VISIT: Duration = Duration::from_secs(120);
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
    img-src 'self' data:; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; \
    frame-ancestors 'none'";

/// How the page is shown.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Window {
    /// In a window of its own if a browser can do that, otherwise in a tab.
    Own,
    Tab,
    /// Only the address is printed.
    None,
}

struct Shared {
    app: App,
    key: String,
    host: String,
    /// Converted texts waiting to be saved by the browser.
    files: Mutex<HashMap<String, (String, Vec<u8>)>>,
    windows: AtomicUsize,
    last_seen: Mutex<Option<Instant>>,
}

/// Runs the app until its window is closed.
pub fn serve(app: App, port: u16, window: Window) -> io::Result<()> {
    let server = Server::http(("127.0.0.1", port)).map_err(io::Error::other)?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(port);
    let host = format!("127.0.0.1:{port}");
    let shared = Arc::new(Shared {
        app,
        key: random()?,
        host: host.clone(),
        files: Mutex::default(),
        windows: AtomicUsize::new(0),
        last_seen: Mutex::new(None),
    });
    let address = format!("http://{host}/?key={}", shared.key);
    let shown = match window {
        Window::Own => open_window(&address) || open::that_detached(&address).is_ok(),
        Window::Tab => open::that_detached(&address).is_ok(),
        Window::None => false,
    };
    let mut out = io::stdout().lock();
    if shown {
        let _ = writeln!(out, "isrepo is open. Close its window to leave. If you do not see it: {address}");
    } else {
        let _ = writeln!(out, "Open this address in a browser on this computer: {address}");
    }
    let _ = out.flush();
    drop(out);

    let started = Instant::now();
    loop {
        if let Some(request) = server.recv_timeout(Duration::from_millis(500))? {
            let shared = shared.clone();
            std::thread::spawn(move || {
                let _ = answer(&shared, request);
            });
        }
        if window == Window::None || shared.windows.load(Ordering::Relaxed) > 0 {
            continue;
        }
        let last = shared.last_seen.lock().ok().and_then(|t| *t);
        if last.map_or(started.elapsed() > FIRST_VISIT, |t| t.elapsed() > LEAVE_AFTER) {
            return Ok(());
        }
    }
}

fn random() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("a valid header")
}

fn field<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str())
}

fn refuse(request: Request, code: u16) -> io::Result<()> {
    request.respond(Response::empty(code))
}

fn answer(shared: &Shared, mut request: Request) -> io::Result<()> {
    // Another site could give its own name to this address; it is known by the name it asks for.
    if field(&request, "Host") != Some(&shared.host) {
        return refuse(request, 403);
    }
    let address = request.url().to_owned();
    let (path, query) = address.split_once('?').unwrap_or((&address, ""));
    let known = field(&request, "X-Isrepo-Key") == Some(&shared.key);
    match (request.method(), path) {
        (Method::Get, "/alive") if known => alive(shared, request),
        (Method::Post, _) if known => {
            let Some(command) = path.strip_prefix("/call/").map(str::to_owned) else {
                return refuse(request, 404);
            };
            let mut body = Vec::new();
            request.as_reader().take(4 << 20).read_to_end(&mut body)?;
            let args = serde_json::from_slice(&body).unwrap_or(Value::Null);
            call(shared, request, &command, args)
        }
        (Method::Get, _) => match path.strip_prefix("/file/") {
            Some(name) => {
                let file = shared.files.lock().ok().and_then(|mut files| files.remove(name));
                // The browser itself asks for a file to save, so the key is in the address here.
                match file.filter(|_| query == format!("key={}", shared.key)) {
                    Some((name, data)) => request.respond(
                        Response::from_data(data)
                            .with_header(header("Content-Type", "application/octet-stream"))
                            .with_header(header(
                                "Content-Disposition",
                                &format!("attachment; filename=\"{name}\""),
                            )),
                    ),
                    None => refuse(request, 404),
                }
            }
            None => page(request, path),
        },
        _ => refuse(request, 403),
    }
}

fn page(request: Request, path: &str) -> io::Result<()> {
    let name = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
    let Some(file) = PAGE.get_file(name) else {
        return refuse(request, 404);
    };
    let kind = match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("woff2") => "font/woff2",
        _ => "text/plain; charset=utf-8",
    };
    let headers = [
        ("Content-Type", kind),
        ("Content-Security-Policy", POLICY),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        ("Cache-Control", "no-cache"),
    ];
    let response = Response::from_data(file.contents());
    request.respond(headers.iter().fold(response, |r, (name, value)| r.with_header(header(name, value))))
}

/// A body sent line by line, so that the page can follow a download.
struct Lines(Mutex<Box<dyn Write + Send>>);

impl Lines {
    fn start(request: Request) -> io::Result<Lines> {
        let mut out = request.into_writer();
        out.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nCache-Control: no-store\r\n\
              X-Content-Type-Options: nosniff\r\nTransfer-Encoding: chunked\r\n\r\n",
        )?;
        Ok(Lines(Mutex::new(out)))
    }

    fn send(&self, line: &str) -> io::Result<()> {
        let mut out = self.0.lock().map_err(|_| io::Error::other("a thread broke down"))?;
        write!(out, "{:x}\r\n{line}\n\r\n", line.len() + 1)?;
        out.flush()
    }

    fn end(self) -> io::Result<()> {
        let mut out = self.0.into_inner().map_err(|_| io::Error::other("a thread broke down"))?;
        out.write_all(b"0\r\n\r\n")?;
        out.flush()
    }
}

fn call(shared: &Shared, request: Request, command: &str, args: Value) -> io::Result<()> {
    let lines = Lines::start(request)?;
    let told = Mutex::new(Instant::now());
    let progress = |done: u64| {
        let Ok(mut last) = told.lock() else { return };
        if last.elapsed() > Duration::from_millis(80) {
            *last = Instant::now();
            let _ = lines.send(&json!({ "done": done }).to_string());
        }
    };
    let result = match command {
        "export" => shared.app.export(args, &progress).and_then(|file| {
            let id = random().map_err(|_| "failed")?;
            shared.files.lock().map_err(|_| "failed")?.insert(id.clone(), file);
            Ok(json!(format!("file/{id}?key={}", shared.key)))
        }),
        "visit" => match args["url"].as_str().filter(|u| u.starts_with("https://")) {
            Some(url) => open::that_detached(url).map(|()| Value::Null).map_err(|_| "failed"),
            None => Err("failed"),
        },
        _ => shared.app.call(command, args, &progress),
    };
    let last = match result {
        Ok(value) => json!({ "ok": value }),
        Err(error) => json!({ "error": error }),
    };
    lines.send(&last.to_string())?;
    lines.end()
}

/// Stays open as long as the window. When it breaks off, the window is gone.
fn alive(shared: &Shared, request: Request) -> io::Result<()> {
    shared.windows.fetch_add(1, Ordering::Relaxed);
    let ended = Lines::start(request).and_then(|lines| loop {
        lines.send("")?;
        std::thread::sleep(Duration::from_secs(1));
    });
    if let Ok(mut last) = shared.last_seen.lock() {
        *last = Some(Instant::now());
    }
    shared.windows.fetch_sub(1, Ordering::Relaxed);
    ended
}

/// Opens a window without tabs or an address bar. Browsers built on Chromium can do that.
fn open_window(address: &str) -> bool {
    browsers().into_iter().any(|browser| {
        let mut command = Command::new(browser);
        command.arg(format!("--app={address}")).arg("--window-size=1240,820");
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
    })
}

#[cfg(windows)]
fn browsers() -> Vec<PathBuf> {
    let folders =
        ["ProgramFiles(x86)", "ProgramFiles", "LocalAppData"].into_iter().filter_map(std::env::var_os);
    let folders: Vec<PathBuf> = folders.map(PathBuf::from).collect();
    let programs = [
        r"Microsoft\Edge\Application\msedge.exe",
        r"Google\Chrome\Application\chrome.exe",
        r"BraveSoftware\Brave-Browser\Application\brave.exe",
    ];
    let all = programs.iter().flat_map(|p| folders.iter().map(move |f| f.join(p)));
    all.filter(|p| p.is_file()).collect()
}

#[cfg(target_os = "macos")]
fn browsers() -> Vec<PathBuf> {
    let names = ["Google Chrome", "Microsoft Edge", "Brave Browser", "Chromium"];
    let all = names.iter().map(|n| PathBuf::from(format!("/Applications/{n}.app/Contents/MacOS/{n}")));
    all.filter(|p| p.is_file()).collect()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn browsers() -> Vec<PathBuf> {
    // Without a screen, as over SSH, a browser would start and stop again.
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Vec::new();
    }
    let names = [
        "google-chrome-stable",
        "google-chrome",
        "chromium",
        "chromium-browser",
        "chrome",
        "brave",
        "brave-browser",
        "microsoft-edge-stable",
        "microsoft-edge",
        "vivaldi-stable",
        "vivaldi",
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    let folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
    names.iter().filter_map(|n| folders.iter().map(|f| f.join(n)).find(|p| p.is_file())).collect()
}
