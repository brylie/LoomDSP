//! Loading audio files into data slots (`docs/design/module-data.md`, Loading
//! audio into a slot).
//!
//! A file can come from anyone, so it is opened and read with care: only a
//! regular file, never a pipe or a device; for a file a patch names, never
//! through a link; and never more of it than the slot and the patch have room
//! for. Control or worker thread only.

use crate::audio_folder::{Encoded, encode};
use loom_codecs::flac;
use loom_core::{
    AudioFile, Buffer, BufferSpec, Cleaned, Controller, ConvertError, Graph, LoomError, ModuleId, Scale, SlotData,
};
use loom_patch::data::name;
use loom_patch::{Patch, PatchData};
use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

mod check;
mod decode;
mod digest;
pub use check::{AudioCheck, WholeAudio};
use decode::{Facts, Formats, Reader, Stoppable};
pub use digest::Digest;
use digest::Digesting;
pub(crate) use digest::{CopyError, Summing, copy_same};

/// Most audio one patch holds, in seconds.
pub const MAX_SECONDS: f64 = 30.0 * 60.0;
/// Most memory the audio of one patch takes, in bytes: as it was loaded, and as
/// the engine plays it.
pub const MAX_BYTES: usize = 1 << 30;
/// Most memory one load takes for the audio as it is in the file.
const MAX_LOAD_BYTES: usize = 512 << 20;
/// Sums of lengths can differ in the last digits with their order.
const SECONDS_SLACK: f64 = 0.001;

/// Why audio could not be loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    /// Not an audio file, or of a kind this build does not read.
    NotAudio,
    /// Neither mono nor stereo.
    Channels(u16),
    /// More than two channels.
    ManyChannels,
    /// A sample rate no audio has.
    Rate,
    /// The file ends before the audio it says it holds.
    Incomplete,
    /// The file breaks a rule of its format, or its checksum is wrong.
    Damaged,
    /// A file a patch names that does not say how long it is.
    NoLength,
    /// A file with no audio in it.
    Empty,
    /// Shorter than one frame of a slot that holds frames.
    ShorterThanFrame(u32),
    /// The patch would hold more than [`MAX_SECONDS`] of audio.
    PatchFull,
    /// The patch's audio would take more than [`MAX_BYTES`] of memory.
    MemoryFull,
    /// The system gave no more memory.
    Memory,
    /// A name that is not allowed, a link, or not a file at all.
    NotAllowed,
    /// The system's reason.
    System(io::ErrorKind),
    /// The caller asked to stop.
    Stopped,
    /// The reader failed in a way it should not.
    Failed,
    /// The slot does not take it, with the reason.
    Refused(&'static str),
}

impl LoadError {
    /// True when there is no file.
    pub fn is_missing(self) -> bool {
        self == Self::System(io::ErrorKind::NotFound)
    }

    /// True when the patch has no room for the audio now.
    pub fn is_for_room(self) -> bool {
        matches!(self, Self::PatchFull | Self::MemoryFull)
    }

    /// True when the file is good, and only does not fit.
    pub fn does_not_fit(self) -> bool {
        self.is_for_room() || self == Self::Memory
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAudio => f.write_str(
                "it is not an audio file LoomDSP can read; use FLAC, or WAV with 8 to 32 bits or 32-bit float",
            ),
            Self::Channels(channels) => write!(f, "it has {channels} channels; use mono or stereo"),
            Self::ManyChannels => f.write_str("it has more than 2 channels; use mono or stereo"),
            Self::Rate => f.write_str("its sample rate is outside 8 to 384 kHz"),
            Self::Incomplete => f.write_str("the file is incomplete"),
            Self::Damaged => f.write_str("the file is damaged, or is not plain FLAC"),
            Self::NoLength => f.write_str("it does not say how long it is"),
            Self::Empty => f.write_str("it holds no audio"),
            Self::ShorterThanFrame(length) => write!(f, "it is shorter than one frame of {length} samples"),
            Self::PatchFull => f.write_str("the patch would hold more than 30 minutes of audio"),
            Self::MemoryFull => f.write_str("the patch would hold more than 1 GB of audio"),
            Self::Memory => f.write_str("there is not enough memory"),
            Self::NotAllowed => f.write_str("it is not a plain file"),
            Self::System(io::ErrorKind::NotFound) => f.write_str("the file is missing"),
            Self::System(io::ErrorKind::PermissionDenied) => f.write_str("you do not have permission to read it"),
            Self::System(_) => f.write_str("the system could not read it"),
            Self::Stopped => f.write_str("the load was stopped"),
            Self::Failed => f.write_str("it could not be read"),
            Self::Refused(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<io::Error> for LoadError {
    fn from(error: io::Error) -> Self {
        // A reason of our own comes through a reader as it went in.
        let own = error.get_ref().and_then(|inner| inner.downcast_ref()).copied();
        own.unwrap_or(Self::System(error.kind()))
    }
}

impl From<ConvertError> for LoadError {
    fn from(error: ConvertError) -> Self {
        match error {
            ConvertError::Stopped => Self::Stopped,
            ConvertError::Memory => Self::Memory,
        }
    }
}

impl From<LoomError> for LoadError {
    fn from(error: LoomError) -> Self {
        match error {
            LoomError::DataDoesNotFit { reason, .. } => Self::Refused(reason),
            _ => Self::Failed,
        }
    }
}

/// The room a patch has left for audio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// Seconds, of every slot a file would write.
    pub seconds: f64,
    /// Bytes of memory.
    pub bytes: usize,
}

impl Default for Room {
    fn default() -> Self {
        Self::ALL
    }
}

impl Room {
    /// The room of a patch with no audio.
    pub const ALL: Self = Self {
        seconds: MAX_SECONDS,
        bytes: MAX_BYTES,
    };

    /// True when this has more of what `error` was short of than `before` had.
    pub fn has_more(&self, before: &Self, error: LoadError) -> bool {
        match error {
            LoadError::PatchFull => self.seconds > before.seconds + SECONDS_SLACK,
            LoadError::MemoryFull => self.bytes > before.bytes,
            _ => false,
        }
    }

    /// True when audio of this length still fits.
    pub fn fits_seconds(&self, seconds: f64) -> bool {
        seconds <= self.seconds + SECONDS_SLACK
    }

    /// Takes the room of one buffer that `slots` slots of the patch hold.
    /// Negative room is kept, as 0 bytes or as negative seconds.
    pub fn take(&mut self, buffer: &Buffer, slots: usize) {
        self.seconds -= buffer.source().seconds() * slots as f64;
        self.bytes = self.bytes.saturating_sub(buffer.bytes());
    }
}

/// What to load audio for.
pub struct Load<'a> {
    /// The slot's limits.
    pub limits: BufferSpec,
    /// The engine's sample rate.
    pub sample_rate: f32,
    /// The room the patch has.
    pub room: Room,
    /// How many slots of the patch take it.
    pub slots: usize,
    /// Slice points, in the file's frames.
    pub slices: Vec<usize>,
    /// Asked now and then whether to give up.
    pub stop: &'a dyn Fn() -> bool,
}

/// Part of a file that a slot kept.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kept {
    /// Seconds kept, and in the file when that is known.
    Seconds(f64, Option<f64>),
    /// Frames of the slot's frame length kept, and in the file when that is
    /// known.
    Frames(u64, Option<u64>),
}

/// What was changed on the way in.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Changes {
    /// The file was longer than the slot.
    pub kept: Option<Kept>,
    /// Two channels were averaged into one.
    pub mixed_to_mono: bool,
    /// Samples that were not safe to play.
    pub cleaned: Cleaned,
    /// Slice points past the end, or past the most a buffer has.
    pub slices_cut: usize,
    /// The file has more bits than the 24 that are kept. No change a player has
    /// to hear about for a file a patch names, so it is none of the texts.
    pub to_24_bits: bool,
}

impl Changes {
    /// Whether the audio is exactly that of the file. Slice points are not in the
    /// file.
    fn keeps_all(&self) -> bool {
        let same = Self {
            slices_cut: self.slices_cut,
            ..Self::default()
        };
        *self == same
    }

    /// Each change as a player reads it.
    pub fn texts(&self) -> Vec<String> {
        let mut texts = Vec::new();
        match self.kept {
            Some(Kept::Seconds(kept, Some(of))) => texts.push(format!("kept the first {kept:.1} s of {of:.1} s")),
            Some(Kept::Seconds(kept, None)) => texts.push(format!("kept the first {kept:.1} s")),
            Some(Kept::Frames(kept, Some(of))) => texts.push(format!("kept the first {kept} frames of {of}")),
            Some(Kept::Frames(kept, None)) => texts.push(format!("kept the first {kept} frames")),
            None => {}
        }
        if self.mixed_to_mono {
            texts.push("mixed to mono".to_string());
        }
        let samples = |n: usize| if n == 1 { "sample was" } else { "samples were" };
        let Cleaned { silenced, limited } = self.cleaned;
        if silenced > 0 {
            texts.push(format!("{silenced} bad {} silenced", samples(silenced)));
        }
        if limited > 0 {
            texts.push(format!("{limited} too loud {} limited", samples(limited)));
        }
        match self.slices_cut {
            0 => {}
            1 => texts.push("1 slice point was left out".to_string()),
            cut => texts.push(format!("{cut} slice points were left out")),
        }
        texts
    }
}

/// Audio that was loaded.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// The audio.
    pub buffer: Arc<Buffer>,
    /// The file it is in.
    pub path: PathBuf,
    /// That file's size and time when it was read.
    pub stamp: Option<Stamp>,
    /// What was changed on the way in.
    pub changes: Changes,
    /// The audio as the bytes of its file in a patch, for a file the player
    /// chose. One a patch names is in its file already.
    pub encoded: Option<Arc<Encoded>>,
    /// The digest of that file, for a file a patch names that holds exactly this
    /// audio.
    pub digest: Option<Digest>,
}

/// A file's size and modification time, to tell whether it is still the one
/// that was read or written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    modified: SystemTime,
    size: u64,
}

impl Stamp {
    /// Of these facts.
    pub(crate) fn of(facts: &Metadata) -> Option<Self> {
        Some(Self {
            modified: facts.modified().ok()?,
            size: facts.len(),
        })
    }

    /// Of the regular file at `path`. A link is not one.
    pub fn at(path: &Path) -> Option<Self> {
        let facts = std::fs::symlink_metadata(path).ok()?;
        facts.is_file().then(|| Self::of(&facts))?
    }
}

/// Loads a file the player chose, and encodes its audio as the patch's own file
/// will hold it. It may be reached through a link.
///
/// # Errors
///
/// [`LoadError`]. Nothing is kept.
pub fn load_chosen(path: &Path, load: &Load<'_>) -> Result<Loaded, LoadError> {
    let file = open_regular(path, true)?;
    let loaded = read_audio(&file, path, load, None)?;
    let encoded = encode(loaded.buffer.source(), load.stop)?;
    Ok(Loaded {
        encoded: Some(Arc::new(encoded)),
        ..loaded
    })
}

/// Loads the file a patch names.
///
/// # Errors
///
/// [`LoadError`]. Nothing is kept.
pub fn load_named(named: &AudioFile, load: &Load<'_>) -> Result<Loaded, LoadError> {
    let base = named.base.as_deref().ok_or(LoadError::NotAllowed)?;
    let (path, file) = open_named(base, &named.file)?;
    read_audio(&file, &path, load, Some(named.scale))
}

/// Opens the file `reference` names in `base`: a folder that is no link, with a
/// regular file in it that is no link either. The folder is looked at again
/// once the file is open, so a folder swapped for a link is noticed.
pub(crate) fn open_named(base: &Path, reference: &str) -> Result<(PathBuf, File), LoadError> {
    let (folder, file) = name::split(reference).map_err(|_| LoadError::NotAllowed)?;
    let folder = base.join(folder);
    let path = folder.join(file);
    check_folder(&folder)?;
    let file = open_regular(&path, false)?;
    check_folder(&folder)?;
    Ok((path, file))
}

/// Checks that `folder` is a folder and not a link to one.
pub(crate) fn check_folder(folder: &Path) -> Result<(), LoadError> {
    if std::fs::symlink_metadata(folder)?.is_dir() {
        Ok(())
    } else {
        Err(LoadError::NotAllowed)
    }
}

/// Opens a regular file to read. Opening never waits, as it would for a pipe
/// that nothing writes to.
fn open_regular(path: &Path, through_links: bool) -> Result<File, LoadError> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let links = if through_links { 0 } else { libc::O_NOFOLLOW };
        options.custom_flags(libc::O_NONBLOCK | links);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        /// Opens a link itself instead of what it points to.
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        if !through_links {
            options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        }
    }
    let file = options.open(path).map_err(|error| {
        // The system's own error for a link differs from system to system.
        let is_link = !through_links && std::fs::symlink_metadata(path).is_ok_and(|facts| facts.is_symlink());
        if is_link { LoadError::NotAllowed } else { error.into() }
    })?;
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(LoadError::NotAllowed)
    }
}

/// Does `work` on audio named `what`, and turns a panic in it into an error: a
/// strange file must not take the app down, or leave it waiting for a result
/// that never comes. The log names the audio, after the panic's own message.
///
/// # Errors
///
/// What `work` gives, or [`LoadError::Failed`].
pub fn guarded<T>(what: &str, work: impl FnOnce() -> Result<T, LoadError>) -> Result<T, LoadError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| {
        eprintln!("loom: a bug stopped the work on {}", name::shown(what));
        Err(LoadError::Failed)
    })
}

/// Reads `file` for a slot. `scale` is that of a file a patch names.
fn read_audio(file: &File, path: &Path, load: &Load<'_>, scale: Option<Scale>) -> Result<Loaded, LoadError> {
    let facts_of_file = file.metadata()?;
    let formats = if scale.is_some() {
        Formats::InPatch
    } else {
        Formats::All
    };
    let stop = load.stop;
    let digesting = Digesting::default();
    let open = || {
        let source = digesting.tap(file);
        Reader::open(BufReader::new(Stoppable { source, stop }), formats)
    };
    let mut reader = open()?;
    let facts = reader.facts();
    check_claim(&facts, facts_of_file.len())?;
    let rate = facts.sample_rate as f32;
    let most = most_frames(&facts, &load.limits);
    let in_file = match facts.frames {
        Some(frames) => frames,
        // Counted no further than it matters, and read again from the start.
        None => {
            let frames = reader.count(most as u64 + 1, stop)?;
            reader = open()?;
            frames
        }
    };
    let (frames, kept) = frames_to_read(&facts, in_file, most, &load.limits)?;
    let channels = facts.channels.min(load.limits.channels);
    check_room(frames, channels, rate, load)?;

    let (audio, cleaned) = decode::decode(&mut reader, frames, channels, scale, stop)?;
    if frames as u64 == in_file {
        reader.finish()?;
    }
    let buffer = Buffer::convert(Arc::new(audio), &load.limits, load.sample_rate, stop)?;
    let buffer = buffer.with_slices(load.slices.clone());
    let slices: BTreeSet<usize> = load.slices.iter().copied().collect();
    let changes = Changes {
        kept,
        mixed_to_mono: channels < facts.channels,
        cleaned,
        slices_cut: slices.len() - buffer.source_slices().len(),
        to_24_bits: facts.is_wide(),
    };
    drop(reader);
    // Samples past the last whole frame are no change that is said.
    let digest = if scale.is_some() && frames as u64 == in_file && changes.keeps_all() {
        digesting.finish(file, facts_of_file.len(), stop)?
    } else {
        None
    };
    Ok(Loaded {
        buffer: Arc::new(buffer),
        path: path.to_path_buf(),
        stamp: Stamp::of(&facts_of_file),
        changes,
        encoded: None,
        digest,
    })
}

/// Checks that a file of `size` bytes can hold the frames it states, before
/// memory is taken for them.
fn check_claim(facts: &Facts, size: u64) -> Result<(), LoadError> {
    if facts.is_claim && facts.frames.unwrap_or_default() > flac::most_frames(size) {
        return Err(LoadError::Incomplete);
    }
    Ok(())
}

/// The most frames of a file that a slot takes.
fn most_frames(facts: &Facts, limits: &BufferSpec) -> usize {
    limits
        .max_frames(facts.sample_rate as f32)
        .min(MAX_LOAD_BYTES / (facts.channels * size_of::<f32>()))
}

/// How many of the `in_file` frames of the file the slot keeps, at most `most`,
/// and what to say when that is not all of them.
fn frames_to_read(
    facts: &Facts,
    in_file: u64,
    most: usize,
    limits: &BufferSpec,
) -> Result<(usize, Option<Kept>), LoadError> {
    if in_file == 0 {
        return Err(LoadError::Empty);
    }
    let frames = usize::try_from(in_file).unwrap_or(usize::MAX).min(most);
    let is_cut = (frames as u64) < in_file;
    // What a FLAC file states is only checked when all of it is read.
    let is_known = !facts.is_claim || !is_cut;
    let Some(length) = limits.frame_length else {
        let seconds = |frames: u64| frames as f64 / f64::from(facts.sample_rate);
        let of = is_known.then(|| seconds(in_file));
        return Ok((frames, is_cut.then(|| Kept::Seconds(seconds(frames as u64), of))));
    };
    let length_in = length as usize;
    let whole = frames / length_in;
    if whole == 0 {
        return Err(LoadError::ShorterThanFrame(length));
    }
    let frames_in_file = in_file / u64::from(length);
    let is_cut = (whole as u64) < frames_in_file || !is_known;
    let of = is_known.then_some(frames_in_file);
    Ok((whole * length_in, is_cut.then_some(Kept::Frames(whole as u64, of))))
}

/// Checks that the patch has room for this much audio.
fn check_room(frames: usize, channels: usize, rate: f32, load: &Load<'_>) -> Result<(), LoadError> {
    let seconds = frames as f64 / f64::from(rate) * load.slots as f64;
    if !load.room.fits_seconds(seconds) {
        return Err(LoadError::PatchFull);
    }
    let frame = channels * size_of::<f32>();
    let mut bytes = frames.saturating_mul(frame);
    if load.limits.frame_length.is_none() && rate != load.sample_rate {
        let played = (frames as f64 * f64::from(load.sample_rate) / f64::from(rate)).ceil() as usize;
        bytes = bytes.saturating_add(
            played
                .min(load.limits.max_frames(load.sample_rate))
                .saturating_mul(frame),
        );
    }
    if bytes > load.room.bytes {
        return Err(LoadError::MemoryFull);
    }
    Ok(())
}

/// Audio that a graph names and does not hold in memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    /// The file.
    pub file: Arc<AudioFile>,
    /// The limits of the slots that name it.
    pub limits: BufferSpec,
    /// Those slots.
    pub targets: Vec<(ModuleId, usize)>,
}

/// The audio `graph` names and does not hold, each file once for each kind of
/// slot, so copies of a module share it.
pub fn pending(graph: &Graph) -> Vec<Pending> {
    let mut found: Vec<Pending> = Vec::new();
    // By file, so a patch of many files is not searched for each of them.
    let mut by_file: HashMap<Arc<AudioFile>, Vec<usize>> = HashMap::new();
    for (id, node) in graph.nodes() {
        for (index, spec) in node.descriptor.data.iter().enumerate() {
            let Some(&limits) = spec.buffer() else { continue };
            let Some(file) = node.data(index).and_then(SlotData::file) else {
                continue;
            };
            let same_file = by_file.entry(Arc::clone(file)).or_default();
            match same_file.iter().find(|&&at| found[at].limits == limits) {
                Some(&at) => found[at].targets.push((id, index)),
                None => {
                    same_file.push(found.len());
                    found.push(Pending {
                        file: Arc::clone(file),
                        limits,
                        targets: vec![(id, index)],
                    });
                }
            }
        }
    }
    found
}

/// What to say when the audio of `module` could not be loaded.
pub fn missing_text(module: &str, file: &AudioFile, error: LoadError) -> String {
    let reason = if error.is_missing() {
        String::new()
    } else {
        format!(" ({error})")
    };
    let what = if error.does_not_fit() {
        "Audio not loaded"
    } else {
        "Missing audio"
    };
    format!(
        "{what} for \"{}\": {}{reason}",
        name::shown(module),
        name::shown(&file.file)
    )
}

/// How many places of a patch name each file and play it: what a load of the
/// file adds to the patch's minutes.
#[derive(Debug, Default)]
pub struct Places(HashMap<(String, Option<Arc<Path>>), usize>);

impl Places {
    /// Of `patch`.
    pub fn of(mut patch: Patch) -> Self {
        let mut places = Self::default();
        patch.each_data(|place, _, entry| {
            if let PatchData::Buffer(buffer) = entry
                && place.held.is_none()
                && buffer.audio.is_none()
            {
                let file = (buffer.file.clone(), buffer.base.clone());
                *places.0.entry(file).or_default() += 1;
            }
        });
        places
    }

    /// Of `file`. At least 1, since something asks for it.
    pub fn naming(&self, file: &AudioFile) -> usize {
        let key = (file.file.clone(), file.base.clone());
        self.0.get(&key).copied().unwrap_or_default().max(1)
    }
}

/// Loads all the audio that `patch`, which is in `controller`, names, and waits
/// for it: for a tool with no window. Returns what to tell the user.
pub fn load_all(controller: &mut Controller, patch: Patch) -> Vec<String> {
    let mut texts = Vec::new();
    let mut room = Room::ALL;
    let mut loaded = Vec::new();
    let places = Places::of(patch);
    for pending in pending(controller.graph()) {
        let slots = places.naming(&pending.file);
        let load = Load {
            limits: pending.limits,
            sample_rate: controller.config().sample_rate,
            room,
            slots,
            slices: pending.file.slices.clone(),
            stop: &|| false,
        };
        let module = pending.targets[0].0;
        // One that the slot would refuse takes no other along.
        let audio = guarded(&pending.file.file, || load_named(&pending.file, &load)).and_then(|audio| {
            let refused = audio.buffer.misfit(&pending.limits);
            refused.map_or(Ok(audio), |reason| Err(LoadError::Refused(reason)))
        });
        match audio {
            Ok(audio) => {
                room.take(&audio.buffer, slots);
                for text in audio.changes.texts() {
                    texts.push(format!("{}: {text}", pending.file.file));
                }
                let value = SlotData::Buffer(audio.buffer);
                loaded.extend(pending.targets.iter().map(|&(id, index)| (id, index, value.clone())));
            }
            Err(error) => {
                let node = controller.graph().node(module);
                let name = node.map_or("", |n| n.label.as_deref().unwrap_or(n.descriptor.name));
                texts.push(missing_text(name, &pending.file, error));
            }
        }
    }
    // One batch is one command, however many files there are.
    if let Err(error) = controller.set_data_all(loaded) {
        texts.push(error.to_string());
    }
    texts
}

#[cfg(test)]
mod tests;
