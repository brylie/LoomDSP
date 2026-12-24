//! Audio in a patch's data slots (`docs/design/module-data.md`, Loading audio
//! into a slot).
//!
//! Reading and converting audio takes time, so it is done off the UI thread,
//! one job at a time: first audio that has to be converted for the engine's
//! sample rate, then what the patch names and does not hold, then the files the
//! player picked. [`App::pump_audio`] runs after every message. It puts in
//! what arrived and starts the next job, and does nothing while the patch
//! names nothing new.

use crate::{App, undo};
use kudelma_core::{
    AudioFile, Buffer, BufferSpec, Builtin, KudelmaError, Levels, ModuleDescriptor, ModuleId, Samples, SlotData,
    TableKey,
};
use kudelma_host_desktop::audio_file::{
    self, Amounts, Count, Limit, Limits, Load, LoadError, Loaded, Place, Seen, Sound, amount_text, rate_text, size_text,
};
use kudelma_host_desktop::audio_folder::{AudioStore, Tables, audio_limits};
use kudelma_patch::data::name;
use kudelma_patch::hierarchy::HeldEntry;
use kudelma_patch::{DataPlace, PatchBuffer, PatchData};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

/// A message about audio in data slots.
#[derive(Debug, Clone)]
pub(crate) enum Message {
    /// **Load audio file** for the slot `index` of `module`.
    Choose {
        /// The module.
        module: u32,
        /// Its data slot.
        index: usize,
    },
    /// A job is done.
    Arrived(Box<Arrived>),
    /// A choice in the Table list of wavetable slot `index` of `module`: the
    /// built-in table at `choice` (`docs/design/wavetables.md`, In the
    /// inspector).
    Table {
        /// The module.
        module: u32,
        /// Its data slot.
        index: usize,
        /// The place of the choice in the list.
        choice: usize,
    },
    /// A build has waited long enough to be said
    /// (`docs/design/wavetables.md`, Words). It does nothing itself: the
    /// words are said after every message.
    BuildDue,
    /// A choice in the Frame length list of wavetable slot `index` of
    /// `module` (`docs/design/wavetables.md`, Frame length).
    FrameLength {
        /// The module.
        module: u32,
        /// Its data slot.
        index: usize,
        /// The frame length chosen, in samples.
        length: u32,
    },
}

/// What an undo or a redo does not bring back, for lack of room.
pub(crate) struct LeftOut {
    /// True when other audio of the step does come back.
    some: bool,
    /// The limit that the first of it goes past.
    why: Limit,
}

impl LeftOut {
    /// What to say after the step's name.
    pub(crate) fn text(&self) -> String {
        let some = if self.some { "some of its" } else { "its" };
        format!("without {some} audio ({})", self.why)
    }
}

/// The result of one job.
#[derive(Debug, Clone)]
pub(crate) struct Arrived {
    /// The patch it was done for (`PatchSession::id`).
    session: u64,
    /// What was done.
    job: Job,
    /// The audio, or the levels of a table.
    result: Result<Done, LoadError>,
}

/// What a job made.
#[derive(Debug, Clone)]
enum Done {
    /// Audio, loaded or converted.
    Audio(Box<Loaded>),
    /// The levels of a wavetable (`docs/design/wavetables.md`, rule 13).
    Levels(Arc<Levels>),
}

impl Done {
    /// Of loaded audio.
    fn loaded(loaded: Loaded) -> Self {
        Self::Audio(Box::new(loaded))
    }

    /// The audio of a job that makes audio, borrowed.
    fn audio(result: &Result<Self, LoadError>) -> Result<&Loaded, LoadError> {
        match result {
            Ok(Self::Audio(loaded)) => Ok(loaded),
            Ok(Self::Levels(_)) => Err(LoadError::Failed),
            Err(error) => Err(*error),
        }
    }
}

/// Work done off the UI thread.
#[derive(Debug, Clone)]
enum Job {
    /// Audio in memory, for another sample rate of the engine.
    Convert {
        source: Weak<Samples>,
        limits: BufferSpec,
        rate: f32,
        /// The memory that the patch's audio needed when it began.
        memory: u64,
    },
    /// A file the patch names.
    Named {
        file: Arc<AudioFile>,
        limits: BufferSpec,
        /// The memory that the patch's audio needed when it began.
        memory: u64,
    },
    /// A file the player picked.
    Chosen(Chosen),
    /// The levels of a wavetable, built off the UI thread while the old table
    /// plays (`docs/design/wavetables.md`, rules 13 and 14).
    Levels(TableKey),
}

/// The audio, as the log names it.
impl std::fmt::Display for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Convert { rate, .. } => f.write_str(&converting(*rate)),
            Self::Named { file, .. } => f.write_str(&file.file),
            Self::Chosen(chosen) => f.write_str(&chosen.name()),
            Self::Levels(_) => f.write_str("the levels of a wavetable"),
        }
    }
}

/// A file the player picked for a slot.
#[derive(Debug, Clone)]
struct Chosen {
    path: PathBuf,
    module: ModuleId,
    index: usize,
    /// The module's type, since an ID can be given again.
    descriptor: &'static ModuleDescriptor,
}

impl Chosen {
    /// The file's name, as messages show it.
    fn name(&self) -> String {
        shown_name(&self.path)
    }

    /// Whether it is for this slot.
    fn is_for(&self, module: ModuleId, index: usize) -> bool {
        self.module == module && self.index == index
    }
}

/// Why audio of the patch could not be loaded or converted, and the memory that
/// the patch's audio needed then. Audio that the system had no memory for is tried
/// again once the patch needs less.
#[derive(Debug, Clone, Copy)]
struct Failure {
    error: LoadError,
    memory: u64,
}

impl Failure {
    /// True while trying again would fail again.
    fn holds(&self, memory: u64) -> bool {
        self.error != LoadError::Memory || memory >= self.memory
    }
}

/// Audio that is silent at the engine's rate. Holding the weak handle keeps its
/// identity from being given to other audio.
#[derive(Debug, Clone)]
enum Silent {
    File(PathBuf),
    Memory(Weak<Samples>),
}

impl Silent {
    /// Of a slot that holds `data`.
    fn of(data: &SlotData) -> Option<Self> {
        match data {
            SlotData::Buffer(buffer) => Some(Self::Memory(Arc::downgrade(buffer.source()))),
            SlotData::File(file) => Some(Self::File(file.base.as_deref()?.join(&file.file))),
            SlotData::Empty
            | SlotData::Curve(_)
            | SlotData::Pattern(_)
            | SlotData::Notes(_)
            | SlotData::Tuning(_)
            | SlotData::Builtin(_)
            | SlotData::Wavetable(_)
            | SlotData::Text(_) => None,
        }
    }

    /// Whether it is the same audio.
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::File(one), Self::File(other)) => one == other,
            (Self::Memory(one), Self::Memory(other)) => Weak::ptr_eq(one, other),
            _ => false,
        }
    }
}

/// Most notes the status line shows at once.
const MOST_NOTES: usize = 3;
/// The status line while a patch that was opened loads its audio.
const LOADING: &str = "Loading audio";
/// The status line once it has.
const LOADED: &str = "Audio loaded";

/// The audio work of one open patch.
#[derive(Debug, Default)]
pub(crate) struct Audio {
    /// Which files on disk hold the patch's audio.
    pub(crate) store: AudioStore,
    /// Set when the patch goes, so a job under way gives up.
    stop: Arc<AtomicBool>,
    /// The job under way.
    job: Option<Job>,
    /// Files the player picked, waiting for their turn.
    chosen: Vec<Chosen>,
    /// Whether the result of one of them was said while others wait: what
    /// comes next is said after it.
    in_a_row: bool,
    /// A result that cannot be put in yet.
    arrived: Option<Box<Arrived>>,
    /// The engine's count of drained commands when its queue had no room for
    /// [`Self::arrived`]. It goes again once that moved.
    pub(crate) queue_full_at: Option<u64>,
    /// Files that could not be loaded, for each kind of slot. They are tried
    /// again once the patch stopped naming them in between.
    failed: HashMap<Arc<AudioFile>, Vec<(BufferSpec, Failure)>>,
    /// Audio that could not be converted, with the rate. Holding the weak
    /// handle keeps its identity from being given to other audio.
    unconverted: Vec<(Weak<Samples>, u32, Failure)>,
    /// Whether the patch was just opened, and that its audio loads was not
    /// said yet.
    opening: bool,
    /// Whether all that the patch named when it opened was tried.
    opened: bool,
    /// What to say once everything the patch names was tried.
    notes: Vec<String>,
    /// Tables whose levels could not be built, with why. They keep playing
    /// what they played, and are not built again while the patch holds them.
    unbuilt: Vec<(TableKey, String)>,
    /// The builds the player waits on, to be said (`docs/design/wavetables.md`,
    /// Words).
    builds: Vec<levels::Build>,
    /// The state of the patch when the last look found nothing to do.
    seen: Option<(u64, u64, u64)>,
    /// The state of the undo history and the patch's audio when the history's
    /// audio was last looked at.
    limited: Option<(u64, u64, Option<String>)>,
    /// The slots whose audio has no room at the engine's rate.
    silent: HashSet<(ModuleId, usize)>,
    /// What was counted last.
    counted: Option<Counted>,
    /// What the amount line was counted for, and the bytes of the patch's audio
    /// files then (module-data.md, Limits).
    amount: Option<(AmountKey, u64)>,
    /// How often the audio was counted, for tests.
    #[cfg(test)]
    counts: usize,
    /// Audio that was said to be silent, with the rate.
    said_silent: Vec<(Silent, u32)>,
    /// How many bytes of audio only the undo history may hold. Always
    /// [`undo::AUDIO_LIMIT`], but tests make it small.
    undo_limit: usize,
}

/// The audio of the patch that this build plays.
#[derive(Debug, Default, PartialEq)]
struct Audible {
    places: Vec<Place>,
    /// The slots that have it, stack copies too.
    slots: Vec<(ModuleId, usize)>,
}

/// What the amount line depends on, each read without a walk of the patch: the
/// engine's generation, the graph's revision and data revision, what the store
/// learned of files, and the limits. A held part, a fade, or a library item changes
/// the graph too when it changes the patch's audio.
type AmountKey = (u64, u64, u64, u64, Limits);

/// Audio that was counted.
#[derive(Debug)]
struct Counted {
    audible: Audible,
    limits: Limits,
    count: Count,
}

impl Audio {
    /// Of a patch just opened, with the files `store` knows.
    pub(crate) fn new(store: AudioStore) -> Self {
        let mut audio = Self::default();
        audio.store = store;
        audio.opening = true;
        audio.undo_limit = undo::AUDIO_LIMIT;
        audio
    }

    /// Makes the job under way give up.
    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// True when nothing loads, waits, or failed, for tests.
    #[cfg(test)]
    pub(crate) fn is_idle(&self) -> bool {
        self.job.is_none()
            && self.chosen.is_empty()
            && self.arrived.is_none()
            && self.queue_full_at.is_none()
            && self.failed.is_empty()
    }

    /// True once [`Self::stop`] was called, for tests.
    #[cfg(test)]
    pub(crate) fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// The load the player started for this slot, from the pick until the
    /// audio is in.
    fn chosen_for(&self, module: ModuleId, index: usize) -> Option<&Chosen> {
        let running = self.job.iter().chain(self.arrived.iter().map(|arrived| &arrived.job));
        let running = running.filter_map(|job| match job {
            Job::Chosen(chosen) => Some(chosen),
            Job::Convert { .. } | Job::Named { .. } | Job::Levels(_) => None,
        });
        running.chain(&self.chosen).find(|chosen| chosen.is_for(module, index))
    }

    /// Why `file` could not be loaded for a slot with these limits.
    fn failure(&self, file: &AudioFile, limits: &BufferSpec) -> Option<Failure> {
        let failed = self.failed.get(file)?;
        failed.iter().find(|(l, _)| l == limits).map(|&(_, failure)| failure)
    }

    /// Forgets that `file` could not be loaded. False when it was not so.
    fn forget(&mut self, file: &AudioFile, limits: &BufferSpec) -> bool {
        let Some(failed) = self.failed.get_mut(file) else {
            return false;
        };
        let before = failed.len();
        failed.retain(|(l, _)| l != limits);
        failed.len() < before
    }

    /// Notes that `silent` is silent at `rate`. False when that was said before.
    fn note_silent(&mut self, silent: Silent, rate: f32) -> bool {
        let mut said = self.said_silent.iter();
        let is_new = !said.any(|(known, at)| *at == rate.to_bits() && known.is(&silent));
        if is_new {
            self.said_silent.push((silent, rate.to_bits()));
        }
        is_new
    }

    /// Why audio could not be converted for `rate`.
    fn conversion_failure(&self, source: &Arc<Samples>, rate: f32) -> Option<Failure> {
        let mut tried = self.unconverted.iter();
        tried
            .find(|(audio, at, _)| audio.as_ptr() == Arc::as_ptr(source) && *at == rate.to_bits())
            .map(|&(.., failure)| failure)
    }

    /// What an inspector row says of the slot `index` of `module`, and
    /// whether it is loading. The engine plays at `rate`.
    pub(crate) fn row(
        &self,
        module: ModuleId,
        index: usize,
        data: &SlotData,
        limits: &BufferSpec,
        rate: f32,
    ) -> (String, bool) {
        if let Some(chosen) = self.chosen_for(module, index) {
            return (format!("Loading {}", chosen.name()), true);
        }
        let is_silent = self.silent.contains(&(module, index));
        let with_silent = |text: String, is_silent| match is_silent {
            true => format!("{text}, silent at {}", rate_text(rate)),
            false => text,
        };
        match data {
            SlotData::Buffer(buffer) => {
                let failed = || self.conversion_failure(buffer.source(), rate).is_some();
                let is_silent = !buffer.plays_at(limits, rate) && (is_silent || failed());
                let source = buffer.source();
                let frame_length = frame_length_of(buffer.frame_length(), limits);
                let text = describe(source.frames(), source.sample_rate(), source.channels(), frame_length);
                (with_silent(text, is_silent), false)
            }
            SlotData::File(file) if is_silent && matches!(self.store.looks.of(file), Seen::Audio(_)) => {
                let Seen::Audio(facts) = self.store.looks.of(file) else {
                    unreachable!("just looked at")
                };
                let frames = usize::try_from(facts.frames).unwrap_or(usize::MAX);
                let frames = limits.kept_frames(frames, facts.rate as f32);
                let channels = usize::from(facts.channels).min(limits.channels);
                let frame_length = frame_length_of(file.frame_length, limits);
                let text = describe(frames, facts.rate as f32, channels, frame_length);
                (with_silent(text, true), false)
            }
            SlotData::File(file) => {
                // A row sits under its own label, so its name has no quotes.
                let name = file.file.rsplit('/').next().unwrap_or_default();
                let text = match self.failure(file, limits) {
                    Some(failure) if failure.error.does_not_fit() => format!("Not loaded: {name}"),
                    Some(failure) if failure.error.is_missing() => format!("Missing: {name}"),
                    Some(_) => format!("Could not read: {name}"),
                    None => "Loading".to_string(),
                };
                (text, false)
            }
            // A built-in table's words come with the Table list (wavetables.md, Words).
            SlotData::Empty
            | SlotData::Curve(_)
            | SlotData::Pattern(_)
            | SlotData::Notes(_)
            | SlotData::Tuning(_)
            | SlotData::Builtin(_)
            | SlotData::Wavetable(_)
            | SlotData::Text(_) => ("No audio".to_string(), false),
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A file's name, as messages show it.
fn shown_name(path: &Path) -> String {
    name::shown(&path.file_name().unwrap_or_default().to_string_lossy())
}

/// The frame length that audio stating `own` is counted in, in a slot with
/// `limits`: a wavetable's file states its own, which a new file takes from
/// the slot; another slot's audio is in the slot's frames.
fn frame_length_of(own: Option<u32>, limits: &BufferSpec) -> Option<u32> {
    if limits.wavetable {
        own.or(limits.frame_length)
    } else {
        limits.frame_length
    }
}

/// `1.20 s, stereo`, or for a slot of frames `256 frames, mono`.
fn describe(frames: usize, rate: f32, channels: usize, frame_length: Option<u32>) -> String {
    let length = match frame_length {
        Some(length) => match frames / length.max(1) as usize {
            1 => "1 frame".to_string(),
            frames => format!("{frames} frames"),
        },
        None => format!("{:.2} s", frames as f64 / f64::from(rate)),
    };
    let channels = if channels == 1 { "mono" } else { "stereo" };
    format!("{length}, {channels}")
}

/// The status line while audio is converted.
fn converting(rate: f32) -> String {
    format!("Converting audio for {}", rate_text(rate))
}

/// The notes as one text: the first few, and how many more there are.
fn join_notes(notes: &[String]) -> String {
    let shown = notes.len().min(MOST_NOTES);
    let mut text = notes[..shown].join("; ");
    if notes.len() > shown {
        text.push_str(&format!("; and {} more", notes.len() - shown));
    }
    text
}

/// The slots of `graph` that match `wanted`.
fn slots_where<'a>(
    graph: &'a kudelma_core::Graph,
    wanted: impl Fn(&SlotData, &BufferSpec) -> bool + 'a,
) -> impl Iterator<Item = (ModuleId, usize)> + 'a {
    graph.nodes().flat_map(move |(id, node)| {
        let slots = node.descriptor.data.iter().enumerate();
        let matching: Vec<_> = slots
            .filter(|(index, spec)| {
                let data = node.data(*index).zip(spec.buffer());
                data.is_some_and(|(data, limits)| wanted(data, limits))
            })
            .map(|(index, _)| (id, index))
            .collect();
        matching
    })
}

impl App {
    /// Gives a data slot another value, in every stack copy of the module too:
    /// they read one allocation. It is one undo step, or a part of the gesture
    /// that is open: a drag on a curve, or a run of steps, is one step.
    pub(crate) fn set_module_data(
        &mut self,
        module: ModuleId,
        index: usize,
        value: SlotData,
    ) -> Result<(), KudelmaError> {
        let copies = self.session.hierarchy.copies_of(module);
        let changes = std::iter::once(module)
            .chain(copies.iter().map(|&(id, _)| id))
            .map(|id| (id, index, value.clone()))
            .collect();
        let mut sent = Ok(());
        self.edit(|app| sent = app.session.controller.set_data_all(changes));
        if sent.is_ok() {
            // Any module's panel can show what the data says: a keys grid and
            // a Chord's Root list both follow the patch's tuning.
            self.refresh_values();
        }
        sent
    }

    /// Handles a message about audio in data slots.
    pub(crate) fn audio_data_message(&mut self, message: Message) {
        match message {
            Message::Choose { module, index } => self.choose_audio(ModuleId(module), index),
            Message::Table { module, index, choice } => self.choose_table(ModuleId(module), index, choice),
            Message::BuildDue => {}
            Message::FrameLength { module, index, length } => {
                self.choose_frame_length(ModuleId(module), index, length);
            }
            Message::Arrived(arrived) => {
                // New, Open, or a restore came first.
                if arrived.session == self.session.id {
                    self.session.audio.job = None;
                    self.session.audio.arrived = Some(arrived);
                }
            }
        }
    }

    /// **Load audio file**: asks which. A slot that is loading says so again.
    fn choose_audio(&mut self, module: ModuleId, index: usize) {
        let node = self.session.controller.graph().node(module);
        let Some(spec) = node.and_then(|node| node.descriptor.data.get(index)) else {
            return;
        };
        if spec.buffer().is_some_and(|limits| !limits.files) {
            // Before the dialog: the slot takes no file at all (module-data.md,
            // Built-in tables only).
            let text = format!(
                "{} {} plays built-in tables only, until audio files can state their rights. Choose one in its {} list.",
                self.module_name(module),
                name::quoted(spec.label),
                spec.label,
            );
            self.alerts.warn(text);
            return;
        }
        if let Some(chosen) = self.session.audio.chosen_for(module, index) {
            self.alerts
                .announce(format!("Loading {}", name::quoted(&chosen.name())));
            return;
        }
        if !self.control.is_empty() {
            self.alerts
                .warn("Load audio file opens a file dialog, which a script cannot answer.".to_string());
            return;
        }
        let folder = match self.run_files.audio_folder() {
            Some(folder) => Some(folder.to_path_buf()),
            None => self.dialog_folder(),
        };
        let waiting = crate::dialogs::Waiting::LoadAudio { module, index };
        self.ask_file(waiting, crate::files::audio_request(folder.as_deref()));
    }

    /// The answer to the Load audio file dialog.
    pub(crate) fn audio_chosen(&mut self, module: ModuleId, index: usize, path: PathBuf) {
        self.run_files.used_audio_folder_of(&path);
        let chosen = |descriptor| Chosen {
            path: path.clone(),
            module,
            index,
            descriptor,
        };
        match self.session.controller.graph().node(module) {
            Some(node) if index < node.descriptor.data.len() => {
                let chosen = chosen(node.descriptor);
                let text = format!("Loading {}", name::quoted(&chosen.name()));
                if self.session.audio.in_a_row {
                    self.alerts.announce_after(&text);
                } else {
                    self.alerts.announce(text);
                }
                self.session.audio.chosen.push(chosen);
            }
            _ => self.say_module_gone(&path),
        }
    }

    /// Says that a file was not loaded, because its module is gone.
    fn say_module_gone(&mut self, path: &Path) {
        let text = format!(
            "{} was not loaded: its module was deleted",
            name::quoted(&shown_name(path))
        );
        self.say_chosen(&text, true);
    }

    /// Says what became of a file the player picked. What was said of the one
    /// before stays in front, so a failure is not missed.
    fn say_chosen(&mut self, text: &str, warning: bool) {
        let audio = &mut self.session.audio;
        let in_a_row = std::mem::replace(&mut audio.in_a_row, !audio.chosen.is_empty());
        match (warning, in_a_row) {
            (true, true) => self.alerts.warn_after(text),
            (true, false) => self.alerts.warn(text),
            (false, true) => self.alerts.announce_after(text),
            (false, false) => self.alerts.announce(text),
        }
    }

    /// True when the audio that waits for room in the command queue can try
    /// again.
    pub(crate) fn audio_can_retry(&self) -> bool {
        let before = self.session.audio.queue_full_at;
        before.is_some_and(|before| before != self.command_drains())
    }

    /// Puts in the audio that arrived, starts the next job, and keeps the undo
    /// history's audio within its limit. Runs after every message.
    pub(crate) fn pump_audio(&mut self) {
        if self.quit {
            self.session.audio.stop();
            return;
        }
        self.next_audio();
        self.say_builds();
        self.keep_audio_amount();
        self.session.audio.store.encoded().tidy();
        self.limit_undo_audio(self.session.audio.undo_limit);
    }

    /// Puts in the audio that arrived, and starts the next job.
    fn next_audio(&mut self) {
        loop {
            if self.session.audio.arrived.is_some() {
                // An edit in progress keeps the patch to itself until it ends.
                if self.session.edits.gesture_open()
                    || (self.session.audio.queue_full_at.is_some() && !self.audio_can_retry())
                {
                    return;
                }
                self.put_in_audio();
            }
            if self.session.audio.job.is_none() && self.session.audio.arrived.is_none() {
                self.start_audio_job();
            }
            // Audio that plays elsewhere needs no work.
            if self.session.audio.arrived.is_none() || self.session.audio.queue_full_at.is_some() {
                return;
            }
        }
    }

    /// The audio of the patch, counted.
    pub(crate) fn audio_count(&self) -> Count {
        let controller = &self.session.controller;
        let rate = controller.config().sample_rate;
        let store = &self.session.audio.store;
        store.count(self.current_patch(), controller.registry(), rate)
    }

    /// The patch's audio files against their limit, as `3 MB of 10 MB`: in steps
    /// of 0.1 MB, rounded up, and the limit in whole MB. With the bytes of the files.
    /// As of the last message, or counted now before the first.
    pub(crate) fn audio_amount(&self) -> (u64, String) {
        let files = match &self.session.audio.amount {
            Some((_, files)) => *files,
            None => self.audio_files(&self.audible()),
        };
        let limit = self.session.audio.store.limits.files;
        (files, format!("{} of {}", amount_text(files), size_text(limit)))
    }

    /// Counts the bytes of the patch's audio files for the amount line, when what
    /// they depend on changed: the patch, or what the store learned of a file's size,
    /// as a save or an encoding learns it with no edit. Most messages change neither,
    /// and cost a comparison. It uses the last count when that is of the same audio,
    /// and counts with nothing else, so a job that runs leaves it current.
    fn keep_audio_amount(&mut self) {
        let key = self.amount_key();
        if self.session.audio.amount.as_ref().is_some_and(|(seen, _)| *seen == key) {
            return;
        }
        let files = self.audio_files(&self.audible());
        self.session.audio.amount = Some((key, files));
    }

    /// What the amount line depends on now.
    fn amount_key(&self) -> AmountKey {
        let controller = &self.session.controller;
        let store = &self.session.audio.store;
        (
            self.generation,
            controller.revision(),
            controller.data_revision(),
            store.learned(),
            store.limits,
        )
    }

    /// The bytes of the files of `audible`: from the last count when that is of the
    /// same audio, and counted otherwise.
    fn audio_files(&self, audible: &Audible) -> u64 {
        let limits = self.session.audio.store.limits;
        let known = self.session.audio.counted.as_ref();
        match known.filter(|known| known.audible == *audible && known.limits == limits) {
            Some(known) => known.count.amounts.files,
            None if audible.places.is_empty() => 0,
            None => Count::of(audible.places.clone(), &limits).amounts.files,
        }
    }

    /// The audio that this build plays, with its places as [`AudioStore::places`] has
    /// them, without writing the patch out.
    fn audible(&self) -> Audible {
        let session = &self.session;
        let (controller, store) = (&session.controller, &session.audio.store);
        let rate = controller.config().sample_rate;
        let mut places = Vec::new();
        let mut known = HashSet::new();
        let slots: Vec<_> = slots_where(controller.graph(), |data, _| Silent::of(data).is_some()).collect();
        // A part that fades out of its slot is held by now, and counts there.
        let leaving = session.hierarchy.fading_ids();
        for &(id, index) in slots.iter().filter(|(id, _)| !leaving.contains(id)) {
            let Some(node) = controller.graph().node(id) else {
                continue;
            };
            let spec = &node.descriptor.data[index];
            let entry = node.data(index).and_then(|data| PatchData::from_slot(data, spec));
            // Stack copies are no place of their own.
            let place = session.hierarchy.data_place(id, spec.name);
            if let Some((entry, place)) = entry.zip(place)
                && known.insert(place.clone())
            {
                places.extend(store.place(&place, &entry, spec.buffer(), rate));
            }
        }
        // The built-in tables, counted as a patch that opens counts them.
        let mut tables = Tables::default();
        for (_, node) in controller.graph().nodes() {
            for (index, spec) in node.descriptor.data.iter().enumerate() {
                if spec.buffer().is_some_and(|limits| limits.wavetable) {
                    tables.add(Builtin::Basic);
                    if let Some(SlotData::Builtin(table)) = node.data(index) {
                        tables.add(*table);
                    }
                }
            }
        }
        session.hierarchy.each_held_entry(&mut |at, entry| {
            let limits = audio_limits(controller.registry(), at.kind, &at.place.slot);
            tables.of_entry(entry, limits);
            if limits.is_some() {
                places.extend(store.place(&at.place, entry, limits, rate));
            }
        });
        places.extend(tables.places());
        Audible { places, slots }
    }

    /// Counts the memory that the audio of the patch needs, notes the slots that are
    /// silent at the engine's rate, and what to say of those that were not said. What
    /// did not change is not counted again.
    fn count_audio(&mut self) -> u64 {
        let audible = self.audible();
        let limits = self.session.audio.store.limits;
        let audio = &mut self.session.audio;
        if audible.places.is_empty() {
            audio.silent.clear();
            audio.said_silent.clear();
            audio.counted = None;
            return 0;
        }
        let known = audio.counted.as_ref();
        if let Some(known) = known.filter(|known| known.audible == audible && known.limits == limits) {
            return known.count.amounts.memory();
        }
        #[cfg(test)]
        {
            audio.counts += 1;
        }
        let count = Count::of(audible.places.clone(), &limits);
        self.note_silent_slots(&audible.slots, &count);
        let memory = count.amounts.memory();
        self.session.audio.counted = Some(Counted { audible, limits, count });
        memory
    }

    /// Notes which of `slots` are silent by this count, and what to say of those that
    /// were not said.
    fn note_silent_slots(&mut self, slots: &[(ModuleId, usize)], count: &Count) {
        let graph = self.session.controller.graph();
        let rate = self.session.controller.config().sample_rate;
        let silent = slots.iter().copied();
        let leaving = self.session.hierarchy.fading_ids();
        let before = &self.session.audio.silent;
        let silent: HashSet<_> = silent
            .filter(|&(id, index)| {
                // A part that fades out of its slot is no place, and stays as it was.
                if leaving.contains(&id) {
                    return before.contains(&(id, index));
                }
                let spec = graph.node(id).map(|node| &node.descriptor.data[index]);
                let place = spec.and_then(|spec| self.session.hierarchy.data_place(id, spec.name));
                place.is_some_and(|place| count.silent.contains(&place))
            })
            .collect();
        let sound = |&(id, index): &(ModuleId, usize)| Silent::of(graph.node(id)?.data(index)?);
        // One that left the patch is said again when it comes back.
        let here: Vec<Silent> = slots.iter().filter_map(sound).collect();
        let is_here = |silent: &Silent| here.iter().any(|known| known.is(silent));
        let audio = &mut self.session.audio;
        audio.said_silent.retain(|(silent, _)| is_here(silent));
        let mut new = Vec::new();
        for slot in &silent {
            if let Some(sound) = sound(slot)
                && audio.note_silent(sound, rate)
            {
                new.push(slot.0);
            }
        }
        audio.silent = silent;
        new.sort_unstable();
        for id in new {
            let text = audio_file::silent_text(&self.module_name(id), rate);
            self.session.audio.notes.push(text);
        }
    }

    /// Lets go of what was made of audio for a rate where it does not play: of a slot
    /// with no room, and of a held part at another rate. So no more is in memory than
    /// is counted. It changes no sound, and is no edit. False when the command queue
    /// has no room for it.
    fn let_go_of_converted(&mut self) -> bool {
        let Some(Counted { count, .. }) = &self.session.audio.counted else {
            return true;
        };
        let controller = &self.session.controller;
        let rate = controller.config().sample_rate;
        let graph = controller.graph();
        let silent = self.session.audio.silent.iter();
        let changes: Vec<_> = silent
            .filter_map(|&(id, index)| {
                let buffer = graph.node(id)?.data(index)?.buffer()?;
                let bare = buffer.is_converted().then(|| Arc::new(buffer.unconverted()))?;
                Some((id, index, SlotData::Buffer(bare)))
            })
            .collect();
        let goes = |at: &HeldEntry<'_>, entry: &PatchData| {
            let PatchData::Buffer(PatchBuffer { audio: Some(audio), .. }) = entry else {
                return false;
            };
            let limits = audio_limits(controller.registry(), at.kind, &at.place.slot);
            let plays = limits.is_some_and(|limits| audio.plays_at(limits, rate));
            audio.is_converted() && (!plays || count.silent.contains(&at.place))
        };
        let mut held = HashSet::new();
        self.session.hierarchy.each_held_entry(&mut |at, entry| {
            if goes(at, entry) {
                held.insert(at.id.clone());
            }
        });
        if !held.is_empty() {
            self.session.hierarchy.each_held_data(&mut |at, entry| {
                if let PatchData::Buffer(PatchBuffer { audio: Some(audio), .. }) = entry
                    && held.contains(&at.id)
                {
                    *audio = Arc::new(audio.unconverted());
                }
            });
        }
        if changes.is_empty() {
            return true;
        }
        let before = self.command_drains();
        match self.session.controller.set_data_all(changes) {
            Err(KudelmaError::QueueFull) => {
                self.session.audio.queue_full_at = Some(before);
                false
            }
            _ => true,
        }
    }

    /// Takes the audio that the patch has no room for out of a step that is
    /// about to be undone, or redone with `forward`. The rest comes back. The
    /// first audio that fits stays, and audio in several places comes back to
    /// all of them or to none. The step in the history keeps all of it, so
    /// going over it again brings back what there is room for then.
    ///
    /// A step usually goes back to a patch that was within the limits, but not
    /// when other audio could not come back, or came in meanwhile. Audio that has
    /// no room once it is converted comes back, and is silent at this rate.
    pub(crate) fn leave_out_audio(&self, step: &mut undo::Step, forward: bool) -> Result<Option<LeftOut>, LoadError> {
        if !step.has_audio() {
            return Ok(None);
        }
        let session = &self.session;
        let limits = session.audio.store.limits;
        let rate = session.controller.config().sample_rate;
        let here = session
            .audio
            .store
            .places(self.current_patch(), session.controller.registry(), rate);
        let now = Count::of(here.clone(), &limits).amounts;
        let overfills = |places: &[Place]| Count::of(places.to_vec(), &limits).amounts.past_more(&now, &limits);
        let mut brought: Vec<Arc<Buffer>> = Vec::new();
        let whole = self.places_after(step, forward, &mut |audio| {
            if !brought.iter().any(|known| known.same_source(audio)) {
                brought.push(Arc::clone(audio));
            }
        });
        if overfills(&whole).is_none() {
            return Ok(None);
        }
        let has = |place: &Place, audio: &Buffer| place.sound == Sound::Memory(audio.source_id());
        let how_often = |places: &[Place], audio: &Buffer| places.iter().filter(|place| has(place, audio)).count();
        brought.retain(|audio| how_often(&whole, audio) > how_often(&here, audio));
        let held = undo::held_places(&session.hierarchy);
        let mut bare = step.clone();
        for audio in &brought {
            bare.leave_out(audio, &held);
        }
        // What the step leaves without any of it, and then with each that fits.
        let mut then = self.places_after(&bare, forward, &mut |_| ());
        if let Some(why) = overfills(&then) {
            return Err(LoadError::NoRoom(why));
        }
        let all = brought.len();
        let mut out = Vec::new();
        for audio in brought {
            let back: Vec<Place> = whole.iter().filter(|place| has(place, &audio)).cloned().collect();
            let places: HashSet<&DataPlace> = back.iter().map(|place| &place.place).collect();
            // A slot that keeps what it has, when the audio is left out, has the
            // audio in its place then.
            let mut more = then.clone();
            more.retain(|place| !places.contains(&place.place));
            more.extend(back);
            match overfills(&more) {
                Some(why) => out.push((audio, why)),
                None => then = more,
            }
        }
        for (audio, _) in &out {
            step.leave_out(audio, &held);
        }
        if let Some(why) = overfills(&self.places_after(step, forward, &mut |_| ())) {
            return Err(LoadError::NoRoom(why));
        }
        Ok(out.first().map(|&(_, why)| LeftOut {
            some: out.len() < all,
            why,
        }))
    }

    /// The places with audio that a step leaves in the patch. Calls `visit` with the
    /// audio in memory of each.
    fn places_after(&self, step: &undo::Step, forward: bool, visit: &mut dyn FnMut(&Arc<Buffer>)) -> Vec<Place> {
        let session = &self.session;
        let controller = &session.controller;
        let rate = controller.config().sample_rate;
        let mut then = Vec::new();
        step.each_entry_after(
            forward,
            controller.graph(),
            &session.hierarchy,
            controller.registry(),
            &mut |place, entry, limits| {
                then.extend(session.audio.store.place(place, entry, limits, rate));
                if let PatchData::Buffer(buffer) = entry {
                    buffer.audio.iter().for_each(&mut *visit);
                }
            },
        );
        then
    }

    /// The hard limit that the patch would go past with the audio `added`,
    /// if there is one. What is added needs room for converted audio too, and takes
    /// none from audio that has room.
    pub(crate) fn added_audio_past(&self, added: Amounts) -> Option<Limit> {
        if added == Amounts::default() {
            return None;
        }
        let now = self.audio_count().amounts;
        let limits = self.session.audio.store.limits;
        let then = now.plus(added);
        then.past_more(&now, &limits).or_else(|| {
            let rate = self.session.controller.config().sample_rate;
            (then.converted > limits.converted && then.converted > now.converted).then_some(Limit::Rate(rate as u32))
        })
    }

    /// Keeps the audio that only the undo history holds within `limit` bytes,
    /// and says what Undo can no longer bring back.
    pub(crate) fn limit_undo_audio(&mut self, limit: usize) {
        let history = &self.session.edits.history;
        let copied = self.copied.audio.as_ref();
        let state = (
            history.changes(),
            self.session.controller.data_revision(),
            copied.map(|copied| copied.token().to_string()),
        );
        if self.session.audio.limited.as_ref() == Some(&state) {
            return;
        }
        self.session.audio.limited = Some(state);
        if !history.holds_audio() {
            return;
        }
        // Dropping what the last copy holds too frees no memory.
        let mut live = self.audio_in_patch();
        live.extend(copied.into_iter().flat_map(|copied| copied.buffers().cloned()));
        let store = &self.session.audio.store;
        let file_of = |buffer: &Buffer| store.file_of(buffer);
        let encoded = |buffer: &Buffer| store.encoded().size_of(buffer);
        let history = &mut self.session.edits.history;
        let texts = history.limit_audio(&live, limit, &encoded, &file_of);
        if !texts.is_empty() {
            self.alerts.warn_after(&texts.join(". "));
        }
    }

    /// Says that audio is converted for `rate`. A warning, such as that the
    /// output device was lost, stays before it.
    fn say_converting(&mut self, rate: f32) {
        let text = converting(rate);
        if self.alerts.status().ends_with(&text) {
            return;
        }
        if self.alerts.severity() == crate::alerts::Severity::Warning {
            self.alerts.announce_after(&text);
        } else {
            self.alerts.announce(text);
        }
    }

    /// All the audio the patch holds.
    fn audio_in_patch(&self) -> Vec<Arc<Buffer>> {
        let graph = self.session.controller.graph();
        let mut audio: Vec<Arc<Buffer>> = graph
            .nodes()
            .flat_map(|(_, node)| (0..node.descriptor.data.len()).filter_map(|index| node.data(index)?.buffer()))
            .map(Arc::clone)
            .collect();
        self.session.hierarchy.clone().each_held_data(&mut |_, entry| {
            if let PatchData::Buffer(held) = entry {
                audio.extend(held.audio.clone());
            }
        });
        audio
    }

    /// Puts in the audio that arrived. It stays when the command queue has no
    /// room for it.
    fn put_in_audio(&mut self) {
        let Some(arrived) = self.session.audio.arrived.take() else {
            return;
        };
        self.session.audio.queue_full_at = None;
        let before = self.command_drains();
        let audio = Done::audio(&arrived.result);
        let done = match (&arrived.job, audio) {
            (_, Err(LoadError::Stopped)) => Ok(()),
            (Job::Levels(key), _) => self.levels_arrived(key, &arrived.result),
            (
                Job::Convert {
                    source,
                    limits,
                    rate,
                    memory,
                },
                result,
            ) => self.converted(source, limits, *rate, *memory, result),
            (Job::Named { file, limits, memory }, result) => self.named_arrived(file, limits, *memory, result),
            (Job::Chosen(chosen), result) => self.chosen_arrived(chosen, result),
        };
        match done {
            Ok(()) => {}
            Err(KudelmaError::QueueFull) => {
                self.session.audio.queue_full_at = Some(before);
                self.session.audio.arrived = Some(arrived);
            }
            Err(error) => self.alerts.warn(error.to_string()),
        }
    }

    /// Audio converted for the engine's rate: every slot that plays it gets
    /// it. No edit, so no undo step and no unsaved mark.
    fn converted(
        &mut self,
        source: &Weak<Samples>,
        limits: &BufferSpec,
        rate: f32,
        memory: u64,
        result: Result<&Loaded, LoadError>,
    ) -> Result<(), KudelmaError> {
        if rate != self.session.controller.config().sample_rate {
            // The engine's rate changed again meanwhile.
            return Ok(());
        }
        self.count_audio();
        let graph = self.session.controller.graph();
        let waiting: Vec<_> = slots_where(graph, |data, slot| {
            slot == limits
                && data
                    .buffer()
                    .is_some_and(|b| Arc::as_ptr(b.source()) == source.as_ptr() && !b.plays_at(slot, rate))
        })
        .filter(|slot| !self.session.audio.silent.contains(slot))
        .collect();
        let Some(&(module, _)) = waiting.first() else {
            return Ok(());
        };
        let tried =
            |(audio, at, _): &(Weak<Samples>, u32, Failure)| audio.as_ptr() == source.as_ptr() && *at == rate.to_bits();
        let error: LoadError = match result {
            Ok(loaded) => {
                let changes = waiting
                    .into_iter()
                    .map(|(id, index)| {
                        let held = graph.node(id).and_then(|n| n.data(index)).and_then(SlotData::buffer);
                        let slices = held.map(|b| b.source_slices().to_vec()).unwrap_or_default();
                        let buffer = match loaded.buffer.source_slices() == slices {
                            true => Arc::clone(&loaded.buffer),
                            false => Arc::new(loaded.buffer.with_slices(slices)),
                        };
                        (id, index, SlotData::Buffer(buffer))
                    })
                    .collect();
                match self.session.controller.set_data_all(changes) {
                    Ok(()) => {
                        self.session.audio.unconverted.retain(|entry| !tried(entry));
                        return Ok(());
                    }
                    Err(KudelmaError::QueueFull) => return Err(KudelmaError::QueueFull),
                    Err(error) => error.into(),
                }
            }
            Err(error) => error,
        };
        let module = self.module_name(module);
        let failure = Failure { error, memory };
        let audio = &mut self.session.audio;
        // One that failed before was said then.
        if let Some(at) = audio.unconverted.iter().position(tried) {
            audio.unconverted[at].2 = failure;
        } else {
            let text = format!(
                "Could not convert the audio of {} for {}: {error}",
                name::quoted(&module),
                rate_text(rate)
            );
            audio.notes.push(text);
            audio.unconverted.push((Weak::clone(source), rate.to_bits(), failure));
        }
        Ok(())
    }

    /// A file the patch names: every slot that names it gets the audio. No
    /// edit, so no undo step and no unsaved mark.
    fn named_arrived(
        &mut self,
        file: &Arc<AudioFile>,
        limits: &BufferSpec,
        memory: u64,
        result: Result<&Loaded, LoadError>,
    ) -> Result<(), KudelmaError> {
        self.count_audio();
        let graph = self.session.controller.graph();
        let targets: Vec<_> = slots_where(graph, |data, slot| {
            slot == limits && data.file().is_some_and(|f| f == file)
        })
        .filter(|slot| !self.session.audio.silent.contains(slot))
        .collect();
        let Some(&(module, _)) = targets.first() else {
            return Ok(());
        };
        let was = self.current_patch();
        let mut loaded = result;
        if let Ok(audio) = loaded {
            let value = SlotData::Buffer(Arc::clone(&audio.buffer));
            let changes = targets.iter().map(|&(id, index)| (id, index, value.clone()));
            match self.session.controller.set_data_all(changes.collect()) {
                Ok(()) => {}
                Err(KudelmaError::QueueFull) => return Err(KudelmaError::QueueFull),
                Err(error) => loaded = Err(error.into()),
            }
        }
        match loaded {
            Ok(loaded) => {
                let audio = &mut self.session.audio;
                audio.forget(file, limits);
                audio
                    .store
                    .loaded(&loaded.buffer, &loaded.path, loaded.stamp, loaded.digest);
                for &(id, index) in &targets {
                    let node = self.session.controller.graph().node(id);
                    let slot = node.map(|node| node.descriptor.data[index].name);
                    let place = slot.and_then(|slot| self.session.hierarchy.data_place(id, slot));
                    if let Some(place) = place {
                        audio.store.at_place(place, &loaded.buffer, &loaded.path);
                    }
                }
                for text in loaded.changes.texts() {
                    audio.notes.push(format!("{}: {text}", name::quoted(&file.file)));
                }
                // The patch is the one on disk as much as before.
                let now = self.current_patch();
                self.session.document.audio_loaded(&was, now);
            }
            Err(error) => {
                let module = self.module_name(module);
                let audio = &mut self.session.audio;
                // One that failed before was said then.
                if !audio.forget(file, limits) {
                    let text = audio_file::missing_text(&module, file, error, !audio.opened);
                    audio.notes.push(text);
                }
                let failed = audio.failed.entry(Arc::clone(file)).or_default();
                failed.push((*limits, Failure { error, memory }));
            }
        }
        // The patch did not change, but there may be more to load.
        self.session.audio.seen = None;
        Ok(())
    }

    /// A file the player picked: an edit, as one undo step.
    fn chosen_arrived(&mut self, chosen: &Chosen, result: Result<&Loaded, LoadError>) -> Result<(), KudelmaError> {
        let node = self.session.controller.graph().node(chosen.module);
        if !node.is_some_and(|node| std::ptr::eq(node.descriptor, chosen.descriptor)) {
            self.say_module_gone(&chosen.path);
            return Ok(());
        }
        let file = chosen.name();
        let fits = |loaded| self.fits_now(loaded, chosen);
        let checked = result
            .map_err(|error| (error, None))
            .and_then(|loaded| fits(loaded).map_err(|error| (error, Some(loaded))));
        let loaded = match checked {
            Ok(loaded) => loaded,
            Err((error, loaded)) => {
                // A table's levels are what memory refuses, so the words name
                // them (wavetables.md, Words).
                let spec = &chosen.descriptor.data[chosen.index];
                let why = match (loaded, spec.buffer(), error) {
                    (Some(loaded), Some(limits), LoadError::NoRoom(Limit::Memory)) if limits.wavetable => {
                        LoadError::NoRoomForLevels {
                            levels: table::levels_bytes(&loaded.buffer, limits),
                        }
                    }
                    (.., error) => error,
                };
                self.say_chosen(&format!("Could not load {}: {why}", name::quoted(&file)), true);
                return Ok(());
            }
        };
        let module = self.module_name(chosen.module);
        self.session.step_name = Some(format!("load audio file into {module}"));
        let value = SlotData::Buffer(Arc::clone(&loaded.buffer));
        self.set_module_data(chosen.module, chosen.index, value)?;
        if let Some(bytes) = &loaded.encoded {
            let encoded = self.session.audio.store.encoded();
            encoded.put(loaded.buffer.source(), Arc::clone(bytes));
        }
        let spec = &chosen.descriptor.data[chosen.index];
        let Some(limits) = spec.buffer() else {
            return Ok(());
        };
        if limits.wavetable {
            let text = table::loaded_words(&name::quoted(&file), spec.label, loaded, limits);
            let warning = !loaded.changes.texts().is_empty();
            // Said once its levels play: until then the status bar says
            // Loading (wavetables.md, Words).
            self.wait_for_build(chosen.module, chosen.index, Some((text, warning)));
            return Ok(());
        }
        let mut parts = Vec::new();
        if loaded.changes.kept.is_none() {
            let source = loaded.buffer.source();
            parts.push(describe(
                source.frames(),
                source.sample_rate(),
                source.channels(),
                frame_length_of(loaded.buffer.frame_length(), limits),
            ));
        }
        let changed = loaded.changes.texts();
        let is_changed = !changed.is_empty();
        parts.extend(changed);
        // Nothing a player hears, so it is no warning.
        if loaded.changes.to_24_bits {
            parts.push("kept as 24 bits".to_string());
        }
        let (file, module) = (name::quoted(&file), name::quoted(&module));
        let text = format!("Loaded {file} into {module}: {}", parts.join(", "));
        self.say_chosen(&text, is_changed);
        Ok(())
    }

    /// Audio that the player chose, if the patch has room for it with the audio
    /// encoded as it will be saved: an undo may have filled the patch since the load
    /// began. It takes no room from audio that has room.
    fn fits_now<'a>(&self, loaded: &'a Loaded, chosen: &Chosen) -> Result<&'a Loaded, LoadError> {
        let session = &self.session;
        let spec = &chosen.descriptor.data[chosen.index];
        let place = session.hierarchy.data_place(chosen.module, spec.name);
        let (Some(place), Some(limits)) = (place, spec.buffer()) else {
            return Ok(loaded);
        };
        let rate = session.controller.config().sample_rate;
        let store = &session.audio.store;
        let mut places = store.places(self.current_patch(), session.controller.registry(), rate);
        let now = Count::of(places.clone(), &store.limits);
        places.retain(|other| other.place != place);
        let beside = Count::of(places.clone(), &store.limits).amounts.files;
        let mut added = store.place_of(&place, &loaded.buffer, limits, spec.saved, rate);
        if spec.saved
            && let Some(encoded) = &loaded.encoded
        {
            added.audio.file = encoded.len() as u64;
        }
        let encoded = added.audio.file;
        places.push(added);
        let then = Count::of(places, &store.limits);
        match then.amounts.past_more(&now.amounts, &store.limits) {
            // The room is counted as the limit is: the files of every other place.
            Some(Limit::Files) => {
                let room = store.limits.files.saturating_sub(beside);
                return Err(LoadError::TooLarge {
                    encoded: Some(encoded),
                    room,
                });
            }
            Some(limit) => return Err(LoadError::NoRoom(limit)),
            None => {}
        }
        let silences = |silent: &DataPlace| *silent == place || !now.silent.contains(silent);
        if then.silent.iter().any(silences) {
            return Err(LoadError::NoRoom(Limit::Rate(rate as u32)));
        }
        Ok(loaded)
    }

    /// A module's name, as the player reads it.
    fn module_name(&self, module: ModuleId) -> String {
        let name = crate::modulation::Names::new(self.session.controller.graph(), &self.session.hierarchy);
        name.module(module)
    }

    /// Starts the next job, if there is one.
    fn start_audio_job(&mut self) {
        let controller = &self.session.controller;
        let state = (self.generation, controller.revision(), controller.data_revision());
        if self.session.audio.seen != Some(state) {
            let memory = self.count_audio();
            self.session.audio.queue_full_at = None;
            if !self.let_go_of_converted() {
                return;
            }
            if self.start_convert(memory) || self.start_named(memory) || self.start_levels() {
                return;
            }
            self.session.audio.seen = Some(state);
            self.audio_is_in();
        }
        if !self.session.audio.chosen.is_empty() {
            let chosen = self.session.audio.chosen.remove(0);
            self.start_chosen(chosen);
        }
    }

    /// Everything the patch names was tried: says what is missing, and that
    /// audio was converted.
    fn audio_is_in(&mut self) {
        let rate = self.session.controller.config().sample_rate;
        // A table this version does not know is said once, as the patch opens.
        if self.session.audio.opening {
            let unknown = self.unknown_table_notes();
            self.session.audio.notes.extend(unknown);
        }
        let audio = &mut self.session.audio;
        audio.opening = false;
        let notes = std::mem::take(&mut audio.notes);
        let converted = format!("Converted audio for {}", rate_text(rate));
        for (progress, done) in [(converting(rate), converted.as_str()), (LOADING.to_string(), LOADED)] {
            let done = if notes.is_empty() { done } else { "" };
            self.alerts.replace_end(&progress, done);
        }
        if !notes.is_empty() {
            self.alerts.warn_after(&join_notes(&notes));
        }
    }

    /// Starts converting audio the engine cannot play at its rate.
    /// `memory` is what the patch's audio needs.
    fn start_convert(&mut self, memory: u64) -> bool {
        let rate = self.session.controller.config().sample_rate;
        let graph = self.session.controller.graph();
        let waiting = self.session.controller.audio_to_convert();
        if waiting.is_empty() {
            return false;
        }
        let audio = &self.session.audio;
        let next = waiting.into_iter().find_map(|(id, index, limits)| {
            let buffer = graph.node(id)?.data(index)?.buffer()?;
            let failure = audio.conversion_failure(buffer.source(), rate);
            let blocked = audio.silent.contains(&(id, index)) || failure.is_some_and(|failure| failure.holds(memory));
            (!blocked).then(|| (Arc::clone(buffer), limits))
        });
        let Some((buffer, limits)) = next else {
            return false;
        };
        let source = Arc::clone(buffer.source());
        let job = Job::Convert {
            source: Arc::downgrade(&source),
            limits,
            rate,
            memory,
        };
        let made = |buffer| Loaded {
            buffer,
            path: PathBuf::new(),
            stamp: None,
            changes: audio_file::Changes::default(),
            encoded: None,
            digest: None,
        };
        // Another slot may play it.
        let playing = slots_where(graph, |data, slot| {
            let playing = data.buffer().filter(|playing| playing.same_source(&buffer));
            *slot == limits && playing.is_some_and(|playing| playing.plays_at(slot, rate))
        })
        .next();
        let playing = playing.and_then(|(id, index)| graph.node(id)?.data(index)?.buffer());
        if let Some(playing) = playing.map(Arc::clone) {
            self.session.audio.arrived = Some(Box::new(Arrived {
                session: self.session.id,
                job,
                result: Ok(Done::loaded(made(playing))),
            }));
            return true;
        }
        self.say_converting(rate);
        self.start_job(job, move |stop| {
            let buffer = Buffer::convert(source, &limits, rate, stop)?;
            Ok(Done::loaded(made(Arc::new(buffer))))
        });
        true
    }

    /// Starts loading a file the patch names.
    /// `memory` is what the patch's audio needs.
    fn start_named(&mut self, memory: u64) -> bool {
        let mut pending = audio_file::pending(self.session.controller.graph());
        let mut named: HashMap<_, Vec<_>> = HashMap::new();
        for next in &pending {
            named.entry(&next.file).or_default().push(next.limits);
        }
        let audio = &mut self.session.audio;
        audio.failed.retain(|file, failed| {
            let named = named.get(file);
            failed.retain(|(limits, _)| named.is_some_and(|named| named.contains(limits)));
            !failed.is_empty()
        });
        for next in &mut pending {
            next.targets.retain(|slot| !audio.silent.contains(slot));
        }
        pending.retain(|next| !next.targets.is_empty());
        let next = pending.into_iter().find(|next| {
            let failure = audio.failure(&next.file, &next.limits);
            !failure.is_some_and(|failure| failure.holds(memory))
        });
        let Some(next) = next else {
            audio.opened = true;
            return false;
        };
        if std::mem::take(&mut audio.opening) {
            self.alerts.announce_after(LOADING);
        }
        let job = Job::Named {
            file: Arc::clone(&next.file),
            limits: next.limits,
            memory,
        };
        let seen = audio.store.looks.of(&next.file);
        let rate = self.session.controller.config().sample_rate;
        self.start_job(job, move |stop| {
            let load = Load {
                limits: next.limits,
                sample_rate: rate,
                // It is counted already.
                room: Amounts::ALL,
                slices: next.file.slices.clone(),
                stop,
            };
            audio_file::load_named(&next.file, &seen, &load).map(Done::loaded)
        });
        true
    }

    /// Starts loading a file the player picked.
    fn start_chosen(&mut self, chosen: Chosen) {
        let node = self.session.controller.graph().node(chosen.module);
        if !node.is_some_and(|node| std::ptr::eq(node.descriptor, chosen.descriptor)) {
            self.say_module_gone(&chosen.path);
            return;
        }
        let Some(&limits) = chosen.descriptor.data[chosen.index].buffer() else {
            return;
        };
        // What the slot holds now goes, so its room does not count.
        let slot = chosen.descriptor.data[chosen.index].name;
        let place = self.session.hierarchy.data_place(chosen.module, slot);
        let store = &self.session.audio.store;
        let rate = self.session.controller.config().sample_rate;
        let mut places = store.places(self.current_patch(), self.session.controller.registry(), rate);
        // What is silent now stays silent, so it takes no room from the new audio.
        let silent = Count::of(places.clone(), &store.limits).silent;
        places.retain(|other| Some(&other.place) != place.as_ref());
        for other in places.iter_mut().filter(|other| silent.contains(&other.place)) {
            other.audio.converted = 0;
        }
        let room = store.limits.room_beside(&Count::of(places, &store.limits).amounts);
        let path = chosen.path.clone();
        self.start_job(Job::Chosen(chosen), move |stop| {
            let load = Load {
                limits,
                sample_rate: rate,
                room,
                slices: Vec::new(),
                stop,
            };
            audio_file::load_chosen(&path, &load).map(Done::loaded)
        });
    }

    /// Runs `work` off the UI thread as the patch's job. `work` asks the
    /// function it gets now and then whether to give up. A panic in it is a
    /// failed job: with no result, no later job would ever start.
    fn start_job(
        &mut self,
        job: Job,
        work: impl FnOnce(&dyn Fn() -> bool) -> Result<Done, LoadError> + Send + 'static,
    ) {
        self.session.audio.job = Some(job.clone());
        let session = self.session.id;
        let stop = Arc::clone(&self.session.audio.stop);
        self.effect(kudelma_ui::Effects::work(move || {
            let what = job.to_string();
            let result = audio_file::guarded(&what, || work(&|| stop.load(Ordering::Relaxed)));
            crate::Message::AudioData(Message::Arrived(Box::new(Arrived { session, job, result })))
        }));
    }
}

/// Loads all the audio the patch names and waits for it, for a run with no
/// window to load it in.
pub(crate) fn load_now(loaded: &mut crate::Loaded) {
    let texts = loaded.audio_store.load_all(&mut loaded.controller, &loaded.hierarchy);
    for text in texts {
        crate::terminal::line(&text);
    }
    // A run with no window builds every table's levels before it plays
    // (`docs/design/wavetables.md`, rule 15). The queue is empty before the
    // engine runs.
    if let Err(error) = loaded.controller.build_levels_now() {
        crate::terminal::line(&error.to_string());
    }
}

mod levels;
mod table;
mod tables_added;
pub(crate) use table::TableRow;
#[cfg(test)]
pub(crate) mod tests;
