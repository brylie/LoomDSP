//! `kudelma-lab`: serves the instrument lab's page, renders scenes, and measures
//! instruments and recordings (`docs/design/instrument-lab.md`).

mod rebuild;
mod serve;
mod study;

use clap::{Parser, Subcommand};
use kudelma_analysis::{Audio, read_wav, write_wav};
use kudelma_lab::player::{HIGHEST, LOWEST};
use kudelma_lab::report::{self, Report};
use kudelma_lab::sound::{STEP, Sound};
use kudelma_lab::{Player, Scene, catalogue, find, picture};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

/// What can go wrong, as text for the person who ran the command.
type Failure = Box<dyn std::error::Error>;

#[derive(Parser)]
#[command(
    name = "kudelma-lab",
    version,
    about = "Play, see, and measure a sound algorithm on its own"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the live page, and build it again when the source changes.
    Serve {
        /// The port on this computer.
        #[arg(long, default_value_t = 8799)]
        port: u16,
    },
    /// List the instruments, their controls, and their sources.
    List,
    /// Render scenes, measure them, and write what was found.
    ///
    /// Each scene gives a WAV file, a PNG picture of the whole sound, a CSV
    /// table of it over time, and a JSON file with everything.
    Render {
        /// Scene files. With none, every instrument plays one note.
        scenes: Vec<PathBuf>,
        /// The folder for the files.
        #[arg(short, long, default_value = "target/lab")]
        out: PathBuf,
        /// Samples a second. At a lower rate the highest notes cannot be played in
        /// tune.
        #[arg(long, default_value_t = 48_000, value_parser = clap::value_parser!(u32).range(44_100..=192_000))]
        rate: u32,
        #[command(flatten)]
        part: Part,
    },
    /// Move one control over its range and say what a note does at each value.
    Sweep {
        /// The instrument.
        instrument: String,
        /// The control.
        control: String,
        /// The note, in hertz.
        #[arg(long, default_value_t = 220.0)]
        hz: f32,
        /// How many values.
        #[arg(long, default_value_t = 11, value_parser = clap::value_parser!(u16).range(2..=200))]
        steps: u16,
        /// Samples a second. At a lower rate the highest notes cannot be played in
        /// tune.
        #[arg(long, default_value_t = 48_000, value_parser = clap::value_parser!(u32).range(44_100..=192_000))]
        rate: u32,
    },
    /// Measure instruments: tuning, onset, level, random controls, and cost.
    Report {
        /// The instruments. With none, all of them.
        instruments: Vec<String>,
        /// Save the report here, as JSON.
        #[arg(long)]
        save: Option<PathBuf>,
        /// Say what changed since this saved report.
        #[arg(long)]
        against: Option<PathBuf>,
    },
    /// A fixed study of the violin and the marimba against nine audited
    /// recordings, with a listening page and a sound map
    /// (docs/dev/acoustic-review.md).
    Fit {
        /// The folder that holds the nine recordings. Without it, the folder
        /// that `KUDELMA_REFERENCES` names.
        folder: Option<PathBuf>,
        /// Also add the stroke that leans in to the violin's E5.
        #[arg(long)]
        gesture: bool,
        #[command(flatten)]
        out: study::Out,
    },
    /// The sound map of a finished fit, read again. Runs no instrument.
    Map {
        /// The folder of the finished fit.
        study: PathBuf,
        /// The folder that holds the nine recordings. Without it, the folder
        /// that `KUDELMA_REFERENCES` names.
        folder: Option<PathBuf>,
        #[command(flatten)]
        out: study::Out,
    },
    /// Which of the listed recordings the shared folder holds, and where a
    /// missing one comes from. Fetches nothing.
    References {
        /// The folder that holds the recordings. Without it, the folder that
        /// `KUDELMA_REFERENCES` names.
        folder: Option<PathBuf>,
    },
    /// One violin E5 with the body filter at three settings, and with a
    /// stroke that leans in.
    Drive {
        #[command(flatten)]
        out: study::Out,
    },
    /// Measure recordings: pitch, partials, harmonics, and how each dies away.
    Measure {
        /// WAV files. The first channel of each is read.
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// The pitch in hertz, when it cannot be found.
        #[arg(long)]
        hz: Option<f64>,
        /// Also write a picture, a table, and a JSON file of each here.
        #[arg(short, long)]
        out: Option<PathBuf>,
        #[command(flatten)]
        part: Part,
    },
}

/// Which part of a sound is measured, and how finely.
#[derive(clap::Args)]
struct Part {
    /// Where the measured part starts, in seconds.
    #[arg(long, default_value_t = 0.0)]
    from: f64,
    /// Where it ends, in seconds. The end of the sound if it is left out.
    #[arg(long)]
    to: Option<f64>,
    /// Seconds between two lines of the table.
    #[arg(long, default_value_t = STEP)]
    step: f64,
}

impl Part {
    /// This part of `samples`.
    fn of<'a>(&self, samples: &'a [f32], rate: f64) -> &'a [f32] {
        let at = |seconds: f64| ((seconds.max(0.0) * rate).round() as usize).min(samples.len());
        let from = at(self.from);
        let to = self.to.map_or(samples.len(), at).max(from);
        &samples[from..to]
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("kudelma-lab: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs one command.
fn run(command: Command) -> Result<(), Failure> {
    match command {
        Command::Serve { port } => serve::serve(port),
        Command::List => {
            list();
            Ok(())
        }
        Command::Render {
            scenes,
            out,
            rate,
            part,
        } => render(&scenes, &out, rate, &part),
        Command::Sweep {
            instrument,
            control,
            hz,
            steps,
            rate,
        } => sweep(&instrument, &control, hz, steps, rate),
        Command::Report {
            instruments,
            save,
            against,
        } => report(&instruments, save.as_deref(), against.as_deref()),
        Command::Measure { files, hz, out, part } => measure(&files, hz, out.as_deref(), &part),
        Command::Fit { folder, gesture, out } => study::fit(&out.out, &study::shared(folder)?, gesture),
        Command::Map { study, folder, out } => study::map(&out.out, &study, &study::shared(folder)?),
        Command::References { folder } => study::references(&study::shared(folder)?),
        Command::Drive { out } => study::drive(&out.out),
    }
}

/// Prints the catalogue.
fn list() {
    for entry in catalogue() {
        let sketch = if entry.sketch { " (sketch)" } else { "" };
        println!("{}{sketch}\n  {}", entry.id, entry.source);
        for control in entry.controls {
            println!(
                "  {:12} {} to {} {}, {} at the start",
                control.id, control.min, control.max, control.unit, control.default
            );
        }
    }
}

/// Writes the picture, the table, and the JSON file of `sound` beside `path`,
/// and returns its summary.
fn write_numbers(path: &Path, samples: &[f32], sound: &Sound) -> Result<String, Failure> {
    let files = [
        ("png", picture::png(samples, sound)),
        ("csv", sound.table().into_bytes()),
        ("json", sound.json().into_bytes()),
    ];
    for (end, content) in files {
        let path = path.with_added_extension(end);
        std::fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let mut text = sound.text(&path.display().to_string());
    text.push_str("  files: .png (picture), .csv (over time), .json (everything)\n");
    Ok(text)
}

/// Prints what one control does to a note.
fn sweep(instrument: &str, control: &str, hz: f32, steps: u16, rate: u32) -> Result<(), Failure> {
    let index = find(instrument).ok_or_else(|| format!("no instrument \"{instrument}\" (see `kudelma-lab list`)"))?;
    let controls = &catalogue()[index].controls;
    let place = controls.iter().position(|known| known.id == control).ok_or_else(|| {
        let known: Vec<&str> = controls.iter().map(|known| known.id).collect();
        format!("{instrument} has no \"{control}\". It has {}", known.join(", "))
    })?;
    if !(LOWEST..=HIGHEST).contains(&hz) {
        return Err(format!("a note is from {LOWEST} to {HIGHEST} Hz").into());
    }
    print!("{}", report::sweep(index, place, hz, steps.into(), rate as f32));
    Ok(())
}

/// Measures each recording, and writes its files when there is a folder.
fn measure(files: &[PathBuf], hz: Option<f64>, out: Option<&Path>, part: &Part) -> Result<(), Failure> {
    if let Some(out) = out {
        std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    for file in files {
        let audio = read_wav(file)?;
        let rate = f64::from(audio.sample_rate);
        let samples = part.of(audio.channels.first().ok_or("the file has no channel")?, rate);
        let sound = Sound::measure(samples, rate, hz, part.step);
        match out {
            Some(out) => print!(
                "{}",
                write_numbers(&out.join(file.file_stem().unwrap_or_default()), samples, &sound)?
            ),
            None => print!("{}", sound.text(&file.display().to_string())),
        }
    }
    Ok(())
}

/// Renders each scene, measures it, and writes its files.
fn render(scenes: &[PathBuf], out: &Path, rate: u32, part: &Part) -> Result<(), Failure> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut jobs: Vec<(String, Scene)> = Vec::new();
    for path in scenes {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let scene = Scene::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        jobs.push((name, scene));
    }
    if jobs.is_empty() {
        jobs = (0..catalogue().len())
            .map(|i| (catalogue()[i].id.into(), Scene::of_one_note(i, 220.0, 2.0, 3.0)))
            .collect();
    }
    for (name, scene) in jobs {
        let first = scene.notes.first().map(|note| f64::from(note.hz));
        let has_pitch = scene.others.is_empty() && !catalogue()[scene.instrument].pitches.is_empty();
        let seconds = scene.seconds;
        let mut player = Player::of_scene(scene, rate as f32);
        let samples = player.play(seconds);
        let measured = part.of(&samples, f64::from(rate));
        let sound = Sound::measure(measured, f64::from(rate), first.filter(|_| has_pitch), part.step);
        print!("{}", write_numbers(&out.join(&name), measured, &sound)?);
        let path = out.join(&name).with_added_extension("wav");
        write_wav(
            &path,
            &Audio {
                sample_rate: rate,
                channels: vec![samples],
            },
        )?;
        let faults = player.faults();
        if faults.limited + faults.not_finite > 0 {
            println!(
                "  {} samples at the limit, {} not finite",
                faults.limited, faults.not_finite
            );
        }
    }
    Ok(())
}

/// Measures instruments, and saves or compares the report.
fn report(names: &[String], save: Option<&Path>, against: Option<&Path>) -> Result<(), Failure> {
    let chosen: Vec<usize> = if names.is_empty() {
        (0..catalogue().len()).collect()
    } else {
        names
            .iter()
            .map(|name| find(name).ok_or_else(|| format!("no instrument \"{name}\" (see `kudelma-lab list`)")))
            .collect::<Result<_, _>>()?
    };
    let before: Option<Vec<Report>> = match against {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Some(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?)
        }
        None => None,
    };
    let clock = |job: &mut dyn FnMut()| {
        let start = Instant::now();
        job();
        start.elapsed().as_secs_f64()
    };
    let mut reports = Vec::new();
    for index in chosen {
        let report = report::instrument(index, Some(&clock));
        println!("{}", report.text());
        reports.push(report);
    }
    if let Some(before) = before {
        let changes: Vec<String> = reports
            .iter()
            .flat_map(|now| match before.iter().find(|was| was.instrument == now.instrument) {
                Some(was) => now.changes(was),
                None => vec![format!("{}: new", now.instrument)],
            })
            .collect();
        if changes.is_empty() {
            println!("Nothing changed.");
        } else {
            println!("Changed:\n  {}", changes.join("\n  "));
        }
    }
    if let Some(path) = save {
        std::fs::write(path, serde_json::to_string_pretty(&reports)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if cfg!(debug_assertions) {
        println!("This is a debug build, so the costs are far too high. Use `cargo run --release`.");
    }
    Ok(())
}
