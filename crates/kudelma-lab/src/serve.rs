//! A small web server for the page, on this computer only, with no
//! dependencies.

use crate::rebuild;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How often the source is looked at.
const LOOK: Duration = Duration::from_millis(300);

/// The longest request that is read. The page's are far shorter.
const LONGEST_REQUEST: u64 = 16 * 1024;

/// The last build of the page's WebAssembly file.
#[derive(Debug, Default, Clone)]
pub struct Build {
    /// Counts the builds that worked, so the page sees a new one.
    pub version: u32,
    /// The file.
    pub wasm: Arc<Vec<u8>>,
    /// The compiler's message, when the last build failed.
    pub error: Option<String>,
}

impl Build {
    /// Takes in the result of a build. A failed one keeps the last file.
    pub fn take(&mut self, result: Result<Vec<u8>, String>) {
        match result {
            Ok(wasm) => {
                self.version += 1;
                self.wasm = Arc::new(wasm);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }
}

/// An answer to a request.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    /// The status line's number and words.
    pub status: &'static str,
    /// The content type.
    pub kind: &'static str,
    /// The content.
    pub body: Vec<u8>,
}

/// The answer to a request whose first line is `line`.
pub fn answer(line: &str, build: &Build, page: impl FnOnce() -> std::io::Result<Vec<u8>>) -> Answer {
    let ok = |kind, body| Answer {
        status: "200 OK",
        kind,
        body,
    };
    let failed = |status, text: &str| Answer {
        status,
        kind: "text/plain; charset=utf-8",
        body: text.into(),
    };
    let mut words = line.split_whitespace();
    let (Some("GET"), Some(path)) = (words.next(), words.next()) else {
        return failed("405 Method Not Allowed", "This server only answers GET.");
    };
    match path.split('?').next().unwrap_or(path) {
        "/" => match page() {
            Ok(body) => ok("text/html; charset=utf-8", body),
            Err(error) => failed(
                "500 Internal Server Error",
                &format!("The page cannot be read: {error}"),
            ),
        },
        "/lab.wasm" => ok("application/wasm", build.wasm.to_vec()),
        "/build" => {
            let json = serde_json::json!({ "version": build.version, "error": build.error });
            ok("application/json", json.to_string().into_bytes())
        }
        _ => failed("404 Not Found", "There is nothing here."),
    }
}

/// Reads a request's first line and sends the answer.
fn reply(mut stream: TcpStream, build: &Mutex<Build>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut lines = BufReader::new((&stream).take(LONGEST_REQUEST)).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    // The rest of the request is read and left, so closing does not cut the
    // answer off.
    for line in lines {
        if line?.is_empty() {
            break;
        }
    }
    let build = build.lock().unwrap_or_else(PoisonError::into_inner).clone();
    // Read at each request, so a change to the page shows on a reload.
    let page = || std::fs::read(rebuild::crates().join("kudelma-lab/web/page.html"));
    let answer = answer(&first, &build, page);
    write!(
        stream,
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        answer.status,
        answer.kind,
        answer.body.len()
    )?;
    stream.write_all(&answer.body)
}

/// Builds the page, serves it on this computer, and builds it again when the
/// source changes. It runs until it is stopped.
pub fn serve(port: u16) -> Result<(), Box<dyn std::error::Error>> {
    let listener =
        TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| format!("port {port} cannot be used: {e}"))?;
    println!("Building the page. The first time takes a while.");
    let mut seen = rebuild::newest(&rebuild::crates());
    let build = Arc::new(Mutex::new(Build::default()));
    let first = rebuild::build();
    if let Err(error) = &first {
        eprintln!("{error}");
    }
    build.lock().unwrap_or_else(PoisonError::into_inner).take(first);
    println!("The lab is at http://localhost:{port}  (Ctrl+C stops it)");
    let watched = Arc::clone(&build);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(LOOK);
            let now = rebuild::newest(&rebuild::crates());
            if now != seen {
                seen = now;
                let result = rebuild::build();
                println!(
                    "{}",
                    if result.is_ok() {
                        "Built again."
                    } else {
                        "The build failed."
                    }
                );
                watched.lock().unwrap_or_else(PoisonError::into_inner).take(result);
            }
        }
    });
    for stream in listener.incoming() {
        let build = Arc::clone(&build);
        // A browser that goes away halfway is no reason to stop.
        std::thread::spawn(move || stream.and_then(|stream| reply(stream, &build)));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
