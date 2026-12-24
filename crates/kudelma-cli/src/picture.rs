//! `kudelma picture PATCH -o FILE.svg`: a patch's modules and cables as a
//! still picture (docs/design/patch-library.md, The picture).

use crate::svg::svg;
use crate::{PatchArgs, Result, load_engine};
use kudelma_core::EngineConfig;
use kudelma_patch::PreparedPatch;
use kudelma_picture::{Drawing, Level, SITE_WIDTH, describe};
use kudelma_style::DARK;
use std::path::Path;
use std::process::ExitCode;

/// A patch's picture: the SVG file's text, and its description in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The SVG file.
    pub svg: String,
    /// The description, which the SVG holds too.
    pub description: String,
}

impl Picture {
    /// Draws `patch` as the library shows it.
    pub fn of(patch: &PreparedPatch) -> Self {
        let level = Level::new(patch);
        let description = describe(&level);
        let drawing = Drawing::new(&level, &DARK, SITE_WIDTH);
        Self {
            svg: svg(&drawing, &DARK, &patch.patch.metadata.name, &description),
            description,
        }
    }
}

/// Loads the patch and writes its picture to `output`.
pub fn run(source: &PatchArgs, output: &Path) -> Result<ExitCode> {
    let picture = Picture::of(&load_engine(source, EngineConfig::default())?);
    std::fs::write(output, picture.svg).map_err(|e| format!("{}: {e}", output.display()))?;
    println!("{}", picture.description);
    Ok(ExitCode::SUCCESS)
}
