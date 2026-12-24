//! Tests for `kudelma picture`, run on the built binary.

use kudelma_test::TempDir;
use std::process::Command;

/// The command writes the picture, titled with the patch's name, and prints
/// its description.
#[test]
fn picture_writes_a_titled_svg() {
    let temp = TempDir::new("cli-picture");
    let out = temp.path().join("picture.svg");
    let patch = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../patch-library/patches/analog-taps.ron"
    );
    let run = |out: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_kudelma"))
            .args(["picture", patch, "-o"])
            .arg(out)
            .output()
            .unwrap()
    };
    let done = run(&out);
    let stdout = String::from_utf8_lossy(&done.stdout);
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    let svg = std::fs::read_to_string(&out).unwrap();
    assert!(
        svg.starts_with("<svg ") && svg.contains("<title id=\"title\">"),
        "{svg}"
    );
    assert!(
        stdout.contains(" to Audio Out.") && svg.contains(stdout.trim()),
        "{stdout}"
    );

    let missing = temp.path().join("no-folder/picture.svg");
    assert!(!run(&missing).status.success());
}

/// The library build writes the picture that `kudelma picture` writes, beside
/// its description.
#[test]
fn the_library_build_writes_each_picture() {
    let temp = TempDir::new("cli-library-picture");
    let folder = temp.path().join("patches");
    std::fs::create_dir(&folder).unwrap();
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../patch-library/patches/modulation.ron"
    );
    std::fs::copy(source, folder.join("modulation.ron")).unwrap();
    let kudelma = |args: &[&std::ffi::OsStr]| {
        let done = Command::new(env!("CARGO_BIN_EXE_kudelma")).args(args).output().unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        String::from_utf8(done.stdout).unwrap()
    };
    let out = temp.path().join("library");
    kudelma(&[
        "library".as_ref(),
        "build".as_ref(),
        folder.as_ref(),
        "-o".as_ref(),
        out.as_ref(),
    ]);
    let alone = temp.path().join("alone.svg");
    let words = kudelma(&["picture".as_ref(), source.as_ref(), "-o".as_ref(), alone.as_ref()]);
    assert_eq!(
        std::fs::read(out.join("pictures/modulation.svg")).unwrap(),
        std::fs::read(&alone).unwrap()
    );
    let detail = std::fs::read_to_string(out.join("details/modulation.json")).unwrap();
    let detail: serde_json::Value = serde_json::from_str(&detail).unwrap();
    assert_eq!(detail["picture_description"], words.trim());
}
