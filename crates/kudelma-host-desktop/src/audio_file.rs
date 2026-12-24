//! Loading audio files into data slots (`docs/design/module-data.md`, Loading
//! audio into a slot).
//!
//! A file can come from anyone, so it is opened and read with care: only a
//! regular file, never a pipe or a device; for a file a patch names, never
//! through a link; and never more of it than the slot and the patch have room
//! for. Control or worker thread only.

use crate::audio_folder::{Encoded, encode_at_most};
use kudelma_codecs::flac;
use kudelma_core::{
    AudioFile, Buffer, BufferSpec, Cleaned, Controller, ConvertError, Graph, KudelmaError, ModuleId, Scale, SlotData,
    WAVETABLE_FRAME, wavetable_default_length, wavetable_length_problem,
};
use kudelma_patch::data::name;
use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

mod check;
mod count;
mod decode;
mod digest;
mod limits;
mod look;
pub use check::{AudioCheck, WholeAudio};
pub use count::{Count, Place, PlaceAudio, Sound, most_encoded};
use decode::{Facts, Formats, Reader, Stoppable};
pub use digest::Digest;
use digest::Digesting;
pub(crate) use digest::{CopyError, Summing, copy_same};
pub use limits::{
    Amounts, CONVERTED, FILES, GB, Limit, Limits, MB, ORIGINALS, PLACES, amount_text, count_text, file_too_large,
    memory_text, rate_text, size_text,
};
pub use look::{FileFacts, Looks, Named, Reading, Seen};

/// Most memory one load takes for the audio as it is in the file.
const MAX_LOAD_BYTES: usize = 512 * MB as usize;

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
    /// A frame length that a patch states for a wavetable and that cannot be
    /// read: not one this version reads, or longer than the file
    /// (`docs/design/wavetables.md`, In the patch file).
    FrameLength {
        /// The stated length.
        length: u32,
        /// Whether it is longer than the file, rather than not one it reads.
        longer: bool,
    },
    /// The patch has no room for it.
    NoRoom(Limit),
    /// The patch has no memory for the levels of a wavetable
    /// (`docs/design/wavetables.md`, rule 28).
    NoRoomForLevels {
        /// The bytes its levels take.
        levels: u64,
    },
    /// A file that the player loaded, and that is past the limit of files once it is
    /// encoded.
    TooLarge {
        /// Its size as a patch file, in bytes. None when encoding stopped as soon as
        /// it was past the room.
        encoded: Option<u64>,
        /// The room for files that is left in the patch, in bytes.
        room: u64,
    },
    /// A file a patch names that is not as it was when the patch was opened.
    Changed,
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

    /// True when the file is good, and only does not fit.
    pub fn does_not_fit(self) -> bool {
        matches!(
            self,
            Self::NoRoom(_) | Self::NoRoomForLevels { .. } | Self::TooLarge { .. } | Self::Memory
        )
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAudio => f.write_str(
                "it is not an audio file Kudelma can read; use FLAC, or WAV with 8 to 32 bits or 32-bit float",
            ),
            Self::Channels(channels) => write!(f, "it has {channels} channels; use mono or stereo"),
            Self::ManyChannels => f.write_str("it has more than 2 channels; use mono or stereo"),
            Self::Rate => f.write_str("its sample rate is outside 8 to 384 kHz"),
            Self::Incomplete => f.write_str("the file is incomplete"),
            Self::Damaged => f.write_str("the file is damaged, or is not plain FLAC"),
            Self::NoLength => f.write_str("it does not say how long it is"),
            Self::Empty => f.write_str("it holds no audio"),
            Self::ShorterThanFrame(length) => write!(f, "it is shorter than one frame of {length} samples"),
            Self::FrameLength { length, longer: true } => {
                write!(
                    f,
                    "its frame length, {}, is longer than the file",
                    count_text(u64::from(*length))
                )
            }
            Self::FrameLength { length, longer: false } => write!(
                f,
                "its frame length, {}, is not one that this version reads",
                count_text(u64::from(*length))
            ),
            Self::NoRoom(limit) => limit.fmt(f),
            Self::NoRoomForLevels { levels } => {
                write!(
                    f,
                    "its levels need about {}, and {}",
                    memory_text(*levels),
                    Limit::Memory
                )
            }
            Self::TooLarge { encoded, room } => f.write_str(&file_too_large(*encoded, *room)),
            Self::Changed => f.write_str("it changed on the disk"),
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

impl From<KudelmaError> for LoadError {
    fn from(error: KudelmaError) -> Self {
        match error {
            KudelmaError::DataDoesNotFit { reason, .. } => Self::Refused(reason),
            _ => Self::Failed,
        }
    }
}

/// What to load audio for.
pub struct Load<'a> {
    /// The slot's limits.
    pub limits: BufferSpec,
    /// The engine's sample rate.
    pub sample_rate: f32,
    /// The most that the audio may take.
    pub room: Amounts,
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

impl Kept {
    /// A cut of a wavetable, counted in samples, as frames of `length`: the
    /// whole frames kept, and those the file holds, its last one counted when it
    /// is not whole (`docs/design/wavetables.md`, Words).
    fn in_frames_of(self, length: u32) -> Self {
        match self {
            Self::Frames(kept, of) => {
                let length = u64::from(length.max(1));
                Self::Frames(kept / length, of.map(|of| of.div_ceil(length)))
            }
            seconds @ Self::Seconds(..) => seconds,
        }
    }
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

    /// Bytes of the file.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Of the regular file at `path`. A link is not one.
    pub fn at(path: &Path) -> Option<Self> {
        let facts = std::fs::symlink_metadata(path).ok()?;
        facts.is_file().then(|| Self::of(&facts))?
    }
}

/// Loads a file the player chose, and encodes its audio as the patch's own file
/// will hold it. It may be reached through a link. It is encoded before it is
/// converted, so a file past the room for files is refused before that work.
///
/// # Errors
///
/// [`LoadError`]. Nothing is kept.
pub fn load_chosen(path: &Path, load: &Load<'_>) -> Result<Loaded, LoadError> {
    let file = open_regular(path, true)?;
    read_audio(&file, path, load, None, Some(load.room.files))
}

/// How a load learns the frame length of a wavetable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stated {
    /// A file the player chose: the default for its length.
    Chosen,
    /// A file a patch names, with the length it states, if any. None is the
    /// slot's own, 2,048.
    Named(Option<u32>),
}

/// Loads the file a patch names, when it is as a look `seen` it: audio of the
/// same size, rate, channels, bits, and frames. Any other is not decoded.
///
/// # Errors
///
/// [`LoadError`]. Nothing is kept.
pub fn load_named(named: &AudioFile, seen: &Seen, load: &Load<'_>) -> Result<Loaded, LoadError> {
    let expected = match seen {
        Seen::Audio(facts) => *facts,
        Seen::Not { why, .. } => return Err(*why),
    };
    let base = named.base.as_deref().ok_or(LoadError::NotAllowed)?;
    let (path, file) = open_named(base, &named.file)?;
    let named = Some((named.scale, expected, named.frame_length));
    read_audio(&file, &path, load, named, None)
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

/// Opens a regular file to read.
fn open_regular(path: &Path, through_links: bool) -> Result<File, LoadError> {
    let file = open_plain(path, through_links).map_err(|error| {
        // The system's own error for a link differs from system to system.
        let is_link = !through_links && std::fs::symlink_metadata(path).is_ok_and(|facts| facts.is_symlink());
        if is_link { LoadError::NotAllowed } else { error.into() }
    })?;
    file.ok_or(LoadError::NotAllowed)
}

/// Opens a file to read, or gives `None` when it is not a regular one. Opening never
/// waits, as it would for a pipe that nothing writes to.
pub(crate) fn open_plain(path: &Path, through_links: bool) -> io::Result<Option<File>> {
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
    let file = options.open(path)?;
    let is_plain = file.metadata()?.is_file();
    Ok(is_plain.then_some(file))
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
        eprintln!("kudelma: a bug stopped the work on {}", name::shown(what));
        Err(LoadError::Failed)
    })
}

/// Reads `file` for a slot. A file a patch names has a scale, and is as it was
/// seen. With a `ceiling`, the audio is encoded as a patch file before it is
/// converted, and refused when that file would be larger.
fn read_audio(
    file: &File,
    path: &Path,
    load: &Load<'_>,
    named: Option<(Scale, FileFacts, Option<u32>)>,
    ceiling: Option<u64>,
) -> Result<Loaded, LoadError> {
    let facts_of_file = file.metadata()?;
    let scale = named.map(|(scale, ..)| scale);
    let stated = named.map_or(Stated::Chosen, |(.., length)| Stated::Named(length));
    let formats = if named.is_some() {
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
    if let Some((_, expected, _)) = named
        && FileFacts::of(&facts, facts_of_file.len()) != Some(expected)
    {
        return Err(LoadError::Changed);
    }
    check_claim(&facts, facts_of_file.len())?;
    let most = most_frames(&facts, &load.limits);
    let in_file = match facts.frames {
        Some(frames) => frames,
        // Counted no further than it matters, and read again from the start.
        None => {
            let most = (most as u64).min(frames_with_room(&facts, load));
            let frames = reader.count(most + 1, stop)?;
            reader = open()?;
            frames
        }
    };
    let (frames, kept) = frames_to_read(&facts, in_file, &load.limits)?;
    let table_length = table_length(frames, &load.limits, stated)?;
    let kept = match (kept, table_length) {
        (Some(kept), Some(length)) => Some(kept.in_frames_of(length)),
        (kept, _) => kept,
    };
    let channels = facts.channels.min(load.limits.channels);
    check_room(frames, channels, table_length, &facts, load)?;

    let (audio, cleaned) = decode::decode(&mut reader, frames, channels, scale, stop)?;
    if frames as u64 == in_file {
        reader.finish()?;
    }
    let encoded = ceiling.map(|ceiling| encode_at_most(&audio, stop, ceiling));
    let encoded = encoded.transpose()?.map(Arc::new);
    let buffer = Buffer::convert(Arc::new(audio), &load.limits, load.sample_rate, stop)?;
    let buffer = match table_length {
        Some(length) => buffer.with_frame_length(Some(length)),
        None => buffer,
    };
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
        encoded,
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

/// How many of the `in_file` frames of the file the slot keeps, and what to say
/// when that is not all of them.
fn frames_to_read(facts: &Facts, in_file: u64, limits: &BufferSpec) -> Result<(usize, Option<Kept>), LoadError> {
    if in_file == 0 {
        return Err(LoadError::Empty);
    }
    let most = most_frames(facts, limits);
    let frames = usize::try_from(in_file).unwrap_or(usize::MAX).min(most);
    let is_cut = (frames as u64) < in_file;
    // What a FLAC file states is only checked when all of it is read.
    let is_known = !facts.is_claim || !is_cut;
    // A wavetable keeps its audio whole, as only the build of its levels cuts
    // it to frames: up to 1,048,576 samples, whatever its frame length. The cut
    // is said in frames of 1 sample here, and in the table's own frames once
    // its length is known ([`Kept::in_frames_of`]).
    if limits.wavetable {
        return Ok((
            frames,
            is_cut.then(|| Kept::Frames(frames as u64, is_known.then_some(in_file))),
        ));
    }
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

/// The frame length that a wavetable slot reads `frames` samples in, or
/// `None` for a slot that is not one. A chosen file takes the default for its
/// length, and a file a patch names the length it states, or the slot's own.
///
/// # Errors
///
/// [`LoadError::FrameLength`] for a stated length that cannot be read.
fn table_length(frames: usize, limits: &BufferSpec, stated: Stated) -> Result<Option<u32>, LoadError> {
    if !limits.wavetable {
        return Ok(None);
    }
    // One cycle has at least 2 samples, so a file of 1 is shorter than one
    // frame of any length, whatever it states.
    if frames < 2 {
        return Err(LoadError::ShorterThanFrame(2));
    }
    let length = match stated {
        Stated::Chosen => wavetable_default_length(frames),
        Stated::Named(length) => length.or(limits.frame_length).unwrap_or(WAVETABLE_FRAME),
    };
    match wavetable_length_problem(frames, length) {
        None => Ok(Some(length)),
        Some(_) => Err(LoadError::FrameLength {
            length,
            longer: frames < length as usize,
        }),
    }
}

/// The most frames that the room left in memory for originals can take. It errs high
/// by a frame, or for a slot of frames by up to one of those, so a file that fits is
/// never counted short and one that does not is never cut to fit.
fn frames_with_room(facts: &Facts, load: &Load<'_>) -> u64 {
    let channels = facts.channels.min(load.limits.channels).max(1) as u64;
    let memory = load.room.originals / (channels * size_of::<f32>() as u64);
    let frames = memory.saturating_add(1);
    // A slot keeps whole frames: past the room means a whole frame past it.
    // A wavetable keeps its audio whole, and its levels are counted with the
    // room, so this errs high for it.
    let frame_length = load.limits.frame_length.filter(|_| !load.limits.wavetable);
    frame_length.map_or(frames, |length| {
        let length = u64::from(length.max(1));
        frames.div_ceil(length).saturating_mul(length)
    })
}

/// Checks that the patch has room for this much audio.
fn check_room(
    frames: usize,
    channels: usize,
    table_length: Option<u32>,
    facts: &Facts,
    load: &Load<'_>,
) -> Result<(), LoadError> {
    let rate = facts.sample_rate as f32;
    let takes = PlaceAudio::of_kept(0, frames, channels, rate, table_length, &load.limits, load.sample_rate);
    let Amounts {
        originals, converted, ..
    } = load.room;
    let limit = if takes.original > originals {
        // A table's levels take most of it, so the words name them.
        if let Some(length) = table_length {
            let levels = kudelma_core::wavetable_level_samples(frames, length) as u64;
            let levels = levels * size_of::<f32>() as u64;
            return Err(LoadError::NoRoomForLevels { levels });
        }
        Limit::Memory
    } else if takes.converted > converted {
        Limit::Rate(load.sample_rate as u32)
    } else {
        return Ok(());
    };
    Err(LoadError::NoRoom(limit))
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

/// What to say when the audio of `module` has no room at `rate`.
pub fn silent_text(module: &str, rate: f32) -> String {
    format!(
        "Could not convert the audio of {} for {}: {}. It is silent until the rate is lower",
        name::quoted(module),
        rate_text(rate),
        Limit::Memory
    )
}

/// What to say when the audio of `module` could not be loaded, while the patch `is_opening`
/// or later.
pub fn missing_text(module: &str, file: &AudioFile, error: LoadError, is_opening: bool) -> String {
    if error == LoadError::Changed {
        let file = name::quoted(file.file.rsplit('/').next().unwrap_or_default());
        return match is_opening {
            true => format!("{file} changed while the patch was opening"),
            false => format!("{file} changed on the disk, so its audio was not loaded"),
        };
    }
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
        "{what} for {}: {}{reason}",
        name::quoted(module),
        name::quoted(&file.file)
    )
}

/// Loads all the audio that the patch in `controller` names, and waits for it:
/// for a tool with no window. `looks` has what was seen of its files, and
/// `is_silent` says which of its slots have no room at this rate. Returns what to
/// tell the user.
pub(crate) fn load_all(
    controller: &mut Controller,
    looks: &Looks,
    is_silent: &dyn Fn(ModuleId, usize) -> bool,
) -> Vec<String> {
    let mut texts = Vec::new();
    let mut loaded = Vec::new();
    let sample_rate = controller.config().sample_rate;
    let graph = controller.graph();
    let label = |id| {
        let node = graph.node(id);
        node.map_or("", |n| n.label.as_deref().unwrap_or(n.descriptor.name))
    };
    for mut pending in pending(graph) {
        // Each line names a module it is true of.
        let (silent, playing) = pending
            .targets
            .iter()
            .partition::<Vec<_>, _>(|&&(id, index)| is_silent(id, index));
        if let Some(&(id, _)) = silent.first() {
            texts.push(silent_text(label(id), sample_rate));
        }
        pending.targets = playing;
        let Some(&(first, _)) = pending.targets.first() else {
            continue;
        };
        let module = label(first);
        let load = Load {
            limits: pending.limits,
            sample_rate,
            room: Amounts::ALL,
            slices: pending.file.slices.clone(),
            stop: &|| false,
        };
        let seen = looks.of(&pending.file);
        // One that the slot would refuse takes no other along.
        let audio = guarded(&pending.file.file, || load_named(&pending.file, &seen, &load)).and_then(|audio| {
            let refused = audio.buffer.misfit(&pending.limits);
            refused.map_or(Ok(audio), |reason| Err(LoadError::Refused(reason)))
        });
        match audio {
            Ok(audio) => {
                for text in audio.changes.texts() {
                    texts.push(format!("{}: {text}", pending.file.file));
                }
                let value = SlotData::Buffer(audio.buffer);
                loaded.extend(pending.targets.iter().map(|&(id, index)| (id, index, value.clone())));
            }
            Err(error) => texts.push(missing_text(module, &pending.file, error, true)),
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
