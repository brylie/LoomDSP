//! The `kudelma-app` program. Everything it does is in the `kudelma_app` library.

// A release build on Windows is a windowed app, so a double-click opens no
// console beside it. Output sent to a file or a pipe still arrives. A debug
// build keeps the console, for its messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    kudelma_app::start_failure::report_panics();
    if let Err(error) = kudelma_app::run() {
        kudelma_app::start_failure::report(&error);
        std::process::exit(1);
    }
}
