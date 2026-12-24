use super::*;
use kudelma_core::{input, output, param};
use kudelma_modules::{filter, io, midi};
use kudelma_test::TempDir;

/// Longest stats line, in columns, that `format_stats` may give for any
/// realistic value. Wider lines wrap in a narrow terminal panel.
const STATS_MAX_COLUMNS: usize = 60;

/// The stats line fits in a narrow terminal even for extreme values, so
/// it never wraps and the in-place update stays readable.
#[test]
fn stats_line_fits_narrow_terminal() {
    let worst = StatsSnapshot {
        last_load: 1.0,
        max_load: 9.999,
        smallest_buffer: 16,
        largest_buffer: 16384,
        overruns: 99_999,
        stream_errors: 99_999,
        ..Default::default()
    };
    let line = format_stats(&worst);
    assert!(line.chars().count() <= STATS_MAX_COLUMNS, "{line}");
    let typical = format_stats(&StatsSnapshot::default());
    assert!(typical.chars().count() <= 50, "{typical}");
}

/// The flags choose the plan: `--note` first, then `--no-midi`, then
/// `--midi`, and every port by default. Each plan opens what it says.
#[test]
fn midi_plans_open_what_the_flags_ask() {
    assert_eq!(MidiPlan::new(Some(60), true, Some("x")), MidiPlan::Hold(60));
    assert_eq!(MidiPlan::new(None, true, Some("x")), MidiPlan::Off);
    assert_eq!(MidiPlan::new(None, false, Some("key")), MidiPlan::Named("key"));
    assert_eq!(MidiPlan::new(None, false, None), MidiPlan::Every);

    let open = |plan| {
        let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::default());
        connect_live_midi(
            &mut parts.controller,
            &mut parts.engine,
            parts.midi,
            plan,
            || Ok(vec!["Keys".into(), "Pad".into(), "Drums".into()]),
            |name, _, _| {
                if name == "Drums" {
                    Err("busy".into())
                } else {
                    Ok(name.to_owned())
                }
            },
        )
    };
    let (ports, lines) = open(MidiPlan::Every).unwrap();
    assert_eq!(ports, ["Keys", "Pad"]);
    assert_eq!(lines.len(), 3);
    assert_eq!(open(MidiPlan::Named("key")).unwrap().0, ["Keys"]);
    assert!(open(MidiPlan::Named("x")).is_err());
    assert_eq!(open(MidiPlan::Off).unwrap().1, ["midi:   off"]);
    assert!(open(MidiPlan::Hold(60)).unwrap().1[0].contains("holding note 60"));
}

/// Every opened MIDI port gets its own line, a port that failed is
/// reported after them, and the hint shows only when nothing opened.
#[test]
fn midi_lines_list_every_port_and_each_failure() {
    let lines = midi_lines(&["Keys", "Pad"], &["Drums: busy".to_string()]);
    assert_eq!(
        lines,
        ["midi:   Keys", "midi:   Pad", "midi:   could not open Drums: busy"]
    );
    let none = midi_lines(&[], &[]);
    assert_eq!(none.len(), 1);
    assert!(none[0].contains("no MIDI input found"), "{none:?}");
}

/// The play line fits in 50 columns for ordinary audio numbers.
#[test]
fn play_line_fits_50_columns_for_ordinary_values() {
    let ordinary = StatsSnapshot {
        last_load: 0.999,
        max_load: 0.999,
        smallest_buffer: 4096,
        largest_buffer: 4096,
        ..Default::default()
    };
    let line = format_stats(&ordinary);
    assert!(line.chars().count() <= 50, "{line}");
}

/// A device must render during the rehearsal and keep going through every
/// observed interval, including when it dies without a reported xrun.
#[test]
fn a_live_stress_run_requires_continuing_audio() {
    let mut stats = StatsSnapshot {
        callbacks: 1,
        frames: 128,
        ..Default::default()
    };
    let mut run = StressProgress::new(stats.frames);
    assert!(!run.passed(&stats, 0));
    stats.frames += 128;
    run.observe(stats.frames, Duration::from_millis(400));
    assert!(run.passed(&stats, 0));
    stats.is_dead = true;
    assert!(!run.passed(&stats, 0));
    stats.is_dead = false;
    run.observe(stats.frames, Duration::from_millis(1000));
    assert!(run.passed(&stats, 0));
    run.observe(stats.frames, Duration::from_millis(1400));
    run.observe(stats.frames, Duration::from_millis(1450));
    assert_eq!(run.stalls, 1);
    stats.frames += 128;
    run.observe(stats.frames, Duration::from_millis(1500));
    assert!(
        !run.passed(&stats, 0),
        "a later recovery keeps the earlier stall on record"
    );
}

/// A stream that rendered before the rehearsal and then stopped must fail the live command.
#[test]
fn a_previously_playing_stream_fails_the_live_rehearsal_when_it_stops() {
    let parts = kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::default());
    let tape = kudelma_host_desktop::Tape::new();
    let audio = AudioOutput::stepped(48_000, 128, &tape).start(parts.engine).unwrap();
    tape.step(128);
    let live = Live {
        stats: audio.stats().clone(),
        audio,
        _midi: Vec::new(),
        controller: parts.controller,
    };
    assert_eq!(live.stats.snapshot().frames, 128);
    assert_eq!(
        stress_stream(live, Duration::from_secs(1), 2.0).unwrap(),
        ExitCode::FAILURE
    );
}

/// The patch at `path` with no options.
pub(crate) fn source(path: &Path) -> PatchArgs {
    PatchArgs {
        patch: path.to_path_buf(),
        library: None,
    }
}

/// A stress rehearsal needs a finite rate and enough time to render audio.
#[test]
fn an_empty_stress_rehearsal_is_rejected() {
    for (flag, value) in [("--seconds", "0"), ("--seconds", "NaN"), ("--rate", "inf")] {
        assert!(Cli::try_parse_from(["kudelma", "stress", "test.ron", flag, value]).is_err());
    }
    let error = stress_offline(&source(Path::new("test.ron")), 0.0001, 20.0, 60, OutputSafety::Off).unwrap_err();
    assert!(error.to_string().contains("shorter than one audio buffer"));
}

/// The whole stress line fits in one row for an ordinary run: up to 99 s,
/// 9,999 edits, and usual audio numbers. Extreme values may still wrap.
#[test]
fn stress_line_fits_narrow_terminal() {
    let ordinary = StatsSnapshot {
        last_load: 0.999,
        max_load: 0.999,
        smallest_buffer: 4096,
        largest_buffer: 4096,
        ..Default::default()
    };
    let line = format_stress_line(99.0, 9_999, &ordinary);
    assert!(line.chars().count() <= 50, "{line}");
}

/// Verbose output shows each label and description, and no line is wider
/// than the narrow-terminal limit.
#[test]
fn verbose_modules_show_text_within_columns() {
    let mut out = Vec::new();
    write_modules(&mut out, &kudelma_modules::registry(), true).unwrap();
    let text = String::from_utf8(out).unwrap();
    let d = kudelma_modules::registry()
        .iter()
        .find(|d| !d.inputs.is_empty())
        .unwrap();
    let p = &d.inputs[0];
    assert!(text.contains(&format!("{}: ", p.label)), "{}", p.label);
    let word = p.description.split_whitespace().next().unwrap();
    assert!(text.contains(word));
    // Module summary lines are long by design; only port text is held to the limit.
    for line in text.lines().filter(|l| l.starts_with(' ')) {
        assert!(line.chars().count() <= MODULES_MAX_COLUMNS, "{line}");
    }
}

/// Without `--verbose`, only the module lines are written.
#[test]
fn plain_modules_have_no_port_lines() {
    let mut out = Vec::new();
    write_modules(&mut out, &kudelma_modules::registry(), false).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.lines().all(|l| !l.starts_with(' ')));
}

/// Long text wraps onto several indented lines.
#[test]
fn long_text_wraps() {
    let mut out = Vec::new();
    write_text(&mut out, "Label", &"word ".repeat(30)).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.lines().count() > 1);
    assert!(
        text.lines()
            .all(|l| l.starts_with("        ") && l.chars().count() <= MODULES_MAX_COLUMNS)
    );
}

/// A single word wider than the line is split, not left to wrap.
#[test]
fn oversized_word_is_split() {
    let mut out = Vec::new();
    write_text(&mut out, "", &"x".repeat(120)).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.lines().count() >= 3);
    assert!(text.lines().all(|l| l.chars().count() <= MODULES_MAX_COLUMNS));
}

/// Registry notes print under `module notes:`; none prints nothing.
#[test]
fn notes_print_only_when_present() {
    use kudelma_core::{Channels, ModuleDescriptor, ModuleRole, Panel, PortDefault, PortSpec, SignalType};
    static QUIET: ModuleDescriptor = ModuleDescriptor {
        id: "test.quiet",
        version: 1,
        name: "Quiet",
        category: "Test",
        family: kudelma_core::Family::Interface,
        description: "",
        inputs: &[PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        }],
        outputs: &[PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Audio,
            description: "Output.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        }],
        params: &[],
        role: ModuleRole::UnitDelay,
        panel: Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    let mut out = Vec::new();
    write_notes(&mut out, &Registry::new()).unwrap();
    assert!(out.is_empty());
    let mut registry = Registry::new();
    registry.register(&QUIET).unwrap();
    write_notes(&mut out, &registry).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "  module notes:\n    test.quiet: input `in` has no description\n"
    );
}

/// `--markdown` writes the pages, `--check` then passes, and fails once
/// a page is out of date or for an unknown module.
#[test]
fn markdown_writes_then_checks() {
    let temp = TempDir::new("cli-markdown");
    // A folder that does not exist yet, as on a first run.
    let dir = temp.path().join("modules");
    assert_eq!(markdown(&dir, true).unwrap(), ExitCode::FAILURE);
    assert_eq!(markdown(&dir, false).unwrap(), ExitCode::SUCCESS);
    assert_eq!(markdown(&dir, true).unwrap(), ExitCode::SUCCESS);
    assert_eq!(markdown(&dir, false).unwrap(), ExitCode::SUCCESS);
    std::fs::write(dir.join("core.gone.module.md"), "Old notes.\n").unwrap();
    assert_eq!(markdown(&dir, false).unwrap(), ExitCode::FAILURE);
    assert_eq!(markdown(&dir, true).unwrap(), ExitCode::FAILURE);
}

/// The live player hands its MIDI input the sender for the mapped patch's engine.
#[test]
fn live_midi_input_updates_a_mapping_in_the_played_patch() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron");
    let mut parts = load_engine(&source(&path), EngineConfig::default()).unwrap().parts;
    let target = ModuleId(4);
    let param = param!(filter::SVF, "cutoff").index();
    let control = kudelma_core::MidiControl {
        channel: 0,
        controller: 74,
    };
    parts.controller.map_midi(control, target, param).unwrap();
    parts.controller.commit().unwrap();
    let (ports, _) = connect_live_midi(
        &mut parts.controller,
        &mut parts.engine,
        parts.midi,
        MidiPlan::Named("QA controller"),
        || Ok(vec!["QA controller".into()]),
        |wanted, sender, id| {
            assert_eq!(wanted, "QA controller");
            assert!(kudelma_host_desktop::send_midi(
                sender,
                MidiEvent::control_change(0, 0, 74, 127).from_input(id)
            ));
            Ok("QA controller")
        },
    )
    .unwrap();
    assert_eq!(ports, ["QA controller"]);
    parts.engine.process(&mut [0.0; 64], &mut [0.0; 64]);
    assert_eq!(parts.controller.sync_midi(), [(target, param)]);
    let node = parts.controller.graph().node(target).unwrap();
    assert_eq!(node.params[param], node.spec(param).unwrap().max);
}

/// Releasing middle C on one CLI input preserves the same note on another.
#[test]
fn every_physical_midi_port_owns_its_notes() {
    let mut parts = kudelma_core::create_engine(
        kudelma_modules::registry(),
        EngineConfig {
            output_safety: kudelma_core::OutputSafety::Off,
            ..EngineConfig::default()
        },
    );
    let c = &mut parts.controller;
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    let output = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "gate"),
        output,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    let (mut keyboards, _) = connect_live_midi(
        c,
        &mut parts.engine,
        parts.midi,
        MidiPlan::Every,
        || Ok(vec!["Keys".into(), "Pad".into()]),
        |_, sender, input| Ok(kudelma_host_desktop::MidiInputState::for_input(sender.clone(), input)),
    )
    .unwrap();
    let mut gate = || {
        let mut left = [0.0; 1024];
        parts.engine.process(&mut left, &mut [0.0; 1024]);
        left[1023]
    };
    keyboards[0].receive(&[0x90, 60, 100]);
    keyboards[1].receive(&[0x90, 60, 100]);
    assert_eq!(gate(), 1.0);
    keyboards[0].receive(&[0x80, 60, 0]);
    assert_eq!(gate(), 1.0);
    keyboards[1].receive(&[0x80, 60, 0]);
    assert_eq!(gate(), 0.0);
}

/// A run says which modules are silent, as their audio has no room at its rate. It is not
/// refused, as the rate is the run's and not the patch's (module-data.md, Every way in).
#[test]
fn a_run_says_what_is_silent() {
    let temp = TempDir::new("cli-silent");
    let dir = temp.path();
    std::fs::create_dir(dir.join("big.audio")).unwrap();
    let format = kudelma_codecs::flac::Format {
        sample_rate: 8_000,
        channels: 2,
        bits: 16,
    };
    let mut writer = kudelma_codecs::flac::Writer::new(format).unwrap();
    writer.write(&[&[0; 16_000], &[0; 16_000]]).unwrap();
    std::fs::write(dir.join("big.audio/a.flac"), writer.finish().unwrap()).unwrap();
    // One file. At 192 kHz its two seconds take 3 MB in each place.
    let module =
        |id| format!("(id: {id}, kind: \"test.data@1\", data: {{\"audio\": Buffer(file: \"big.audio/a.flac\")}})");
    let modules: Vec<String> = (1..=400).map(module).collect();
    let path = dir.join("big.ron");
    let text = format!("Patch(version: 1, modules: [{}])", modules.join(", "));
    std::fs::write(&path, text).unwrap();
    let registry = || {
        let mut registry = kudelma_modules::registry();
        let modules = Arc::get_mut(&mut registry).unwrap();
        kudelma_modules::test_modules::register(modules).unwrap();
        registry
    };
    let config = || EngineConfig::with_sample_rate(192_000.0);
    let source = source(&path);
    let (_, lines) = load_with(registry(), &source, config()).unwrap();
    let silent = "warning: Could not convert the audio of \"Test Data\" for 192 kHz";
    assert!(lines.iter().any(|line| line.starts_with(silent)), "{lines:?}");
}

/// A loaded patch has the levels of every wavetable built before it plays,
/// so a render plays the chosen table from the first frame (wavetables.md,
/// rule 15). No other test here builds Pulse width.
#[test]
fn a_loaded_patch_has_its_wavetables_built() {
    let temp = TempDir::new("cli-wavetable");
    let path = temp.path().join("table.ron");
    let module = r#"(id: 1, kind: "test.wavetable@1", data: {"wavetable": Buffer(builtin: "pulse_width")})"#;
    std::fs::write(&path, format!("Patch(version: 1, modules: [{module}])")).unwrap();
    let mut registry = kudelma_modules::registry();
    let modules = Arc::get_mut(&mut registry).unwrap();
    kudelma_modules::test_modules::register(modules).unwrap();
    let (loaded, _) = load_with(registry, &source(&path), EngineConfig::default()).unwrap();
    assert!(loaded.parts.controller.levels_to_build().is_empty());
}

/// `kudelma library build` checks every library patch against this build's
/// modules and writes the index, the detail files, and the patches
/// (patch-library.md, rule 1).
#[test]
fn library_build_writes_the_real_library() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches");
    let out = TempDir::new("cli-library");
    let code = library_build(&folder, out.path(), Some("2026-12-14T10:00:00Z".into())).expect("the library builds");
    assert_eq!(code, ExitCode::SUCCESS);
    let index = std::fs::read_to_string(out.path().join("index.json")).unwrap();
    assert!(index.contains(r#""built":"2026-12-14T10:00:00Z""#), "{index}");
    assert!(out.path().join("details/subtractive.json").is_file());
    assert!(out.path().join("patches/subtractive.ron").is_file());
}
