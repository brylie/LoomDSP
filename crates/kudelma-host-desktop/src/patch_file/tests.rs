use super::*;
use kudelma_test::TempDir;
use std::fs;

/// A patch or an item is a regular file, or a link to one. A pipe that nothing writes to,
/// and a folder, are refused at once.
#[test]
fn only_a_regular_file_is_read() {
    let dir = TempDir::new("patch-file");
    let library = FolderLibrary {
        root: dir.path().to_path_buf(),
    };
    fs::write(dir.path().join("a.ron"), "Patch(version: 1)").unwrap();
    assert!(load(dir.path().join("a.ron")).is_ok());
    assert!(library.read("a.ron").is_ok());
    assert!(matches!(library.read_within("a.ron", 17), (Ok(_), 17)));
    assert_eq!(library.read_within("a.ron", 16), (Err(LibraryError::NotRead), 0));
    assert_eq!(library.read_within("none.ron", 17), (Err(LibraryError::Missing), 0));
    assert_eq!(library.read("none.ron").unwrap_err(), LibraryError::Missing);
    fs::create_dir(dir.path().join("folder.ron")).unwrap();
    assert!(load(dir.path().join("folder.ron")).is_err());

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.path().join("a.ron"), dir.path().join("link.ron")).unwrap();
        assert!(load(dir.path().join("link.ron")).is_ok());
        let pipe = dir.path().join("pipe.ron");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        if made.is_ok_and(|status| status.success()) {
            let text = load(&pipe).unwrap_err().to_string();
            assert!(text.ends_with("pipe.ron: it is not a plain file"), "{text}");
            assert!(matches!(library.read("pipe.ron"), Err(LibraryError::Unreadable(_))));
        }
    }
}
