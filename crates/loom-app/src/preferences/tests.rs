use super::*;
use crate::recovery::tests::TempDir;

fn temp_dir(name: &str) -> TempDir {
    TempDir::new(&format!("prefs-{name}"))
}

/// The full rig configuration, including MIDI clock, reads back as written.
#[test]
fn a_full_file_reads_back() {
    let preferences = Preferences {
        output_safety: OutputSafety::Clean,
        show_activity: false,
        patch_map: MapMode::Always,
        reduced_motion: ReducedMotion::On,
        audio: AudioPrefs {
            device: DeviceChoice::Named("MOTU M4".into()),
            input: InputChoice::Named("Microphone".into()),
            sample_rate: RateChoice::Hz(96_000),
            buffer: BufferChoice::Frames(128),
        },
        panic: Some(PanicPref::Cc(0, 123)),
        midi: MidiPrefs {
            clock_source: Some("Keys".into()),
            send_clock: vec!["Synth".into()],
            off: vec!["Pad Controller MIDI 1".into()],
        },
        author: "Ada Lovelace".into(),
        licence: Some("CC-BY-SA-4.0".into()),
        library: Some(PathBuf::from("/music/Library")),
    };
    let text = to_text(&preferences);
    assert_eq!(
        text,
        r#"(
    version: 1,
    output_safety: "clean",
    show_activity: false,
    patch_map: Always,
    reduced_motion: On,
    audio: (
        device: Named("MOTU M4"),
        input: Named("Microphone"),
        sample_rate: Hz(96000),
        buffer: Frames(128),
    ),
    midi: (
        off: [
            "Pad Controller MIDI 1",
        ],
        clock_source: Some("Keys"),
        send_clock: [
            "Synth",
        ],
    ),
    panic: Some(Cc(0, 123)),
    author: "Ada Lovelace",
    default_license: Some("CC-BY-SA-4.0"),
    library: Some("/music/Library"),
)
"#
    );
    assert_eq!(parse(&text).unwrap(), (preferences, Vec::new()));
}

/// patch-metadata.md, Defaults: a default licence that is not SPDX falls
/// back to "No default" with a note, so the app never picks a licence the
/// user did not choose. A missing library uses the default folder.
#[test]
fn a_bad_default_licence_falls_back_to_no_default() {
    let (preferences, notes) = parse(r#"(default_license: Some("my terms"), author: "Sam")"#).unwrap();
    assert_eq!(preferences.licence, None);
    assert_eq!(preferences.author, "Sam");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("default_license"), "{notes:?}");
    assert_eq!(
        Preferences::default().library_folder(),
        None,
        "tests never see the real Documents"
    );
    let (preferences, _) = parse(r#"(library: Some("/music"))"#).unwrap();
    assert_eq!(preferences.library_folder(), Some(PathBuf::from("/music")));
}

#[test]
fn missing_fields_take_their_defaults() {
    let (preferences, notes) = parse("(output_safety: \"off\")").unwrap();
    assert_eq!(preferences.output_safety, OutputSafety::Off);
    assert!(preferences.show_activity);
    assert_eq!(preferences.audio, AudioPrefs::default());
    assert!(notes.is_empty());
    let (preferences, _) = parse("(audio: (device: Named(\"Fake B\")))").unwrap();
    assert_eq!(preferences.audio.device, DeviceChoice::Named("Fake B".into()));
    assert_eq!(preferences.audio.sample_rate, RateChoice::DeviceDefault);
}

#[test]
fn a_bad_value_falls_back_alone() {
    let text =
        "(output_safety: \"loud\", audio: (sample_rate: Hz(\"fast\"), buffer: Frames(256)), midi: (off: [\"Pad\"]))";
    let (preferences, notes) = parse(text).unwrap();
    assert_eq!(preferences.output_safety, OutputSafety::LowLatency);
    assert_eq!(preferences.audio.sample_rate, RateChoice::DeviceDefault);
    assert_eq!(preferences.audio.buffer, BufferChoice::Frames(256));
    assert_eq!(preferences.midi.off, ["Pad"]);
    assert_eq!(
        notes,
        [
            "Preferences: unknown output_safety \"loud\". Using \"low-latency\".",
            "Preferences: unknown audio.sample_rate Hz(\"fast\"). Using DeviceDefault.",
        ]
    );
}

#[test]
fn unknown_settings_are_ignored_and_named() {
    let (preferences, notes) = parse("(theme: \"dark\", audio: (channels: 4, device: SystemDefault))").unwrap();
    assert_eq!(preferences, Preferences::default());
    assert_eq!(
        notes,
        [
            "Preferences: ignored unknown setting \"theme\".",
            "Preferences: ignored unknown setting \"audio.channels\".",
        ]
    );
}

#[test]
fn no_file_gives_the_defaults_and_creates_nothing() {
    let dir = temp_dir("none");
    let path = dir.join(FILE_NAME);
    let (store, notes) = Store::open(Some(path.clone()));
    assert_eq!(store.saved(), &Preferences::default());
    assert!(notes.is_empty());
    assert!(!path.exists());
}

#[test]
fn a_broken_file_is_kept_aside_on_the_first_write() {
    let dir = temp_dir("broken");
    let path = dir.join(FILE_NAME);
    std::fs::write(&path, "(output_safety: \"clean\"").unwrap();
    let (mut store, notes) = Store::open(Some(path.clone()));
    assert_eq!(store.saved().output_safety, OutputSafety::LowLatency);
    assert_eq!(notes.len(), 1);
    assert!(notes[0].starts_with(&format!("Could not read preferences \"{}\": ", path.display())));
    assert!(notes[0].ends_with(". Using defaults."));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "(output_safety: \"clean\"",
        "unchanged"
    );

    let mut preferences = store.saved().clone();
    preferences.output_safety = OutputSafety::Clean;
    store.save(preferences).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("preferences.broken.ron")).unwrap(),
        "(output_safety: \"clean\""
    );
    assert_eq!(load(&path).preferences.output_safety, OutputSafety::Clean);
}

#[test]
fn each_rig_keeps_its_own_broken_copy() {
    let dir = temp_dir("rigs");
    for rig in ["studio", "stage"] {
        let path = dir.join(format!("{rig}.ron"));
        std::fs::write(&path, format!("{rig} (")).unwrap();
        let (mut store, _) = Store::open(Some(path));
        let mut preferences = store.saved().clone();
        preferences.midi.set("Pad", false);
        store.save(preferences).unwrap();
    }
    for rig in ["studio", "stage"] {
        assert_eq!(
            std::fs::read_to_string(dir.join(format!("{rig}.broken.ron"))).unwrap(),
            format!("{rig} (")
        );
    }
}

#[test]
fn saving_what_is_saved_does_not_write() {
    let dir = temp_dir("same");
    let path = dir.join(FILE_NAME);
    let mut store = Store::at(Some(path.clone()));
    store.save(Preferences::default()).unwrap();
    assert!(!path.exists(), "nothing changed, nothing written");
    let mut preferences = Preferences::default();
    preferences.audio.buffer = BufferChoice::Frames(64);
    store.save(preferences.clone()).unwrap();
    let written = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    store.save(preferences).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), written);
}

#[test]
fn a_failed_write_keeps_the_value_for_this_run() {
    let dir = temp_dir("readonly");
    // A file where the folder should be: the folder cannot be made.
    let blocker = dir.join("blocked");
    std::fs::write(&blocker, "").unwrap();
    let mut store = Store::at(Some(blocker.join(FILE_NAME)));
    let preferences = Preferences {
        output_safety: OutputSafety::Clean,
        ..Preferences::default()
    };
    let error = store.save(preferences).unwrap_err();
    assert!(error.ends_with("The change applies until you quit."), "{error}");
    assert_eq!(store.saved().output_safety, OutputSafety::Clean);
}

#[test]
fn the_default_path_follows_each_os() {
    let env = |vars: &'static [(&'static str, &'static str)]| {
        move |name: &str| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string())
    };
    assert_eq!(
        path_for(Os::Mac, env(&[("HOME", "/Users/ada")])),
        Some(PathBuf::from(
            "/Users/ada/Library/Application Support/LoomDSP/preferences.ron"
        ))
    );
    assert_eq!(
        path_for(Os::Windows, env(&[("LOCALAPPDATA", "C:/Users/ada/AppData/Local")])),
        Some(PathBuf::from("C:/Users/ada/AppData/Local/LoomDSP/preferences.ron"))
    );
    assert_eq!(
        path_for(Os::Unix, env(&[("HOME", "/home/ada"), ("XDG_CONFIG_HOME", "/cfg")])),
        Some(PathBuf::from("/cfg/loomdsp/preferences.ron"))
    );
    for unset in [
        &[("HOME", "/home/ada")][..],
        &[("HOME", "/home/ada"), ("XDG_CONFIG_HOME", "")],
    ] {
        assert_eq!(
            path_for(Os::Unix, env(unset)),
            Some(PathBuf::from("/home/ada/.config/loomdsp/preferences.ron"))
        );
    }
    assert_eq!(path_for(Os::Windows, env(&[])), None);
}

/// Reduced motion reads back; a value the app does not know falls back to
/// Follow system alone, with a note; and a file with none follows the
/// system (preferences.md, Reduced motion).
#[test]
fn reduced_motion_reads_and_falls_back_to_follow_system() {
    let (preferences, notes) = parse("(reduced_motion: Off)").unwrap();
    assert_eq!(preferences.reduced_motion, ReducedMotion::Off);
    assert!(notes.is_empty());
    let (preferences, _) = parse("()").unwrap();
    assert_eq!(preferences.reduced_motion, ReducedMotion::FollowSystem);
    let (preferences, notes) = parse("(reduced_motion: Sometimes, patch_map: Hidden)").unwrap();
    assert_eq!(preferences.reduced_motion, ReducedMotion::FollowSystem);
    assert_eq!(
        preferences.patch_map,
        MapMode::Hidden,
        "the other fields keep their values"
    );
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("reduced_motion"), "{notes:?}");
}

/// On and Off are themselves; Follow system reduces for the system's
/// Reduce and, while the first read is on its way, for Reading; it shows
/// full motion for Allow and Unknown (preferences.md, How the app knows
/// the system's setting).
#[test]
fn reduced_motion_resolves_with_the_system() {
    use loom_ui::Motion;
    for system in [Motion::Reduce, Motion::Allow, Motion::Unknown, Motion::Reading] {
        assert!(ReducedMotion::On.resolve(system));
        assert!(!ReducedMotion::Off.resolve(system));
    }
    assert!(ReducedMotion::FollowSystem.resolve(Motion::Reduce));
    assert!(ReducedMotion::FollowSystem.resolve(Motion::Reading));
    assert!(!ReducedMotion::FollowSystem.resolve(Motion::Allow));
    assert!(!ReducedMotion::FollowSystem.resolve(Motion::Unknown));
    assert_eq!(
        ReducedMotion::FollowSystem.line(Motion::Unknown),
        "Your system gives no setting, so full motion is shown. Choose On to reduce it."
    );
    assert_eq!(
        ReducedMotion::FollowSystem.line(Motion::Reading),
        "Reading your system's setting."
    );
}
