//! `loom`: the LoomDSP command-line tool.
//!
//! Phase 0 has no UI yet. This tool proves the engine works end to end:
//! load a patch, play it with a MIDI controller, render it to a file, and
//! stress-test live editing. It also writes the module help pages
//! (`loom modules --markdown`, `docs/design/help-pages.md`).

mod analyze;
mod capture;
mod help_pages;
mod midi_port;
mod play;

use clap::{Parser, Subcommand};
use loom_core::ModuleNames;
use loom_core::{Controller, EngineConfig, EngineParts, MidiEvent, ModuleId, OutputSafety, Registry};
use loom_host_desktop::patch_file::{FolderLibrary, load};
use loom_host_desktop::{AudioOptions, AudioOutput, StatsSnapshot};
use loom_patch::{Library, Patch, PreparedPatch};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(name = "loom", version, about = "LoomDSP command-line tool")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List available modules, or write their help pages.
    Modules {
        /// Show ports and parameters.
        #[arg(short, long)]
        verbose: bool,
        /// Write one Markdown help page per module and role, plus an
        /// index (README.md), instead of listing. Text below a page's marker
        /// line is kept. The repository's pages are in docs/modules
        /// (`mise run help-pages`).
        #[arg(long, value_name = "DIR")]
        markdown: Option<PathBuf>,
        /// With --markdown: write nothing, and fail if any page is out of
        /// date.
        #[arg(long, requires = "markdown")]
        check: bool,
    },
    /// List audio output and input devices and MIDI input ports.
    Devices,
    /// Load a patch and report what the compiler found (feedback loops,
    /// inserted delays).
    Check {
        #[command(flatten)]
        source: PatchArgs,
    },
    /// Render a patch to a 32-bit float stereo WAV file.
    Render {
        #[command(flatten)]
        source: PatchArgs,
        /// Output WAV file.
        #[arg(short, long)]
        output: PathBuf,
        /// Length in seconds.
        #[arg(long, default_value_t = 4.0)]
        seconds: f32,
        /// Sample rate in Hz.
        #[arg(long, default_value_t = 48_000)]
        sample_rate: u32,
        /// Host buffer size used while rendering. The result does not depend
        /// on it; this option exists to prove that.
        #[arg(long, default_value_t = 128)]
        block: usize,
        /// MIDI notes to play one after another (repeat the option).
        #[arg(long = "note")]
        notes: Vec<u8>,
        /// Length of each note in seconds.
        #[arg(long, default_value_t = 1.0)]
        note_length: f32,
        /// Safety stage on the output: low-latency, clean, or off. Off by
        /// default, so the file is what the patch really makes (ADR-0019).
        #[arg(long, default_value_t = OutputSafety::Off)]
        output_safety: OutputSafety,
    },
    /// Measure a WAV file: peak, clipping, largest step, DC, and RMS, with
    /// optional checks for scripts (docs/design/audio-qa.md).
    ///
    /// Exit status: 0 when every check given passes, 1 when one fails, and 2
    /// when the run could not measure: the file cannot be read, an option is
    /// not usable, or `--max-dc` is given for a part of 1 s or less.
    Analyze(analyze::Options),
    /// Create a virtual MIDI controller and play the notes read on standard
    /// input: `on NOTE [VELOCITY]`, `off NOTE`, `wait MS`. macOS and Linux
    /// only. The app lists it as a MIDI input, so start this first.
    MidiPort(midi_port::Options),
    /// Record an audio input, such as a loopback device, to a WAV file, to
    /// check what reached a device (docs/design/audio-qa.md).
    Capture(capture::Options),
    /// Play a patch live with a MIDI controller.
    Play {
        #[command(flatten)]
        source: PatchArgs,
        #[command(flatten)]
        audio: AudioArgs,
        /// Hold this MIDI note, for testing without a controller.
        #[arg(long)]
        note: Option<u8>,
    },
    /// Play a patch while editing its structure many times per second, and
    /// report dropouts (M0 exit criterion).
    Stress {
        /// Patch file (.ron).
        patch: PathBuf,
        #[command(flatten)]
        audio: AudioArgs,
        /// How long to run, in seconds.
        #[arg(long, default_value_t = 60.0, value_parser = positive_number)]
        seconds: f32,
        /// Structural edits per second.
        #[arg(long, default_value_t = 20.0, value_parser = positive_number)]
        rate: f32,
        /// Hold this MIDI note (default: middle C), so there is sound to hear.
        #[arg(long, default_value_t = 60)]
        note: u8,
        /// Run without an audio device, as fast as possible, and report how
        /// long each buffer took compared with its real-time budget.
        #[arg(long)]
        offline: bool,
    },
}

/// The patch and optional library used by check, render, and play.
#[derive(clap::Args)]
struct PatchArgs {
    /// Patch file (.ron).
    patch: PathBuf,
    /// Refresh linked sub-patches from this folder. By default, use the copies in the patch.
    #[arg(long, value_name = "DIR")]
    library: Option<PathBuf>,
}

#[derive(clap::Args)]
struct AudioArgs {
    /// Audio output device (part of the name). Default: system default.
    #[arg(long)]
    device: Option<String>,
    /// Sample rate in Hz. Default: device default.
    #[arg(long)]
    sample_rate: Option<u32>,
    /// Buffer size in frames. Default: device default.
    #[arg(long)]
    buffer: Option<u32>,
    /// Open only the MIDI input port whose name contains this text. Default:
    /// open every MIDI input port, as the app does.
    #[arg(long)]
    midi: Option<String>,
    /// Do not open any MIDI input.
    #[arg(long)]
    no_midi: bool,
    /// Safety stage on the output: low-latency, clean, or off (ADR-0019).
    #[arg(long, default_value_t = OutputSafety::LowLatency)]
    output_safety: OutputSafety,
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// A finite duration or edit rate for a stress rehearsal.
fn positive_number(text: &str) -> std::result::Result<f32, String> {
    text.parse::<f32>()
        .ok()
        .filter(|n| n.is_finite() && *n > 0.0)
        .ok_or_else(|| format!("expected a positive finite number, got {text}"))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Modules {
            markdown: Some(dir),
            check,
            ..
        } => markdown(&dir, check),
        Command::Modules {
            verbose,
            markdown: None,
            ..
        } => modules(verbose),
        Command::Devices => devices(),
        Command::Check { source } => check(&source),
        Command::Analyze(options) => return analyze::run(&options),
        Command::MidiPort(options) => return midi_port::run(&options),
        Command::Capture(options) => return capture::run(&options),
        Command::Render {
            source,
            output,
            seconds,
            sample_rate,
            block,
            notes,
            note_length,
            output_safety,
        } => {
            let config = EngineConfig {
                output_safety,
                ..EngineConfig::with_sample_rate(sample_rate as f32)
            };
            render(&source, &output, seconds, config, block, &notes, note_length)
        }
        Command::Play { source, audio, note } => play::run(&source, &audio, note),
        Command::Stress {
            patch,
            audio,
            seconds,
            rate,
            note,
            offline,
        } => {
            if offline {
                stress_offline(&patch, seconds, rate, note, audio.output_safety)
            } else {
                stress_live(&patch, &audio, seconds, rate, note)
            }
        }
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Prepares the patch for all CLI playback paths and reports the chosen definitions.
fn load_engine(path: &Path, config: EngineConfig, library: Option<&Path>) -> Result<PreparedPatch> {
    let library = library.map(|root| FolderLibrary { root: root.to_owned() });
    let loaded = load(path)?.prepare(
        loom_modules::registry(),
        config,
        library.as_ref().map(|folder| folder as &dyn Library),
    )?;
    for note in &loaded.notes {
        let level = match note.level() {
            loom_patch::LoadLevel::Warning => "warning",
            loom_patch::LoadLevel::Note => "note",
        };
        eprintln!("{level}: {note}");
    }
    Ok(loaded)
}

fn modules(verbose: bool) -> Result<ExitCode> {
    write_modules(&mut std::io::stdout().lock(), &loom_modules::registry(), verbose)?;
    Ok(ExitCode::SUCCESS)
}

/// Writes the help pages into `dir` and says what changed. Fails when a
/// page could not be regenerated, so a script notices. With `check`, writes
/// nothing and fails if any page is out of date.
fn markdown(dir: &Path, check: bool) -> Result<ExitCode> {
    if check {
        let problems = help_pages::stale_pages(&loom_modules::registry(), dir)?;
        for problem in &problems {
            eprintln!("{problem}");
        }
        if problems.is_empty() {
            println!("{}: every help page is current", dir.display());
            return Ok(ExitCode::SUCCESS);
        }
        eprintln!("Regenerate with `{}`, then commit the pages.", help_pages::REGENERATE);
        return Ok(ExitCode::FAILURE);
    }
    let report = help_pages::write_pages(&loom_modules::registry(), dir)?;
    for path in &report.written {
        println!("wrote {}", path.display());
    }
    if report.written.is_empty() {
        println!("{}: every help page is current", dir.display());
    }
    for path in &report.unknown {
        eprintln!(
            "error: {} is for a module that does not exist. Move its notes, then delete it.",
            path.display()
        );
    }
    for path in &report.no_marker {
        eprintln!(
            "error: {} has no marker line, so it was not changed. Add this line where the generated part should end:\n  {}",
            path.display(),
            help_pages::MARKER
        );
    }
    let ok = report.no_marker.is_empty() && report.unknown.is_empty();
    Ok(if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// Widest line `loom modules --verbose` writes, in columns, so it does not
/// wrap in a narrow terminal panel.
const MODULES_MAX_COLUMNS: usize = 60;

/// Indent of the text lines under a port or parameter.
const TEXT_INDENT: usize = 8;

/// Writes the module list. With `verbose`, each port and parameter gets a
/// header line, then its label and description wrapped on lines below it.
fn write_modules(out: &mut impl Write, registry: &Registry, verbose: bool) -> std::io::Result<()> {
    for d in registry.browsable() {
        writeln!(out, "{:<28} {:<16} {}", d.kind(), d.name, d.description)?;
        if !verbose {
            continue;
        }
        for p in d.inputs {
            writeln!(out, "    in   {:<12} {}", p.name, p.signal.name())?;
            write_text(out, p.label, p.description)?;
        }
        for p in d.outputs {
            writeln!(out, "    out  {:<12} {}", p.name, p.signal.name())?;
            write_text(out, p.label, p.description)?;
        }
        for p in d.params {
            writeln!(
                out,
                "    param {:<11} {} .. {} (default {}) {}",
                p.name, p.min, p.max, p.default, p.unit
            )?;
            write_text(out, p.label, p.description)?;
        }
    }
    Ok(())
}

/// Writes `Label: description` wrapped to [`MODULES_MAX_COLUMNS`], indented
/// by [`TEXT_INDENT`]. Missing text is skipped.
fn write_text(out: &mut impl Write, label: &str, description: &str) -> std::io::Result<()> {
    let text = match (label.is_empty(), description.is_empty()) {
        (true, true) => return Ok(()),
        (false, true) => label.to_string(),
        (true, false) => description.to_string(),
        (false, false) => format!("{label}: {description}"),
    };
    let width = MODULES_MAX_COLUMNS - TEXT_INDENT;
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            writeln!(out, "{:TEXT_INDENT$}{line}", "")?;
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        // A word wider than the line is split, so no row exceeds the limit.
        for c in word.chars() {
            if line.chars().count() == width {
                writeln!(out, "{:TEXT_INDENT$}{line}", "")?;
                line.clear();
            }
            line.push(c);
        }
    }
    if !line.is_empty() {
        writeln!(out, "{:TEXT_INDENT$}{line}", "")?;
    }
    Ok(())
}

/// Writes the registry notes under `module notes:`, or nothing when there
/// are none. Notes do not fail a check: the patch still loads and plays.
fn write_notes(out: &mut impl Write, registry: &Registry) -> std::io::Result<()> {
    let notes = registry.notes();
    if notes.is_empty() {
        return Ok(());
    }
    writeln!(out, "  module notes:")?;
    for note in notes {
        writeln!(out, "    {note}")?;
    }
    Ok(())
}

fn devices() -> Result<ExitCode> {
    println!("Audio outputs:");
    for name in loom_host_desktop::output_device_names()? {
        println!("  {name}");
    }
    println!("Audio inputs:");
    for name in loom_host_desktop::input_device_names()? {
        println!("  {name}");
    }
    println!("MIDI inputs:");
    let midi = loom_host_desktop::midi_input_names()?;
    if midi.is_empty() {
        println!("  (none)");
    }
    for name in midi {
        println!("  {name}");
    }
    Ok(ExitCode::SUCCESS)
}

/// Where each module that came from inside a sub-patch is, by flat id:
/// its own id in its definition and the sub-patches it is in, such as
/// `4 in Voice › Filter`. A top-level module is not listed.
fn inside(patch: &Patch, hierarchy: &loom_patch::Hierarchy, controller: &Controller) -> BTreeMap<ModuleId, String> {
    let mut where_ = BTreeMap::new();
    for (id, _) in controller.graph().nodes() {
        let path = hierarchy.path_of(id);
        let (own, instances) = match path.0.split_last() {
            Some((own, instances)) if !instances.is_empty() => (own, instances),
            _ => continue,
        };
        let mut names = Vec::new();
        let mut level: Option<&loom_patch::SubPatch> = None;
        for instance in instances {
            let modules = level.map_or(&patch.modules, |definition| &definition.modules);
            let Some(key) = modules
                .iter()
                .find(|m| m.id == *instance)
                .and_then(|m| m.subpatch.as_deref())
            else {
                break;
            };
            let Some(definition) = patch.subpatches.get(key) else {
                break;
            };
            names.push(if definition.metadata.name.is_empty() {
                key.to_string()
            } else {
                definition.metadata.name.clone()
            });
            level = Some(definition);
        }
        where_.insert(id, format!("{own} in {}", names.join(" › ")));
    }
    where_
}

/// A module's type and id for `check`. A module inside a sub-patch is
/// named by its own id and the sub-patches it is in, since its flat id
/// appears nowhere in the file.
fn describe(controller: &Controller, inside: &BTreeMap<ModuleId, String>, id: ModuleId) -> String {
    let place = inside.get(&id).cloned().unwrap_or_else(|| id.to_string());
    controller
        .graph()
        .node(id)
        .map(|n| format!("{} {place}", n.descriptor.name))
        .unwrap_or_else(|| place)
}

fn check(source: &PatchArgs) -> Result<ExitCode> {
    let path = &source.patch;
    let PreparedPatch {
        patch,
        parts,
        hierarchy,
        ..
    } = load_engine(path, EngineConfig::default(), source.library.as_deref())?;
    let c = &parts.controller;
    let inside = inside(&patch, &hierarchy, c);
    let unknown: Vec<_> = c
        .graph()
        .nodes()
        .filter_map(|(id, node)| node.unknown.as_ref().map(|unknown| (id, unknown.kind.as_str())))
        .collect();
    for (id, kind) in &unknown {
        println!("  unknown module {id}: {kind}");
    }
    let report = c.last_report();
    println!("{}: \"{}\"", path.display(), patch.metadata.name);
    if !patch.subpatches.is_empty() {
        println!("  {} sub-patches, flattened", patch.subpatches.len());
    }
    println!("  {} modules, {} cables", report.modules, c.graph().cables().count());
    if !report.skipped.is_empty() {
        let names: Vec<String> = report.skipped.iter().map(|&id| describe(c, &inside, id)).collect();
        println!("  not processed, no path to the output: {}", names.join(", "));
    }
    for (module, param) in patch.transient_values(c.registry()) {
        println!("  note: module {module} saves `{param}`, a live control that is never saved; the value is ignored");
    }
    for (key, definition) in &patch.subpatches {
        let name = if definition.metadata.name.is_empty() {
            key
        } else {
            &definition.metadata.name
        };
        for (module, param) in definition.transient_values(c.registry()) {
            println!(
                "  note: in sub-patch \"{name}\", module {module} saves `{param}`, a live control that is never saved; the value is ignored"
            );
        }
    }
    if report.loops.is_empty() {
        println!("  no feedback loops");
    }
    for (i, feedback) in report.loops.iter().enumerate() {
        let names: Vec<String> = feedback.modules.iter().map(|&id| describe(c, &inside, id)).collect();
        let status = if feedback.modules.iter().all(|id| report.skipped.contains(id)) {
            "not processed"
        } else {
            "runs one sample at a time"
        };
        println!("  feedback loop {} ({status}): {}", i + 1, names.join(", "));
        if feedback.inserted_delays.is_empty() && feedback.inserted_assignment_delays.is_empty() {
            println!("    broken by your 1-sample delay module(s)");
        }
        for id in &feedback.inserted_assignment_delays {
            if let Some(assignment) = c.graph().assignment(*id) {
                println!(
                    "    inserted a 1-sample delay on modulation: {} -> {}",
                    describe(c, &inside, assignment.source.module),
                    describe(c, &inside, assignment.target)
                );
            }
        }
        for (from, to) in &feedback.inserted_delays {
            let graph = c.graph();
            let out_name = graph
                .node(from.module)
                .and_then(|n| n.output_name(from.port))
                .unwrap_or("?");
            let in_name = graph.node(to.module).and_then(|n| n.input_name(to.port)).unwrap_or("?");
            println!(
                "    inserted a 1-sample delay: {} `{out_name}` -> {} `{in_name}`",
                describe(c, &inside, from.module),
                describe(c, &inside, to.module)
            );
        }
    }
    write_notes(&mut std::io::stdout().lock(), c.registry())?;
    Ok(if unknown.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn render(
    source: &PatchArgs,
    output: &Path,
    seconds: f32,
    config: EngineConfig,
    block: usize,
    notes: &[u8],
    note_length: f32,
) -> Result<ExitCode> {
    let mut parts = load_engine(&source.patch, config, source.library.as_deref())?.parts;
    let sample_rate = config.sample_rate;
    let frames = (seconds * sample_rate) as usize;
    let note_frames = ((note_length * sample_rate) as usize).max(2);
    // Each note plays for 90% of its slot, so notes retrigger cleanly.
    let events: Vec<(usize, MidiEvent)> = notes
        .iter()
        .enumerate()
        .flat_map(|(i, &note)| {
            let on = i * note_frames;
            let off = on + note_frames * 9 / 10;
            [
                (on, MidiEvent::note_on(0, 0, note, 100)),
                (off, MidiEvent::note_off(0, 0, note)),
            ]
        })
        .collect();

    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: sample_rate as u32,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(output, spec)?;
    let mut left = vec![0.0; block.max(1)];
    let mut right = vec![0.0; block.max(1)];
    let mut position = 0;
    let mut peak = 0.0f32;
    let started = Instant::now();
    while position < frames {
        let n = left.len().min(frames - position);
        for (at, event) in &events {
            if (position..position + n).contains(at) {
                parts.midi.send(MidiEvent {
                    frame: (at - position) as u32,
                    ..*event
                });
            }
        }
        parts.engine.process(&mut left[..n], &mut right[..n]);
        for (l, r) in left[..n].iter().zip(&right[..n]) {
            writer.write_sample(*l)?;
            writer.write_sample(*r)?;
            peak = peak.max(l.abs()).max(r.abs());
        }
        position += n;
    }
    writer.finalize()?;
    let elapsed = started.elapsed().as_secs_f32();
    println!(
        "wrote {} ({seconds} s, peak {:.2}, rendered {:.0}x faster than real time)",
        output.display(),
        peak,
        seconds / elapsed.max(1e-6)
    );
    if notes.is_empty() {
        println!("hint: most example patches need a note to make sound, for example `--note 60`");
    }
    Ok(ExitCode::SUCCESS)
}

struct Live {
    audio: loom_host_desktop::RunningAudio,
    _midi: Vec<loom_host_desktop::MidiConnection>,
    stats: Arc<loom_host_desktop::CallbackStats>,
    controller: Controller,
}

fn start_live(path: &Path, args: &AudioArgs, hold_note: Option<u8>, library: Option<&Path>) -> Result<Live> {
    let output = AudioOutput::open(&AudioOptions {
        device: args.device.clone(),
        sample_rate: args.sample_rate,
        buffer_size: args.buffer,
        exact: false,
    })?;
    let config = EngineConfig {
        output_safety: args.output_safety,
        ..EngineConfig::with_sample_rate(output.sample_rate() as f32)
    };
    let PreparedPatch { patch, parts, .. } = load_engine(path, config, library)?;
    let EngineParts {
        mut controller,
        mut engine,
        midi: mut sender,
        ..
    } = parts;
    println!("patch:  {} ({})", patch.metadata.name, path.display());
    println!(
        "audio:  {} at {} Hz, {} channels, buffer {}",
        output.name(),
        output.sample_rate(),
        output.channels(),
        output
            .buffer_size()
            .map_or("device default".to_string(), |b| format!("{b} frames"))
    );

    if let Some(note) = hold_note {
        sender.send(MidiEvent::note_on(0, 0, note, 100));
    }
    let (midi, lines) = connect_live_midi(
        &mut controller,
        &mut engine,
        sender,
        MidiPlan::new(hold_note, args.no_midi, args.midi.as_deref()),
        || {
            Ok(loom_host_desktop::midi_inputs()?
                .into_iter()
                .map(|port| port.name)
                .collect())
        },
        |name, midi, id| loom_host_desktop::connect_midi_input(name, midi.clone(), id).map_err(|e| e.to_string()),
    )?;
    for line in lines {
        println!("{line}");
    }

    let audio = output.start(engine)?;
    Ok(Live {
        stats: audio.stats().clone(),
        audio,
        _midi: midi,
        controller,
    })
}

/// Which MIDI inputs `loom play` opens (#163).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MidiPlan<'a> {
    /// `--note`: hold a note, open nothing.
    Hold(u8),
    /// `--no-midi`.
    Off,
    /// `--midi`: only the port whose name contains this.
    Named(&'a str),
    /// The default: every input port, as the app does.
    Every,
}

impl<'a> MidiPlan<'a> {
    /// The plan for the flags. `--note` wins, then `--no-midi`.
    fn new(hold_note: Option<u8>, no_midi: bool, midi: Option<&'a str>) -> Self {
        match (hold_note, no_midi, midi) {
            (Some(note), _, _) => Self::Hold(note),
            (None, true, _) => Self::Off,
            (None, false, Some(wanted)) => Self::Named(wanted),
            (None, false, None) => Self::Every,
        }
    }
}

/// Gives the live input selection path the sender connected to this engine.
fn connect_live_midi<C>(
    controller: &mut Controller,
    engine: &mut loom_core::Engine,
    sender: loom_core::MidiSender,
    plan: MidiPlan<'_>,
    list: impl FnOnce() -> Result<Vec<String>>,
    mut connect: impl FnMut(&str, &loom_host_desktop::SharedMidi, loom_core::MidiInputId) -> std::result::Result<C, String>,
) -> Result<(Vec<C>, Vec<String>)> {
    let names = match plan {
        MidiPlan::Hold(note) => {
            return Ok((
                Vec::new(),
                vec![format!("midi:   holding note {note} (no MIDI input opened)")],
            ));
        }
        MidiPlan::Off => return Ok((Vec::new(), vec!["midi:   off".to_owned()])),
        MidiPlan::Named(wanted) => {
            let part = wanted.to_lowercase();
            vec![
                list()?
                    .into_iter()
                    .find(|name| name.to_lowercase().contains(&part))
                    .ok_or_else(|| loom_host_desktop::HostError::NoMidiPort(Some(wanted.to_owned())))?,
            ]
        }
        MidiPlan::Every => list()?,
    };
    let midi = loom_host_desktop::share_midi(sender);
    let mut registry = loom_host_desktop::InputRegistry::default();
    let mut ports = Vec::new();
    let mut opened = Vec::new();
    let mut errors = Vec::new();
    for name in &names {
        engine.apply_pending();
        registry.retry(controller)?;
        match registry.open(controller, &midi, |id| connect(name, &midi, id)) {
            Ok(port) => {
                ports.push(port);
                opened.push(name.as_str());
            }
            Err(error) if matches!(plan, MidiPlan::Named(_)) => return Err(error.into()),
            Err(error) => errors.push(format!("{name}: {error}")),
        }
    }
    Ok((ports, midi_lines(&opened, &errors)))
}

/// The start-up lines for MIDI: one per opened port, then one per port that
/// failed to open. With nothing opened, a hint to test without a controller.
fn midi_lines(opened: &[&str], errors: &[String]) -> Vec<String> {
    let mut lines: Vec<String> = opened.iter().map(|name| format!("midi:   {name}")).collect();
    lines.extend(errors.iter().map(|error| format!("midi:   could not open {error}")));
    if opened.is_empty() {
        lines.push("midi:   no MIDI input found (use --note 60 to test without one)".to_string());
    }
    lines
}

/// ANSI code that erases the cursor's terminal row, then returns to its start.
/// It does not touch other rows, so every live status line must fit in one
/// row: a wrapped line leaves its first row on screen.
const CLEAR_LINE: &str = "\x1b[2K\r";

/// One short line of audio statistics for the live status display. It stays
/// within 60 columns so it does not wrap in a narrow terminal.
fn format_stats(s: &StatsSnapshot) -> String {
    format!(
        "load {:.1}% (max {:.1}%) buf {}..{} over {} err {}",
        s.last_load * 100.0,
        s.max_load * 100.0,
        s.smallest_buffer,
        s.largest_buffer,
        s.overruns,
        s.stream_errors
    )
}

/// The live status line of `stress`: elapsed seconds, edit count, then the
/// audio statistics. It leaves out the peak load that `format_stats` shows, so
/// it fits in one row of a narrow terminal.
fn format_stress_line(elapsed_secs: f32, edits: u64, s: &StatsSnapshot) -> String {
    format!(
        "{elapsed_secs:.0}s e{edits} load {:.1}% buf {}..{} over {} err {}",
        s.last_load * 100.0,
        s.smallest_buffer,
        s.largest_buffer,
        s.overruns,
        s.stream_errors
    )
}

/// Makes random structural edits that do not change the sound: it adds and
/// removes "noise -> multiply by zero -> audio out" chains and reconnects
/// their cables. The topology changes every time; the output must not.
struct Stressor {
    rng: u32,
    chains: Vec<[ModuleId; 3]>,
    edits: u64,
}

impl Stressor {
    fn new() -> Self {
        Self {
            rng: 0x1234_5678,
            chains: Vec::new(),
            edits: 0,
        }
    }

    fn random(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    fn edit(&mut self, c: &mut Controller) -> Result<()> {
        let choice = self.random() % 3;
        if choice == 0 || self.chains.is_empty() {
            let noise = c.add_module("loom.osc.noise")?;
            let gain = c.add_module("loom.math.mul")?;
            let out = c.add_module("loom.io.audio-out")?;
            c.set_param_named(gain, "gain", 0.0)?;
            c.connect_named(noise, "out", gain, "a")?;
            c.connect_named(gain, "out", out, "in")?;
            self.chains.push([noise, gain, out]);
        } else if choice == 1 || self.chains.len() > 32 {
            let index = self.random() as usize % self.chains.len();
            for id in self.chains.swap_remove(index) {
                c.remove_module(id)?;
            }
        } else {
            let index = self.random() as usize % self.chains.len();
            let [noise, gain, _] = self.chains[index];
            let input = c.input_ref(gain, "a")?;
            if c.disconnect(input)?.is_none() {
                c.connect_named(noise, "out", gain, "a")?;
            }
        }
        c.commit()?;
        self.edits += 1;
        Ok(())
    }
}

/// Records sampling intervals in which a live device failed to render a frame.
struct StressProgress {
    initial_frames: u64,
    last_frames: u64,
    last_progress: Duration,
    stalled: bool,
    stalls: u64,
}

impl StressProgress {
    /// Excludes callbacks made during stream startup from the rehearsal.
    fn new(frames: u64) -> Self {
        Self {
            initial_frames: frames,
            last_frames: frames,
            last_progress: Duration::ZERO,
            stalled: false,
            stalls: 0,
        }
    }

    /// Samples the frame count frequently and counts each observed second-long
    /// pause once. A later callback ends the pause and keeps its count.
    fn observe(&mut self, frames: u64, elapsed: Duration) {
        if frames != self.last_frames {
            self.last_frames = frames;
            self.last_progress = elapsed;
            self.stalled = false;
        } else if !self.stalled && elapsed - self.last_progress >= Duration::from_secs(1) {
            self.stalls += 1;
            self.stalled = true;
        }
    }

    /// Even a short run needs audio rendered during the test itself.
    fn passed(&self, stats: &StatsSnapshot, leaked: u64) -> bool {
        stats.frames > self.initial_frames
            && self.stalls == 0
            && !stats.is_dead
            && stats.overruns == 0
            && stats.stream_errors == 0
            && leaked == 0
    }
}

/// Edits the playing patch and checks both callback progress and device errors.
fn stress_live(path: &Path, args: &AudioArgs, seconds: f32, rate: f32, note: u8) -> Result<ExitCode> {
    let duration = Duration::try_from_secs_f32(seconds)?;
    let live = start_live(path, args, Some(note), None)?;
    println!("stress: {rate} structural edits per second for {seconds} s");
    stress_stream(live, duration, rate)
}

/// Runs the structural edits and evaluates the stream over the requested interval.
fn stress_stream(mut live: Live, duration: Duration, rate: f32) -> Result<ExitCode> {
    let mut stressor = Stressor::new();
    let interval = Duration::from_secs_f32(1.0 / rate.max(0.1));
    let started = Instant::now();
    let mut progress = StressProgress::new(live.stats.snapshot().frames);
    let mut next_edit = Duration::ZERO;
    let mut next_sample = Duration::ZERO;
    let mut next_report = Duration::from_secs(1);
    loop {
        let elapsed = started.elapsed();
        if elapsed >= next_sample || elapsed >= duration {
            progress.observe(live.stats.snapshot().frames, elapsed);
            next_sample = elapsed + Duration::from_millis(50);
        }
        if elapsed >= next_report {
            let stats = live.stats.snapshot();
            next_report = elapsed + Duration::from_secs(1);
            eprint!(
                "{CLEAR_LINE}{}",
                format_stress_line(elapsed.as_secs_f32(), stressor.edits, &stats)
            );
        }
        if elapsed >= duration {
            break;
        }
        if elapsed >= next_edit {
            stressor.edit(&mut live.controller)?;
            next_edit = started.elapsed() + interval;
        }
        std::thread::sleep(
            next_edit
                .min(next_sample)
                .min(duration)
                .saturating_sub(started.elapsed()),
        );
    }
    eprintln!();
    let s = live.stats.snapshot();
    let engine = live.controller.stats();
    let leaked = engine.leaked.load(Ordering::Relaxed);
    println!("edits:          {}", stressor.edits);
    println!("schedule swaps: {}", engine.schedule_swaps.load(Ordering::Relaxed));
    println!("callbacks:      {}", s.callbacks);
    println!("stalled intervals: {}", progress.stalls);
    println!("max load:       {:.1}%", s.max_load * 100.0);
    println!("overruns:       {}", s.overruns);
    println!("stream errors:  {}", s.stream_errors);
    println!("leaked objects: {leaked}");
    let passed = stressor.edits > 0 && progress.passed(&s, leaked);
    println!("result:         {}", if passed { "PASS" } else { "FAIL" });
    Ok(if passed { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn stress_offline(path: &Path, seconds: f32, rate: f32, note: u8, output_safety: OutputSafety) -> Result<ExitCode> {
    const SAMPLE_RATE: f32 = 48_000.0;
    const BLOCK: usize = 128;
    let blocks = (seconds * SAMPLE_RATE / BLOCK as f32) as usize;
    if blocks == 0 {
        return Err("the requested duration is shorter than one audio buffer".into());
    }
    let config = EngineConfig {
        output_safety,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = load_engine(path, config, None)?.parts;
    parts.midi.send(MidiEvent::note_on(0, 0, note, 100));
    let mut stressor = Stressor::new();
    let blocks_per_edit = ((SAMPLE_RATE / BLOCK as f32) / rate.max(0.1)).max(1.0) as usize;
    let budget = BLOCK as f64 / f64::from(SAMPLE_RATE);
    let mut left = vec![0.0; BLOCK];
    let mut right = vec![0.0; BLOCK];
    let mut max_load = 0.0f64;
    let mut max_after_edit = 0.0f64;
    let mut max_other = 0.0f64;
    let mut total = 0.0f64;
    let mut over_budget = 0u64;
    let _ftz = loom_rt::ScopedFlushDenormals::new();
    for i in 0..blocks {
        let edited = i % blocks_per_edit == 0;
        if edited {
            stressor.edit(&mut parts.controller)?;
        }
        let started = Instant::now();
        parts.engine.process(&mut left, &mut right);
        let load = started.elapsed().as_secs_f64() / budget;
        max_load = max_load.max(load);
        if edited {
            max_after_edit = max_after_edit.max(load);
        } else {
            max_other = max_other.max(load);
        }
        total += load;
        if load > 1.0 {
            over_budget += 1;
        }
    }
    let leaked = parts.controller.stats().leaked.load(Ordering::Relaxed);
    println!("simulated:      {seconds} s at {SAMPLE_RATE} Hz, {BLOCK}-frame buffers ({blocks} buffers)");
    println!("edits:          {}", stressor.edits);
    println!("mean load:      {:.2}%", total / blocks as f64 * 100.0);
    println!("max load:       {:.2}%", max_load * 100.0);
    println!("  after an edit:  {:.2}%", max_after_edit * 100.0);
    println!("  other buffers:  {:.2}%", max_other * 100.0);
    println!("over budget:    {over_budget}");
    println!("leaked objects: {leaked}");
    println!("note: offline timing includes OS scheduling noise; use the live mode for the real test.");
    Ok(if leaked == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests;
