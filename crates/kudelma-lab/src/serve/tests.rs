//! The server's answers, and one request over a real connection.

use super::*;

/// A build that worked once.
fn built() -> Build {
    let mut build = Build::default();
    build.take(Ok(vec![1, 2, 3]));
    build
}

/// A page that is there.
fn page() -> std::io::Result<Vec<u8>> {
    Ok(b"<p>".to_vec())
}

/// Each path the page uses has its answer.
#[test]
fn the_pages_paths_are_answered() {
    let get = |path: &str| answer(&format!("GET {path} HTTP/1.1"), &built(), page);
    assert_eq!(
        (get("/").body, get("/").kind),
        (b"<p>".to_vec(), "text/html; charset=utf-8")
    );
    assert_eq!(get("/lab.wasm").body, [1, 2, 3]);
    let build: serde_json::Value = serde_json::from_slice(&get("/build?x=1").body).unwrap();
    assert_eq!(build, serde_json::json!({ "version": 1, "error": null }));
}

/// Nothing else is served: no other path, no other method, no file beside the
/// page.
#[test]
fn nothing_else_is_served() {
    for path in ["/../Cargo.toml", "/src/main.rs", "/page.html"] {
        assert_eq!(
            answer(&format!("GET {path} HTTP/1.1"), &built(), page).status,
            "404 Not Found"
        );
    }
    for line in ["POST / HTTP/1.1", "", "GET"] {
        assert_eq!(answer(line, &built(), page).status, "405 Method Not Allowed");
    }
    let missing = answer("GET / HTTP/1.1", &built(), || {
        Err(std::io::Error::from(std::io::ErrorKind::NotFound))
    });
    assert_eq!(missing.status, "500 Internal Server Error");
}

/// A build that fails keeps the last sound and gives the message, and the next
/// good one clears it.
#[test]
fn a_failed_build_keeps_the_last_sound() {
    let mut build = built();
    build.take(Err("no".into()));
    assert_eq!((build.version, build.wasm.len()), (1, 3));
    assert_eq!(build.error.as_deref(), Some("no"));
    build.take(Ok(vec![4]));
    assert_eq!((build.version, build.error), (2, None));
}

/// A browser's request gets the whole answer.
#[test]
fn a_request_is_answered_over_a_connection() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        reply(stream, &Mutex::new(built())).unwrap();
    });
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .write_all(b"GET /lab.wasm HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut heard = Vec::new();
    stream.read_to_end(&mut heard).unwrap();
    server.join().unwrap();
    assert!(heard.starts_with(b"HTTP/1.1 200 OK\r\nContent-Type: application/wasm\r\nContent-Length: 3\r\n"));
    assert!(heard.ends_with(b"\r\n\r\n\x01\x02\x03"));
}
