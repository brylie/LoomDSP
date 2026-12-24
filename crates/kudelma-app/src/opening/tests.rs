use crate::{App, Args};
use kudelma_host_desktop::audio_file::{FILES, Limit};
use kudelma_test::TempDir;

/// A patch `big.ron` whose audio file is one byte past the limit of files, and how the
/// app starts with it. Its end is empty, so it takes no disk.
fn big(name: &str) -> (TempDir, Args) {
    let dir = TempDir::new(name);
    std::fs::create_dir(dir.join("big.audio")).unwrap();
    let audio = std::fs::File::create(dir.join("big.audio/a.flac")).unwrap();
    audio.set_len(FILES + 1).unwrap();
    std::fs::write(
        dir.join("big.ron"),
        r#"Patch(version: 1, modules: [(id: 7, kind: "test.data@1", data: {"audio": Buffer(file: "big.audio/a.flac")})])"#,
    )
    .unwrap();
    let mut args = crate::tests::app_args();
    args.test_modules = true;
    args.patch = Some(dir.join("big.ron"));
    (dir, args)
}

/// What a run says that nobody answers.
fn refused() -> String {
    format!("Could not open \"big.ron\": {}.", Limit::Files.of_opened())
}

/// A run that measures itself does not start with a patch past a limit, also when a
/// control client drives it. Nothing on the command line changes that.
#[test]
fn a_measured_run_refuses_a_patch_past_a_limit() {
    let (dir, args) = big("opening-measured");
    for driven in [false, true] {
        let mut args = args.clone();
        args.bench.measure = true;
        if driven {
            args.control.control_script = Some(dir.join("none.jsonl"));
        }
        assert_eq!(App::start(args).err(), Some(refused()));
    }
}

/// A run that measures itself does not start with an empty patch in place of one that it
/// cannot read. A window does.
#[test]
fn a_measured_run_does_not_measure_an_empty_patch() {
    let (dir, mut args) = big("opening-measured-missing");
    args.patch = Some(dir.join("none.ron"));
    assert!(App::start(args.clone()).is_ok());
    args.bench.measure = true;
    assert!(App::start(args).is_err());
}

/// A run with no window refuses a patch past a limit in the same way.
#[test]
fn a_run_with_no_window_refuses_a_patch_past_a_limit() {
    let (dir, mut args) = big("opening-headless");
    assert_eq!(crate::snapshot::headless(&args).err(), Some(refused()));
    let png = dir.join("out.png");
    args.view.screenshot = Some(png.clone());
    assert_eq!(crate::screenshot::run(&args, &png).err(), Some(refused()));
}
