//! Builds the page's WebAssembly file, and finds out when the source changed.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

/// The target the page runs on.
const TARGET: &str = "wasm32-unknown-unknown";

/// The crates whose source the page is built from, beside this one's folder.
const CRATES: [&str; 3] = ["kudelma-lab", "kudelma-dsp", "kudelma-analysis"];

/// The folder that holds the workspace's crates.
pub fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf()
}

/// The newest change under the source folders of the crates in `root`.
pub fn newest(root: &Path) -> Option<SystemTime> {
    CRATES
        .iter()
        .filter_map(|name| newest_in(&root.join(name).join("src")))
        .max()
}

/// The newest change of a Rust file under `folder`.
fn newest_in(folder: &Path) -> Option<SystemTime> {
    let entries = std::fs::read_dir(folder).ok()?;
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                newest_in(&path)
            } else if path.extension().is_some_and(|end| end == "rs") {
                entry.metadata().ok()?.modified().ok()
            } else {
                None
            }
        })
        .max()
}

/// The file Cargo made, from the messages it prints as JSON.
pub fn wasm_file(messages: &str) -> Option<PathBuf> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| message["reason"] == "compiler-artifact")
        .filter_map(|message| {
            let files = message["filenames"].as_array()?.clone();
            files
                .iter()
                .filter_map(|file| file.as_str())
                .find(|file| file.ends_with("kudelma_lab.wasm"))
                .map(PathBuf::from)
        })
        .next_back()
}

/// Builds the page's file and reads it, or gives the compiler's message.
pub fn build() -> Result<Vec<u8>, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .args(["build", "--release", "--lib", "--package", "kudelma-lab"])
        .args(["--target", TARGET, "--message-format", "json-render-diagnostics"])
        // Debug data makes the file hundreds of times larger.
        .env("CARGO_PROFILE_RELEASE_STRIP", "true")
        .current_dir(crates())
        .output()
        .map_err(|e| format!("cargo did not start: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let path = wasm_file(&String::from_utf8_lossy(&out.stdout)).ok_or("cargo made no WebAssembly file")?;
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests;
