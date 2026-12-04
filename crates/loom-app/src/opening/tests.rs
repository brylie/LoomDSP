use crate::{App, Args};
use loom_test::TempDir;

/// A patch `big.ron` whose file is larger than the usual limit, and how the app starts
/// with it.
fn big(name: &str) -> (TempDir, Args) {
    let dir = TempDir::new(name);
    std::fs::create_dir(dir.join("big.audio")).unwrap();
    let audio = std::fs::File::create(dir.join("big.audio/a.flac")).unwrap();
    audio.set_len(70_000_000).unwrap();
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
const REFUSED: &str = "Could not open \"big.ron\": it holds 70 MB of audio and needs about 0 MB of memory. \
                       Use --large-audio to open it.";

/// A run that measures itself does not start with large audio, unless the command line
/// says yes, and so it does when a control client drives it too.
#[test]
fn a_measured_run_does_not_start_with_large_audio() {
    let (dir, args) = big("opening-measured");
    for driven in [false, true] {
        let mut args = args.clone();
        args.bench.measure = true;
        if driven {
            args.control.control_script = Some(dir.join("none.jsonl"));
        }
        assert_eq!(App::start(args.clone()).err().as_deref(), Some(REFUSED));
        args.large_audio = true;
        let app = App::start(args).unwrap();
        assert_eq!(app.session.document.file(), Some(&*dir.join("big.ron")));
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

/// A run with no window refuses large audio in the same way.
#[test]
fn a_run_with_no_window_refuses_large_audio() {
    let (dir, mut args) = big("opening-headless");
    assert_eq!(crate::snapshot::headless(&args).err().as_deref(), Some(REFUSED));
    let png = dir.join("out.png");
    args.view.screenshot = Some(png.clone());
    assert_eq!(crate::screenshot::run(&args, &png).err().as_deref(), Some(REFUSED));
    args.large_audio = true;
    assert!(crate::snapshot::headless(&args).is_ok());
}

/// Only the command line says yes: no environment variable is read for it.
#[test]
fn nothing_but_the_command_line_says_yes() {
    use clap::CommandFactory;
    let command = Args::command();
    let flag = command
        .get_arguments()
        .find(|arg| arg.get_id() == "large_audio")
        .expect("the flag");
    assert_eq!(flag.get_long(), Some("large-audio"));
    assert!(flag.get_default_values().is_empty());
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut said = Vec::new();
    let mut folders = vec![source.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|ending| ending == "rs")
                && !path.strip_prefix(&source).unwrap().to_string_lossy().contains("tests")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                for yes in [".large_audio", "Consent::LargeAudio"] {
                    for line in text.lines().filter(|line| line.contains(yes)) {
                        said.push((
                            path.file_name().unwrap().to_string_lossy().into_owned(),
                            line.trim().to_owned(),
                        ));
                    }
                }
            }
        }
    }
    said.sort();
    let said: Vec<(&str, &str)> = said.iter().map(|(file, line)| (file.as_str(), line.as_str())).collect();
    assert_eq!(
        said,
        [
            // For tests only.
            (
                "file_commands.rs",
                "let opened = read.open_soon(registry, next.rate, Consent::LargeAudio);"
            ),
            ("lib.rs", "match self.large_audio {"),
            ("lib.rs", "true => Consent::LargeAudio,"),
        ],
        "the flag is read in one place"
    );
}
