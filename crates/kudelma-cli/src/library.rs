//! `kudelma library build DIR -o OUT`: the patch library's data for the site
//! and the app (docs/design/patch-library.md, Two levels, The published
//! site; ADR-0084).
//!
//! It reads every patch in a folder, checks each one, and writes:
//!
//! - `index.json`: one small row per patch, for search and the filters
//!   (rule 11);
//! - `details/<stem>.json`: everything else about one patch, enough to
//!   check and open it with no index;
//! - `patches/<stem>.ron`: the patch file, unchanged;
//! - `pictures/<stem>.svg`: its picture.
//!
//! The output is byte-stable: patches are sorted by stem, JSON keys are
//! sorted, and the build time is given, never read from the clock inside
//! [`write()`]. So the same folder always writes the same files.

use crate::picture::Picture;
use kudelma_patch::Patch;
use kudelma_patch::metadata::{Credit, Licence, LicenceFilter, link_is_valid};
use kudelma_patch::slot::SLOT_KIND;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

/// The version of the index and detail files (rule 10). An app that reads a
/// higher one says it needs a newer Kudelma.
pub const FORMAT: u32 = 1;

/// Stems a patch may not have: they name the library's own folders and
/// files on the site, so `/library/<stem>/` would clash with them.
pub const RESERVED_STEMS: &[&str] = &["creators", "details", "index", "patches", "pictures"];

/// Why a library cannot be built. Each names the file it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The folder or a file could not be read or written.
    Io(String),
    /// A file's stem is not lower-case letters and digits joined by single
    /// hyphens, or is one of [`RESERVED_STEMS`].
    Stem(String),
    /// A file is not a patch, or does not load.
    Patch(String, String),
    /// A patch lacks metadata the library needs.
    Metadata(String, String),
    /// A credit has no name, or a link that is not http or https.
    Credit(String, String),
    /// A patch uses audio, which is in a folder beside it, so a download of
    /// the patch file alone would play without it.
    Audio(String),
    /// The folder holds no patches.
    Empty,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(why) => write!(f, "{why}"),
            Self::Stem(file) => write!(
                f,
                "{file}: a library patch's file name is lower-case letters and digits joined by hyphens, and not one of {}",
                RESERVED_STEMS.join(", ")
            ),
            Self::Patch(file, why) => write!(f, "{file}: {why}"),
            Self::Metadata(file, what) => write!(f, "{file}: a library patch needs {what}"),
            Self::Credit(file, why) => write!(f, "{file}: {why}"),
            Self::Audio(file) => write!(
                f,
                "{file}: a library patch cannot use audio files yet, since a download is the patch file alone"
            ),
            Self::Empty => write!(f, "the folder holds no patches (.ron files)"),
        }
    }
}

impl std::error::Error for Problem {}

/// One patch read from the folder: its stem, its file's bytes, and the
/// patch.
pub struct Entry {
    /// The file name without `.ron`: its key in the library.
    pub stem: String,
    /// The file as it is, which the site copies and the hash covers.
    pub bytes: Vec<u8>,
    /// The parsed patch.
    pub patch: Patch,
    /// Its picture, with the description in words.
    pub picture: Picture,
}

/// True when `stem` is lower-case ASCII letters and digits, in groups
/// joined by single hyphens, and not reserved, so it is safe in a URL
/// path and a file name on every system.
pub fn stem_is_valid(stem: &str) -> bool {
    !stem.is_empty()
        && !RESERVED_STEMS.contains(&stem)
        && stem
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

/// Checks the metadata and credits the library needs: a name, a
/// description, at least one tag, a licence, and credits that each name
/// someone and link only over http or https.
pub fn check_metadata(file: &str, patch: &Patch) -> Result<(), Problem> {
    let meta = &patch.metadata;
    let missing = [
        (meta.name.trim().is_empty(), "a name"),
        (meta.description.trim().is_empty(), "a description"),
        (meta.tags.iter().all(|tag| tag.trim().is_empty()), "at least one tag"),
        (meta.license.as_deref().is_none_or(|l| l.trim().is_empty()), "a licence"),
    ];
    if let Some((_, what)) = missing.iter().find(|(gone, _)| *gone) {
        return Err(Problem::Metadata(file.to_owned(), (*what).to_owned()));
    }
    for credit in &meta.credit_to {
        if credit.name.trim().is_empty() {
            return Err(Problem::Credit(file.to_owned(), "a credit has no name".to_owned()));
        }
        if !credit.url.is_empty() && !link_is_valid(&credit.url) {
            return Err(Problem::Credit(
                file.to_owned(),
                format!(
                    "the link of the credit to {} is not an http or https address",
                    credit.name
                ),
            ));
        }
    }
    Ok(())
}

/// Every module kind the patch uses, at its top level and inside its
/// sub-patch definitions, sorted, so an app can say what it lacks before
/// it downloads the patch (ADR-0084, FR-SHARE-02). Sub-patch instances and
/// slots are structure every build has, so their own kinds are left out;
/// the module filling a slot is a module of the level and is listed.
pub fn module_kinds(patch: &Patch) -> Vec<String> {
    let levels = std::iter::once(&patch.modules).chain(patch.subpatches.values().map(|definition| &definition.modules));
    let kinds: BTreeSet<String> = levels
        .flatten()
        .filter(|module| !module.is_instance() && module.kind != SLOT_KIND)
        .map(|module| module.kind.clone())
        .collect();
    kinds.into_iter().collect()
}

/// The lower-case hex SHA-256 of `bytes` (FIPS 180-4).
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A credit as JSON, with only the fields it has, and the sentence every
/// view shows for it (rule 3), so the site never words it itself.
fn credit_json(credit: &Credit) -> Value {
    let mut fields = serde_json::Map::new();
    fields.insert("sentence".into(), json!(credit.sentence()));
    fields.insert("name".into(), json!(credit.name));
    if !credit.work.is_empty() {
        fields.insert("work".into(), json!(credit.work));
    }
    if !credit.url.is_empty() {
        fields.insert("url".into(), json!(credit.url));
    }
    Value::Object(fields)
}

/// The index: the format, the build time, and one row per entry with only
/// what search and the filters need (rule 11).
pub fn index_json(entries: &[Entry], built: &str) -> Value {
    let rows: Vec<Value> = entries
        .iter()
        .map(|entry| {
            let meta = &entry.patch.metadata;
            json!({
                "stem": entry.stem,
                "name": meta.name,
                "tags": meta.tags,
                "authors": meta.authors,
                "credit_to": meta.credit_to.iter().map(|c| c.name.clone()).collect::<Vec<_>>(),
                "license": meta.license,
            })
        })
        .collect();
    json!({ "format": FORMAT, "built": built, "patches": rows })
}

/// What a patch's licence allows, in the words patch info uses, and its
/// answers to the licence filters (patch-metadata.md, Patch browser
/// filters), so the site filters as the app does without its own reading
/// of SPDX.
pub fn license_terms(license: Option<&str>) -> Value {
    let (summary, url) = match Licence::of(license) {
        Licence::Known(info) => (info.summary, info.url),
        other => (other.short(), None),
    };
    let mut fields = serde_json::Map::new();
    fields.insert("summary".into(), json!(summary));
    if let Some(url) = url {
        fields.insert("url".into(), json!(url));
    }
    fields.insert(
        "lets_me_change".into(),
        json!(LicenceFilter::LetsMeChange.matches(license)),
    );
    fields.insert(
        "allows_commercial_use".into(),
        json!(LicenceFilter::AllowsCommercialUse.matches(license)),
    );
    Value::Object(fields)
}

/// One entry's detail file: everything the browser shows about it, and
/// enough to check and open it with no index. Paths are relative to the
/// detail file.
pub fn detail_json(entry: &Entry) -> Value {
    let meta = &entry.patch.metadata;
    json!({
        "format": FORMAT,
        "stem": entry.stem,
        "name": meta.name,
        "description": meta.description,
        "authors": meta.authors,
        "credit_to": meta.credit_to.iter().map(credit_json).collect::<Vec<_>>(),
        "tags": meta.tags,
        "license": meta.license,
        "license_terms": license_terms(meta.license.as_deref()),
        "self_playing": meta.self_playing,
        "featured": meta.featured,
        "modules": module_kinds(&entry.patch),
        "file": format!("../patches/{}.ron", entry.stem),
        "bytes": entry.bytes.len(),
        "sha256": sha256_hex(&entry.bytes),
        "picture": format!("../pictures/{}.svg", entry.stem),
        "picture_description": entry.picture.description,
    })
}

/// JSON text as the library writes it, with a final new line: compact for
/// the index, which every opening of the browser downloads (rule 11), and
/// pretty for a detail file, which a person may read.
fn text(value: &Value, pretty: bool) -> String {
    let mut text = if pretty {
        serde_json::to_string_pretty(value)
    } else {
        serde_json::to_string(value)
    }
    .expect("JSON values always print");
    text.push('\n');
    text
}

/// Reads every `.ron` file directly in `folder`, sorted by stem, and checks
/// each stem and each patch's metadata. `load` checks that a patch loads
/// with this build's modules; it returns why when it does not.
pub fn read_folder(folder: &Path, load: impl Fn(&Path) -> Result<Picture, String>) -> Result<Vec<Entry>, Problem> {
    let listing = std::fs::read_dir(folder).map_err(|e| Problem::Io(format!("{}: {e}", folder.display())))?;
    let mut paths: Vec<PathBuf> = Vec::new();
    for item in listing {
        let path = item
            .map_err(|e| Problem::Io(format!("{}: {e}", folder.display())))?
            .path();
        if path.extension().is_none_or(|e| e != "ron") {
            continue;
        }
        // Not `is_file`, which says false for a file it cannot look at: that
        // patch would be missing from the library with no word of it.
        let looked = std::fs::metadata(&path).map_err(|e| Problem::Io(format!("{}: {e}", path.display())))?;
        if looked.is_file() {
            paths.push(path);
        }
    }
    paths.sort();
    let mut entries = Vec::new();
    for path in paths {
        let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if !stem_is_valid(&stem) {
            return Err(Problem::Stem(file));
        }
        let bytes = std::fs::read(&path).map_err(|e| Problem::Io(format!("{file}: {e}")))?;
        let source = std::str::from_utf8(&bytes).map_err(|_| Problem::Patch(file.clone(), "not UTF-8 text".into()))?;
        let patch = Patch::from_ron(source).map_err(|e| Problem::Patch(file.clone(), e.to_string()))?;
        check_metadata(&file, &patch)?;
        if patch.has_audio() {
            return Err(Problem::Audio(file));
        }
        let picture = load(&path).map_err(|why| Problem::Patch(file.clone(), why))?;
        entries.push(Entry {
            stem,
            bytes,
            patch,
            picture,
        });
    }
    if entries.is_empty() {
        return Err(Problem::Empty);
    }
    // By stem, not by path: `fm-feedback-delay1.ron` sorts before
    // `fm-feedback.ron`, but its stem sorts after.
    entries.sort_by(|a, b| a.stem.cmp(&b.stem));
    Ok(entries)
}

/// The stems the index in `out` lists, from an earlier build. Empty with no
/// index, or one that cannot be read: then nothing says which files there
/// are the library's. Only valid stems count, so none leads out of `out`.
fn stems_built_before(out: &Path) -> Vec<String> {
    let index = std::fs::read(out.join("index.json")).unwrap_or_default();
    let index: Value = serde_json::from_slice(&index).unwrap_or_default();
    let rows = index["patches"].as_array().map(Vec::as_slice).unwrap_or_default();
    rows.iter()
        .filter_map(|row| row["stem"].as_str())
        .filter(|stem| stem_is_valid(stem))
        .map(ToOwned::to_owned)
        .collect()
}

/// Writes the index, the detail files, the patch copies, and the pictures into `out`,
/// making its folders. Deletes the files of a patch that the index of an
/// earlier build there lists and this one does not; no other file is
/// touched. Returns the number of patches written.
pub fn write(entries: &[Entry], out: &Path, built: &str) -> Result<usize, Problem> {
    let io = |path: &Path, e: std::io::Error| Problem::Io(format!("{}: {e}", path.display()));
    for folder in ["details", "patches", "pictures"] {
        let dir = out.join(folder);
        std::fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
    }
    let kept: BTreeSet<&str> = entries.iter().map(|entry| entry.stem.as_str()).collect();
    for stem in stems_built_before(out)
        .iter()
        .filter(|stem| !kept.contains(stem.as_str()))
    {
        for file in [
            format!("details/{stem}.json"),
            format!("patches/{stem}.ron"),
            format!("pictures/{stem}.svg"),
        ] {
            let path = out.join(file);
            match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(&path, e)),
                _ => {}
            }
        }
    }
    let index = out.join("index.json");
    std::fs::write(&index, text(&index_json(entries, built), false)).map_err(|e| io(&index, e))?;
    for entry in entries {
        let detail = out.join("details").join(format!("{}.json", entry.stem));
        std::fs::write(&detail, text(&detail_json(entry), true)).map_err(|e| io(&detail, e))?;
        let copy = out.join("patches").join(format!("{}.ron", entry.stem));
        std::fs::write(&copy, &entry.bytes).map_err(|e| io(&copy, e))?;
        let picture = out.join("pictures").join(format!("{}.svg", entry.stem));
        std::fs::write(&picture, &entry.picture.svg).map_err(|e| io(&picture, e))?;
    }
    Ok(entries.len())
}

#[cfg(test)]
mod tests;
