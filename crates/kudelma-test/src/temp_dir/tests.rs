use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Two folders with one label differ, both start empty, and both are gone after
/// the guards drop, with what is in them.
#[test]
fn each_folder_is_fresh_and_removed_on_drop() {
    let (first, second) = (TempDir::new("temp-dir"), TempDir::new("temp-dir"));
    assert_ne!(first.path(), second.path());
    assert!(
        first
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("kudelma-temp-dir-")
    );
    assert_eq!(fs::read_dir(&first).unwrap().count(), 0);
    fs::create_dir(first.join("inside")).unwrap();
    fs::write(first.join("inside/file"), "text").unwrap();
    let paths = [first.0.clone(), second.0.clone()];
    drop((first, second));
    assert!(paths.iter().all(|path| !path.exists()));
}

/// A test that panics leaves no folder.
#[test]
fn a_panic_removes_the_folder() {
    let mut kept = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let dir = TempDir::new("temp-dir-panic");
        kept = Some(dir.0.clone());
        std::panic::resume_unwind(Box::new("the test failed"));
    }));
    assert!(result.is_err());
    assert!(!kept.unwrap().exists());
}

/// A thread that writes into the folder while the guard drops does not keep the
/// folder alive.
#[test]
fn a_writer_that_is_still_running_leaves_no_folder() {
    let dir = TempDir::new("temp-dir-writer");
    let path = dir.0.clone();
    let wrote = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let until = Instant::now() + Duration::from_millis(100);
            let mut name = 0;
            // Once at least, however late the thread runs, or the wait below
            // never ends.
            loop {
                let _ = fs::write(path.join(format!("file-{name}")), "text");
                wrote.store(true, Ordering::Release);
                name += 1;
                if Instant::now() >= until {
                    break;
                }
            }
        });
        while !wrote.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        drop(dir);
    });
    assert!(!path.exists());
}
