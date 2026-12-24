//! `kudelma review`: private listening pages that compare sounds
//! (`docs/dev/acoustic-review.md`). The measurements are in
//! `kudelma_analysis::review`; this file holds the command line.

mod shortcuts;
mod tour;

use super::Result;
use kudelma_analysis::review::notebook::{Report, fresh_folder};
use kudelma_analysis::review::{local, references, sound_map};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

/// The options of `kudelma review`.
#[derive(clap::Args)]
pub struct Options {
    #[command(subcommand)]
    action: Action,
}

/// What `kudelma review` does.
#[derive(clap::Subcommand)]
enum Action {
    /// Made-up tones that show the page and the sound map. Builds no
    /// instrument and reads no recording.
    Demo {
        #[command(flatten)]
        out: Out,
    },
    /// Compare two to six WAV files, or the cases of a JSON set.
    Compare {
        /// WAV files, mono or stereo, 8 to 192 kHz, 10 ms to 60 s.
        files: Vec<PathBuf>,
        /// A JSON list of cases, each with a title, an optional hz, and a
        /// tracks object of names and WAV paths from the set's folder.
        #[arg(long, conflicts_with_all = ["files", "hz"])]
        set: Option<PathBuf>,
        /// The nominal pitch of a single held note, in hertz. Leave it out
        /// for percussion and for mixtures.
        #[arg(long)]
        hz: Option<f64>,
        #[command(flatten)]
        out: Out,
    },
    /// Play every acoustic instrument and library patch through the engine.
    Tour {
        /// The folder of an earlier tour, to hear each sound against.
        #[arg(long, value_name = "DIR")]
        against: Option<PathBuf>,
        /// A folder of patches to play. Give it once for each folder.
        #[arg(long, value_name = "DIR", default_values = ["patch-library/patches", "examples/held"])]
        library: Vec<PathBuf>,
        /// The shared folder of reference recordings, to measure each one
        /// against its voice. Without it, `KUDELMA_REFERENCES` names the
        /// folder, and with neither the tour reads no recording.
        #[arg(long, value_name = "DIR")]
        references: Option<PathBuf>,
        #[command(flatten)]
        out: Out,
    },
}

/// Where a run writes.
#[derive(clap::Args)]
struct Out {
    /// A new private folder outside any Git checkout. It will hold audio.
    #[arg(short, long, value_name = "DIR")]
    out: PathBuf,
}

/// The source tree this run was started in: its commit, and whether files
/// differ from it. A changed tree cannot be named by a commit alone.
fn revision() -> Value {
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    match (git(&["rev-parse", "HEAD"]), git(&["status", "--porcelain"])) {
        (Some(commit), Some(status)) => json!({ "commit": commit, "dirty": !status.is_empty() }),
        _ => json!({ "commit": "unavailable" }),
    }
}

/// Runs `kudelma review`, and prints the path of each page it wrote.
pub fn run(options: &Options) -> Result<ExitCode> {
    let (Action::Demo { out } | Action::Compare { out, .. } | Action::Tour { out, .. }) = &options.action;
    let folder = fresh_folder(&out.out)?;
    let name = match options.action {
        Action::Demo { .. } => "demo",
        Action::Compare { .. } => "compare",
        Action::Tour { .. } => "tour",
    };
    let mut report = Report::new(folder.clone(), name, revision());
    match &options.action {
        Action::Demo { .. } => {
            local::demo(&mut report)?;
            println!("{}", sound_map::demo(&folder, &report.info, &report.spectra)?.display());
        }
        Action::Compare { set: Some(set), .. } => local::set(&mut report, set)?,
        Action::Compare { files, hz, .. } => local::files(&mut report, files, *hz)?,
        Action::Tour {
            against,
            library,
            references,
            ..
        } => {
            let shared = references::folder(references.as_deref(), std::env::var_os(references::VARIABLE)).ok();
            tour::run(&mut report, against.as_deref(), library, shared.as_deref())?;
        }
    }
    println!("{}", report.finish()?.display());
    Ok(ExitCode::SUCCESS)
}
