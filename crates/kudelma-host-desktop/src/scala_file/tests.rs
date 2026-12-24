use super::*;
use std::fs;

/// A folder of its own for one test, removed first if a run left it.
fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("kudelma-scala-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// A file reads into its tuning; one too large, one with a NUL, and a folder
/// are not Scala files; a broken one is refused with its line; and a missing
/// one cannot be read.
#[test]
fn a_file_reads_or_is_refused() {
    let dir = folder("read");
    let good = dir.join("just.scl");
    fs::write(&good, "! just.scl\nTwo\n2\n5/4\n2/1\n").unwrap();
    let file = read_scala(&good).expect("reads");
    assert_eq!(file.description(), "Two");
    assert_eq!(file.tuning().count(), 2);

    let large = dir.join("large.scl");
    let mut text = "Big\n1\n2/1\n".to_string();
    text.push_str(&"!".repeat(MAX_SCALA_BYTES as usize));
    fs::write(&large, text).unwrap();
    assert_eq!(read_scala(&large), Err(ScalaReadError::NotScala));

    let at_limit = dir.join("limit.scl");
    let mut text = "Big\n1\n2/1\n".to_string();
    text.push_str(&"!".repeat(MAX_SCALA_BYTES as usize - text.len()));
    fs::write(&at_limit, text).unwrap();
    assert!(read_scala(&at_limit).is_ok(), "64 KiB exactly is read");

    let binary = dir.join("sound.wav");
    fs::write(&binary, b"RIFF\0\0\0\0WAVE").unwrap();
    assert_eq!(read_scala(&binary), Err(ScalaReadError::NotScala));

    let broken = dir.join("broken.scl");
    fs::write(&broken, "Name\n2\nabc\n2/1\n").unwrap();
    let Err(ScalaReadError::Refused(error)) = read_scala(&broken) else {
        panic!("refused");
    };
    assert_eq!(error.line, Some(3));

    assert_eq!(read_scala(&dir), Err(ScalaReadError::NotScala));
    assert!(matches!(
        read_scala(&dir.join("missing.scl")),
        Err(ScalaReadError::Unreadable(io::ErrorKind::NotFound))
    ));
    fs::remove_dir_all(&dir).unwrap();
}
