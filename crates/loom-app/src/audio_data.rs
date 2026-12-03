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
use loom_core::{AudioFile, Buffer, BufferSpec, LoomError, ModuleDescriptor, ModuleId, Samples, SlotData};
use loom_host_desktop::audio_file::{self, Load, LoadError, Loaded, Places, Room};
use loom_host_desktop::audio_folder::AudioStore;
use loom_patch::data::name;
use loom_patch::{Patch, PatchBuffer, PatchData};
use std::collections::{BTreeMap, HashMap};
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
}

/// What an undo or a redo does not bring back, for lack of room.
pub(crate) struct LeftOut {
    /// True when other audio of the step does come back.
    some: bool,
    /// The limit that has no room for the first of it that is in no file.
    lost: Option<LoadError>,
}

impl LeftOut {
    /// What to say after the step's name. Audio that a file holds loads again,
    /// and says itself that it does not fit.
    pub(crate) fn text(&self) -> Option<String> {
        let some = if self.some { "some of its" } else { "its" };
        self.lost.map(|why| format!("without {some} audio ({why})"))
    }
}

/// The result of one job.
#[derive(Debug, Clone)]
pub(crate) struct Arrived {
    /// The patch it was done for (`PatchSession::id`).
    session: u64,
    /// What was done.
    job: Job,
    /// The audio.
    result: Result<Loaded, LoadError>,
}

/// Work done off the UI thread.
#[derive(Debug, Clone)]
enum Job {
    /// Audio in memory, for another sample rate of the engine.
    Convert {
        source: Weak<Samples>,
        limits: BufferSpec,
        rate: f32,
        /// The room in the patch when it began.
        room: Room,
    },
    /// A file the patch names.
    Named {
        file: Arc<AudioFile>,
        limits: BufferSpec,
        /// The room in the patch when it began.
        room: Room,
    },
    /// A file the player picked.
    Chosen(Chosen),
}

/// The audio, as the log names it.
impl std::fmt::Display for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Convert { rate, .. } => f.write_str(&converting(*rate)),
            Self::Named { file, .. } => f.write_str(&file.file),
            Self::Chosen(chosen) => f.write_str(&chosen.name()),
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

/// Why audio of the patch is silent, and the room there was when it was last
/// tried. Audio that had no room is tried again once there is more.
#[derive(Debug, Clone, Copy)]
struct Failure {
    error: LoadError,
    room: Room,
}

impl Failure {
    /// True while trying again would fail again.
    fn holds(&self, room: &Room) -> bool {
        !room.has_more(&self.room, self.error)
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
    /// What to say once everything the patch names was tried.
    notes: Vec<String>,
    /// The state of the patch when the last look found nothing to do.
    seen: Option<(u64, u64, u64)>,
    /// The state of the undo history and the patch's audio when the history's
    /// audio was last looked at.
    limited: Option<(u64, u64, Option<String>)>,
    /// How much audio the patch may hold. Always all of it, but tests make it
    /// small, so they need not fill half an hour.
    most: Room,
    /// How many bytes of audio only the undo history may hold. Always
    /// [`undo::AUDIO_LIMIT`], but tests make it small.
    undo_limit: usize,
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
            Job::Convert { .. } | Job::Named { .. } => None,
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
        match data {
            SlotData::Buffer(buffer) => {
                let silent = !buffer.plays_at(limits, rate) && self.conversion_failure(buffer.source(), rate).is_some();
                let silent = if silent {
                    format!(", silent at {}", rate_text(rate))
                } else {
                    String::new()
                };
                (format!("{}{silent}", describe(buffer, limits)), false)
            }
            SlotData::File(file) => {
                let name = file.file.rsplit('/').next().unwrap_or_default();
                let text = match self.failure(file, limits) {
                    Some(failure) if failure.error.does_not_fit() => format!("Not loaded: {name}"),
                    Some(failure) if failure.error.is_missing() => format!("Missing: {name}"),
                    Some(_) => format!("Could not read: {name}"),
                    None => "Loading".to_string(),
                };
                (text, false)
            }
            SlotData::Empty | SlotData::Curve(_) | SlotData::Pattern(_) | SlotData::Notes(_) => {
                ("No audio".to_string(), false)
            }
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

/// `1.20 s, stereo`, or for a slot of frames `256 frames, mono`.
fn describe(buffer: &Buffer, limits: &BufferSpec) -> String {
    let source = buffer.source();
    let length = match limits.frame_length {
        Some(length) => match source.frames() / length.max(1) as usize {
            1 => "1 frame".to_string(),
            frames => format!("{frames} frames"),
        },
        None => format!("{:.2} s", source.seconds()),
    };
    let channels = if source.channels() == 1 { "mono" } else { "stereo" };
    format!("{length}, {channels}")
}

/// `44.1 kHz`.
fn rate_text(rate: f32) -> String {
    let khz = (rate / 100.0).round() / 10.0;
    format!("{khz} kHz")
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
    graph: &'a loom_core::Graph,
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
    pub(crate) fn set_module_data(&mut self, module: ModuleId, index: usize, value: SlotData) -> Result<(), LoomError> {
        let copies = self.session.hierarchy.copies_of(module);
        let changes = std::iter::once(module)
            .chain(copies.iter().map(|&(id, _)| id))
            .map(|id| (id, index, value.clone()))
            .collect();
        let mut sent = Ok(());
        self.edit(|app| sent = app.session.controller.set_data_all(changes));
        sent
    }

    /// Handles a message about audio in data slots.
    pub(crate) fn audio_data_message(&mut self, message: Message) {
        match message {
            Message::Choose { module, index } => self.choose_audio(ModuleId(module), index),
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
        let has_slot = node.is_some_and(|node| index < node.descriptor.data.len());
        if !has_slot {
            return;
        }
        if let Some(chosen) = self.session.audio.chosen_for(module, index) {
            self.alerts.announce(format!("Loading {}", chosen.name()));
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
                let text = format!("Loading {}", chosen.name());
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
        let text = format!("{} was not loaded: its module was deleted", shown_name(path));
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
        self.session.audio.store.encoded().tidy();
        self.limit_undo_audio(self.session.audio.undo_limit);
    }

    /// Puts in the audio that arrived, and starts the next job.
    fn next_audio(&mut self) {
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
    }

    /// Takes the audio that the patch has no room for out of a step that is
    /// about to be undone, or redone with `forward`. The rest comes back. The
    /// first audio that fits stays, and audio in several places comes back to
    /// all of them or to none. The step in the history keeps all of it, so
    /// going over it again brings back what there is room for then.
    ///
    /// A step usually goes back to a patch that was within the limits, but not
    /// when other audio could not come back, or came in meanwhile.
    pub(crate) fn leave_out_audio(&self, step: &mut undo::Step, forward: bool) -> Result<Option<LeftOut>, LoadError> {
        if !step.holds_audio() {
            return Ok(None);
        }
        let session = &self.session;
        let most = session.audio.most;
        let now = Usage::of(self.current_patch());
        let mut brought: Vec<Arc<Buffer>> = Vec::new();
        let whole = self.usage_after(step, forward, &mut |audio| {
            if !brought.iter().any(|known| known.same_source(audio)) {
                brought.push(Arc::clone(audio));
            }
        });
        if whole.overfills(&now, most).is_none() {
            return Ok(None);
        }
        brought.retain(|audio| whole.places(audio) > now.places(audio));
        let held = undo::held_places(&session.hierarchy);
        let file_of = |audio: &Buffer| session.audio.store.file_of(audio);
        let mut bare = step.clone();
        for audio in &brought {
            bare.leave_out(audio, file_of(audio).as_ref(), &held);
        }
        // What the step leaves without any of it, and then with each that fits.
        let mut then = self.usage_after(&bare, forward, &mut |_| ());
        if let Some(why) = then.overfills(&now, most) {
            return Err(why);
        }
        let all = brought.len();
        let mut out = Vec::new();
        for audio in brought {
            let mut more = then.clone();
            more.add_as_in(&whole, &audio);
            match more.overfills(&now, most) {
                Some(why) => out.push((audio, why)),
                None => then = more,
            }
        }
        let mut lost = None;
        for (audio, why) in &out {
            let file = file_of(audio);
            step.leave_out(audio, file.as_ref(), &held);
            if file.is_none() {
                lost.get_or_insert(*why);
            }
        }
        // A slot that keeps what it has, in place of audio that is left out,
        // is not in the sum.
        if let Some(why) = self.usage_after(step, forward, &mut |_| ()).overfills(&now, most) {
            return Err(why);
        }
        Ok(Some(LeftOut {
            some: out.len() < all,
            lost,
        }))
    }

    /// The audio that a step leaves in the patch. Calls `visit` with that of
    /// each place.
    fn usage_after(&self, step: &undo::Step, forward: bool, visit: &mut dyn FnMut(&Arc<Buffer>)) -> Usage {
        let session = &self.session;
        let mut then = Usage::default();
        step.each_audio_after(forward, session.controller.graph(), &session.hierarchy, &mut |audio| {
            then.add(audio);
            visit(audio);
        });
        then
    }

    /// Why the patch has no room for `more` audio, with an entry for each place
    /// it goes in, if it has none.
    pub(crate) fn audio_overfills(&self, more: &[Arc<Buffer>]) -> Option<LoadError> {
        if more.is_empty() {
            return None;
        }
        let mut then = Usage::of(self.current_patch());
        let before = then.bytes();
        for audio in more {
            then.add(audio);
        }
        let most = self.session.audio.most;
        if !most.fits_seconds(then.seconds) {
            return Some(LoadError::PatchFull);
        }
        (then.bytes() > most.bytes && then.bytes() > before).then_some(LoadError::MemoryFull)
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
        let done = match (&arrived.job, &arrived.result) {
            (_, Err(LoadError::Stopped)) => Ok(()),
            (
                Job::Convert {
                    source,
                    limits,
                    rate,
                    room,
                },
                result,
            ) => self.converted(source, limits, *rate, *room, result),
            (Job::Named { file, limits, room }, result) => self.named_arrived(file, limits, *room, result),
            (Job::Chosen(chosen), result) => self.chosen_arrived(chosen, result),
        };
        match done {
            Ok(()) => {}
            Err(LoomError::QueueFull) => {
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
        room: Room,
        result: &Result<Loaded, LoadError>,
    ) -> Result<(), LoomError> {
        if rate != self.session.controller.config().sample_rate {
            // The engine's rate changed again meanwhile.
            return Ok(());
        }
        let graph = self.session.controller.graph();
        let waiting: Vec<_> = slots_where(graph, |data, slot| {
            slot == limits
                && data
                    .buffer()
                    .is_some_and(|b| Arc::as_ptr(b.source()) == source.as_ptr() && !b.plays_at(slot, rate))
        })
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
                        let buffer = Arc::new(loaded.buffer.with_slices(slices));
                        (id, index, SlotData::Buffer(buffer))
                    })
                    .collect();
                match self.session.controller.set_data_all(changes) {
                    Ok(()) => {
                        self.session.audio.unconverted.retain(|entry| !tried(entry));
                        return Ok(());
                    }
                    Err(LoomError::QueueFull) => return Err(LoomError::QueueFull),
                    Err(error) => error.into(),
                }
            }
            Err(error) => *error,
        };
        let module = self.module_name(module);
        let failure = Failure { error, room };
        let audio = &mut self.session.audio;
        // One that failed before was said then.
        if let Some(at) = audio.unconverted.iter().position(tried) {
            audio.unconverted[at].2 = failure;
        } else {
            let text = format!(
                "Could not convert the audio of {module} for {}: {error}",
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
        room: Room,
        result: &Result<Loaded, LoadError>,
    ) -> Result<(), LoomError> {
        let graph = self.session.controller.graph();
        let targets: Vec<_> = slots_where(graph, |data, slot| {
            slot == limits && data.file().is_some_and(|f| f == file)
        })
        .collect();
        let Some(&(module, _)) = targets.first() else {
            return Ok(());
        };
        let was = self.current_patch();
        let places = Places::of(was.clone()).naming(file);
        let fits = |loaded| self.fits_now(loaded, None, places);
        let mut loaded = result.as_ref().map_err(|error| *error).and_then(fits);
        if let Ok(audio) = loaded {
            let value = SlotData::Buffer(Arc::clone(&audio.buffer));
            let changes = targets.iter().map(|&(id, index)| (id, index, value.clone()));
            match self.session.controller.set_data_all(changes.collect()) {
                Ok(()) => {}
                Err(LoomError::QueueFull) => return Err(LoomError::QueueFull),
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
                for text in loaded.changes.texts() {
                    audio.notes.push(format!("{}: {text}", file.file));
                }
                // The patch is the one on disk as much as before.
                let now = self.current_patch();
                self.session.document.audio_loaded(&was, now);
            }
            Err(error) => {
                let module = self.module_name(module);
                let now = Usage::of(was).room(self.session.audio.most);
                let room = Room {
                    seconds: room.seconds.min(now.seconds),
                    bytes: room.bytes.min(now.bytes),
                };
                let audio = &mut self.session.audio;
                // One that failed before was said then.
                if !audio.forget(file, limits) {
                    audio.notes.push(audio_file::missing_text(&module, file, error));
                }
                let failed = audio.failed.entry(Arc::clone(file)).or_default();
                failed.push((*limits, Failure { error, room }));
            }
        }
        // The patch did not change, but there may be more to load.
        self.session.audio.seen = None;
        Ok(())
    }

    /// A file the player picked: an edit, as one undo step.
    fn chosen_arrived(&mut self, chosen: &Chosen, result: &Result<Loaded, LoadError>) -> Result<(), LoomError> {
        let node = self.session.controller.graph().node(chosen.module);
        if !node.is_some_and(|node| std::ptr::eq(node.descriptor, chosen.descriptor)) {
            self.say_module_gone(&chosen.path);
            return Ok(());
        }
        let file = chosen.name();
        let held = node.and_then(|node| node.data(chosen.index)?.buffer().map(Arc::clone));
        let fits = |loaded| self.fits_now(loaded, held.as_deref(), 1);
        let loaded = match result.as_ref().map_err(|error| *error).and_then(fits) {
            Ok(loaded) => loaded,
            Err(error) => {
                self.say_chosen(&format!("Could not load {file}: {error}"), true);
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
        let Some(limits) = chosen.descriptor.data[chosen.index].buffer() else {
            return Ok(());
        };
        let mut parts = Vec::new();
        if loaded.changes.kept.is_none() {
            parts.push(describe(&loaded.buffer, limits));
        }
        let changed = loaded.changes.texts();
        let is_changed = !changed.is_empty();
        parts.extend(changed);
        // Nothing a player hears, so it is no warning.
        if loaded.changes.to_24_bits {
            parts.push("kept as 24 bits".to_string());
        }
        let text = format!("Loaded {file} into {module}: {}", parts.join(", "));
        self.say_chosen(&text, is_changed);
        Ok(())
    }

    /// Audio that arrived, if the patch has room for it in `places` places:
    /// an undo may have filled the patch since the load began. `held` is what
    /// goes in its favour.
    fn fits_now<'a>(&self, loaded: &'a Loaded, held: Option<&Buffer>, places: usize) -> Result<&'a Loaded, LoadError> {
        let mut usage = Usage::of(self.current_patch());
        if let Some(held) = held {
            usage.take_away(held);
        }
        let room = usage.room(self.session.audio.most);
        if !room.fits_seconds(loaded.buffer.source().seconds() * places as f64) {
            return Err(LoadError::PatchFull);
        }
        if loaded.buffer.bytes() > room.bytes {
            return Err(LoadError::MemoryFull);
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
            if self.start_convert() || self.start_named() {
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
    fn start_convert(&mut self) -> bool {
        let rate = self.session.controller.config().sample_rate;
        let graph = self.session.controller.graph();
        let waiting = self.session.controller.audio_to_convert();
        if waiting.is_empty() {
            return false;
        }
        let mut usage = Usage::of(self.current_patch());
        let room = usage.room(self.session.audio.most);
        let audio = &self.session.audio;
        let next = waiting.into_iter().find_map(|(id, index, limits)| {
            let buffer = graph.node(id)?.data(index)?.buffer()?;
            let failure = audio.conversion_failure(buffer.source(), rate);
            let blocked = failure.is_some_and(|failure| failure.holds(&room));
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
            room,
        };
        self.say_converting(rate);
        let frames = source.frames() as f64 * f64::from(rate) / f64::from(source.sample_rate());
        let needed = source.bytes() + (frames as usize).saturating_mul(source.channels() * size_of::<f32>());
        usage.audio.remove(&buffer.source_id());
        let fits = needed <= usage.room(self.session.audio.most).bytes;
        self.start_job(job, move |stop| {
            if !fits {
                return Err(LoadError::MemoryFull);
            }
            let buffer = Buffer::convert(source, &limits, rate, stop)?;
            Ok(Loaded {
                buffer: Arc::new(buffer),
                path: PathBuf::new(),
                stamp: None,
                changes: audio_file::Changes::default(),
                encoded: None,
                digest: None,
            })
        });
        true
    }

    /// Starts loading a file the patch names.
    fn start_named(&mut self) -> bool {
        let pending = audio_file::pending(self.session.controller.graph());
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
        if pending.is_empty() {
            return false;
        }
        let patch = self.current_patch();
        let places = Places::of(patch.clone());
        let room = Usage::of(patch).room(self.session.audio.most);
        let audio = &mut self.session.audio;
        let next = pending.into_iter().find(|next| {
            let failure = audio.failure(&next.file, &next.limits);
            !failure.is_some_and(|failure| failure.holds(&room))
        });
        let Some(next) = next else {
            return false;
        };
        if std::mem::take(&mut audio.opening) {
            self.alerts.announce_after(LOADING);
        }
        let job = Job::Named {
            file: Arc::clone(&next.file),
            limits: next.limits,
            room,
        };
        let slots = places.naming(&next.file);
        let rate = self.session.controller.config().sample_rate;
        self.start_job(job, move |stop| {
            let load = Load {
                limits: next.limits,
                sample_rate: rate,
                room,
                slots,
                slices: next.file.slices.clone(),
                stop,
            };
            audio_file::load_named(&next.file, &load)
        });
        true
    }

    /// Starts loading a file the player picked.
    fn start_chosen(&mut self, chosen: Chosen) {
        let node = self.session.controller.graph().node(chosen.module);
        let Some(node) = node.filter(|node| std::ptr::eq(node.descriptor, chosen.descriptor)) else {
            self.say_module_gone(&chosen.path);
            return;
        };
        let Some(&limits) = chosen.descriptor.data[chosen.index].buffer() else {
            return;
        };
        // What the slot holds now goes, so its room does not count.
        let held = node.data(chosen.index).and_then(SlotData::buffer).map(Arc::clone);
        let mut usage = Usage::of(self.current_patch());
        if let Some(held) = held {
            usage.take_away(&held);
        }
        let room = usage.room(self.session.audio.most);
        let rate = self.session.controller.config().sample_rate;
        let path = chosen.path.clone();
        self.start_job(Job::Chosen(chosen), move |stop| {
            let load = Load {
                limits,
                sample_rate: rate,
                room,
                slots: 1,
                slices: Vec::new(),
                stop,
            };
            audio_file::load_chosen(&path, &load)
        });
    }

    /// Runs `work` off the UI thread as the patch's job. `work` asks the
    /// function it gets now and then whether to give up. A panic in it is a
    /// failed job: with no result, no later job would ever start.
    fn start_job(
        &mut self,
        job: Job,
        work: impl FnOnce(&dyn Fn() -> bool) -> Result<Loaded, LoadError> + Send + 'static,
    ) {
        self.session.audio.job = Some(job.clone());
        let session = self.session.id;
        let stop = Arc::clone(&self.session.audio.stop);
        self.effect(loom_ui::Effects::work(move || {
            let what = job.to_string();
            let result = audio_file::guarded(&what, || work(&|| stop.load(Ordering::Relaxed)));
            crate::Message::AudioData(Message::Arrived(Box::new(Arrived { session, job, result })))
        }));
    }
}

/// Loads all the audio the patch names and waits for it, for a run with no
/// window to load it in.
pub(crate) fn load_now(loaded: &mut crate::Loaded) {
    let graph = loaded.controller.graph();
    let patch = loaded.hierarchy.unflatten(graph, |_| loom_patch::Layout::default());
    for note in audio_file::load_all(&mut loaded.controller, patch) {
        crate::terminal::line(&note);
    }
}

/// The audio a patch holds in memory, as its file would hold it: stack copies
/// are one place, and a part a slot holds counts.
#[derive(Clone, Default)]
struct Usage {
    seconds: f64,
    /// How many places hold each audio, and its bytes, by identity.
    audio: BTreeMap<usize, (usize, usize)>,
}

impl Usage {
    /// Of `patch`.
    fn of(mut patch: Patch) -> Self {
        let mut usage = Self::default();
        patch.each_data(|_, _, entry| {
            if let PatchData::Buffer(PatchBuffer { audio: Some(audio), .. }) = entry {
                usage.add(audio);
            }
        });
        usage
    }

    /// Counts one more place for `audio`.
    fn add(&mut self, audio: &Buffer) {
        self.seconds += audio.source().seconds();
        let (places, bytes) = self.audio.entry(audio.source_id()).or_default();
        *places += 1;
        *bytes = audio.bytes().max(*bytes);
    }

    /// Counts the places of `audio` that `whole` has more, with its bytes
    /// there: two places can hold it for different rates.
    fn add_as_in(&mut self, whole: &Self, audio: &Buffer) {
        for _ in self.places(audio)..whole.places(audio) {
            self.add(audio);
        }
        let id = audio.source_id();
        if let (Some(entry), Some(&(_, bytes))) = (self.audio.get_mut(&id), whole.audio.get(&id)) {
            entry.1 = bytes;
        }
    }

    /// Counts one place less for `audio`.
    fn take_away(&mut self, audio: &Buffer) {
        if let Some((places, _)) = self.audio.get_mut(&audio.source_id()) {
            *places -= 1;
            if *places == 0 {
                self.audio.remove(&audio.source_id());
            }
            self.seconds -= audio.source().seconds();
        }
    }

    /// How many places hold `audio`.
    fn places(&self, audio: &Buffer) -> usize {
        self.audio.get(&audio.source_id()).map_or(0, |(places, _)| *places)
    }

    /// The bytes of memory it takes.
    fn bytes(&self) -> usize {
        self.audio.values().map(|(_, bytes)| bytes).sum()
    }

    /// The limit that this is past, if it is also more than `now`.
    fn overfills(&self, now: &Self, most: Room) -> Option<LoadError> {
        if !most.fits_seconds(self.seconds) && self.seconds > now.seconds {
            return Some(LoadError::PatchFull);
        }
        let (bytes, before) = (self.bytes(), now.bytes());
        (bytes > most.bytes && bytes > before).then_some(LoadError::MemoryFull)
    }

    /// The room that is left of `most`.
    fn room(&self, most: Room) -> Room {
        Room {
            seconds: most.seconds - self.seconds,
            bytes: most.bytes.saturating_sub(self.bytes()),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
