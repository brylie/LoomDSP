//! Finding the built file and the newest change, with no build.

use super::*;
use std::time::Duration;

/// The file comes from the last message that names it, and other lines are
/// skipped.
#[test]
fn the_file_is_found_in_cargos_messages() {
    let messages = r#"{"reason":"compiler-artifact","filenames":["/t/libkudelma_dsp.rlib"]}
not json
{"reason":"compiler-artifact","filenames":["/t/kudelma_lab.wasm","/t/libkudelma_lab.rlib"]}
{"reason":"build-finished","success":true}"#;
    assert_eq!(wasm_file(messages), Some(PathBuf::from("/t/kudelma_lab.wasm")));
    assert_eq!(wasm_file("{}"), None);
}

/// A change to a Rust file in a nested folder is the newest. Another kind of
/// file, or another crate, does not count.
#[test]
fn the_newest_change_is_seen() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(newest(root.path()), None);
    let nested = root.path().join("kudelma-dsp/src/filter");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir_all(root.path().join("kudelma-app/src")).unwrap();
    let at = |name: &str, seconds: u64| {
        let path = root.path().join(name);
        std::fs::write(&path, "").unwrap();
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(time)
            .unwrap();
        time
    };
    let first = at("kudelma-dsp/src/lib.rs", 100);
    at("kudelma-dsp/src/notes.txt", 900);
    at("kudelma-app/src/lib.rs", 900);
    assert_eq!(newest(root.path()), Some(first));
    let second = at("kudelma-dsp/src/filter/svf.rs", 200);
    assert_eq!(newest(root.path()), Some(second));
}

/// The folder of the crates is the workspace's.
#[test]
fn the_crates_are_found() {
    assert!(crates().join("kudelma-lab/web/page.html").is_file());
    assert!(newest(&crates()).is_some());
}
