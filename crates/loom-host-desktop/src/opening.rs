//! Opening a patch that names audio (`docs/design/module-data.md`, Before a patch
//! opens).
//!
//! A patch can come from anyone, and can name audio that fills the memory. So it
//! goes through four steps, each with a type of its own: it is read ([`ReadPatch`]),
//! its audio is looked at ([`Looked`]), what is large is asked about ([`Asked`]), and
//! only then is there an [`Opening`], which is the one thing that a patch opens from.

use crate::audio_file::{Amounts, AudioCheck, Count, Limit, Limits, Looks, Named, Reading, WholeAudio};
use crate::audio_folder::AudioStore;
use crate::patch_file::{self, MAX_PATCH_BYTES, PatchFileError};
use loom_core::{EngineConfig, Registry};
use loom_patch::data::name::quoted;
use loom_patch::{HasRoom, IsWholeAudio, Library, LibraryError, LoadWarning, Patch, PatchError, PreparedPatch};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

mod needs;
pub use needs::Needs;

/// The words after `Could not open "Song.ron": ` for a look without an end.
pub const TOO_LONG: &str = "checking its audio took too long";

/// The library items that a patch links, and those that they link, each asked for once.
/// One that is not in it, or past the [`ItemRoom`], is [`LibraryError::NotRead`].
#[derive(Debug, Clone, Default)]
struct Items(BTreeMap<String, Result<Patch, LibraryError>>);

/// How much the items of one patch may be.
#[derive(Debug, Clone, Copy)]
struct ItemRoom {
    /// Different items, also those that are not read.
    items: usize,
    /// Bytes of their text.
    text: u64,
    /// Audio files that they name.
    files: u64,
}

impl ItemRoom {
    /// Of a patch.
    const PATCH: Self = Self {
        items: 1_024,
        text: MAX_PATCH_BYTES,
        files: Limits::PATCH.places,
    };
}

impl Items {
    /// Those of `patch`, as far as there is `room`: its own first, and then the ones
    /// that they link.
    fn of(patch: &Patch, library: &dyn Library, mut room: ItemRoom) -> Self {
        let mut items = Self::default();
        let mut left = VecDeque::from(links(patch));
        while let Some(path) = left.pop_front() {
            if items.0.contains_key(&path) {
                continue;
            }
            if room.items == 0 {
                break;
            }
            room.items -= 1;
            let (mut item, text) = library.read_within(&path, room.text);
            room.text = room.text.saturating_sub(text);
            if let Ok(read) = &item {
                let mut named = Named::default();
                named.add(read);
                if named.len() > room.files {
                    item = Err(LibraryError::NotRead);
                } else {
                    room.files -= named.len();
                    left.extend(links(read));
                }
            }
            items.0.insert(path, item);
        }
        items
    }
}

/// The items that `patch` links, by their paths in the library.
fn links(patch: &Patch) -> Vec<String> {
    let definitions = patch.subpatches.values();
    definitions
        .filter_map(|definition| definition.library.clone())
        .collect()
}

/// A patch that was read, with the items it links.
#[derive(Debug, Clone)]
pub struct ReadPatch {
    patch: Patch,
    /// The file it is in.
    file: Option<PathBuf>,
    /// `None` for one that follows no library.
    items: Option<Items>,
    /// How much audio a patch may hold.
    pub limits: Limits,
}

impl ReadPatch {
    /// Reads the patch file at `path`, and what it links in `library`. Without one it
    /// follows none.
    ///
    /// # Errors
    ///
    /// When the file is not a patch that this build reads.
    pub fn file(path: &Path, library: Option<&dyn Library>) -> Result<Self, PatchFileError> {
        Ok(Self::of_file(patch_file::load(path)?, path, library))
    }

    /// The `patch` of the file at `path`, with what it links in `library`.
    pub fn of_file(patch: Patch, path: &Path, library: Option<&dyn Library>) -> Self {
        Self {
            items: library.map(|library| Items::of(&patch, library, ItemRoom::PATCH)),
            file: Some(path.to_path_buf()),
            ..Self::patch(patch)
        }
    }

    /// The path of the file it is in.
    pub fn path(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// A patch of no file, which follows no library: it has what it links.
    pub fn patch(patch: Patch) -> Self {
        Self {
            patch,
            file: None,
            items: None,
            limits: Limits::PATCH,
        }
    }

    /// The audio files that it and its items name, to look at. None when the patch names
    /// more than it has room for, as its count refuses it then, whatever is in them.
    pub fn named(&self) -> Named {
        let mut named = Named::default();
        named.add(&self.patch);
        if named.len() > self.limits.places {
            return Named::default();
        }
        let items = self.items.iter().flat_map(|items| items.0.values());
        items.flatten().for_each(|item| named.add(item));
        named
    }

    /// With what a look at [`ReadPatch::named`] found.
    pub fn looked(self, looks: Looks) -> Looked {
        Looked { read: self, looks }
    }

    /// Looks on a thread of its own, for at most `limit`.
    ///
    /// # Errors
    ///
    /// The time is over.
    pub fn look_within(self, limit: Duration) -> Result<Looked, &'static str> {
        let named = self.named();
        if named.is_empty() {
            return Ok(self.looked(Looks::default()));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let (end, ended) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new().name("loom-audio-look".to_string());
        let started = thread.spawn(move || {
            let reading = Reading::of(&named);
            let _ = end.send(named.look(&reading, &|| stopped.load(Ordering::Relaxed)));
        });
        let looks = started.ok().and_then(|_| ended.recv_timeout(limit).ok());
        stop.store(true, Ordering::Relaxed);
        looks.map(|looks| self.looked(looks)).ok_or(TOO_LONG)
    }

    /// Looks here and now, however long that takes: for a tool that runs on its own.
    pub fn look_now(self) -> Looked {
        let named = self.named();
        let looks = named.look(&Reading::of(&named), &|| false);
        self.looked(looks)
    }
}

/// A patch whose audio was looked at.
#[derive(Debug, Clone)]
pub struct Looked {
    read: ReadPatch,
    looks: Looks,
}

/// What a patch, or a library item, brings with the items it links.
pub struct Added {
    /// The patch, with the newest copy of each item that it takes.
    pub patch: Patch,
    /// What that says.
    pub notes: Vec<LoadWarning>,
    /// Its audio, with each linked item as the larger of its own and its stored copy.
    /// Converted audio counts whole.
    pub amounts: Amounts,
    /// Whether it links items with audio that no check has seen.
    pub needs_check: bool,
    /// What the look found.
    pub looks: Looks,
}

/// What a run with nobody to ask does with large audio. The command line says so, and
/// nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consent {
    /// It does not open it.
    Refuse,
    /// It opens it: `--large-audio`.
    LargeAudio,
}

/// Why a run with nobody to ask does not open a patch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refused {
    /// Its audio could not be looked at.
    Look(&'static str),
    /// A hard limit.
    Limit(Limit),
    /// It is asked about, and nobody can answer.
    Asks(Needs),
}

impl Refused {
    /// The line about the patch `name`.
    pub fn line(&self, name: &str) -> String {
        match self {
            Self::Asks(needs) => needs.not_opened(name),
            Self::Look(_) | Self::Limit(_) => format!("Could not open {}: {}.", quoted(name), self.why()),
        }
    }

    /// Why, as a part of a line.
    pub fn why(&self) -> String {
        match self {
            Self::Look(why) => (*why).to_string(),
            Self::Limit(limit) => limit.of_opened().to_string(),
            Self::Asks(needs) => needs.reasons(),
        }
    }
}

/// What the player decides before a patch opens.
pub enum Decision {
    /// It opens.
    Open(Box<Opening>),
    /// The player is asked first.
    Ask(Box<Asked>),
}

impl Decision {
    /// Opens it with no question.
    // Not built yet: the questions, and `--large-audio`. Then this goes.
    pub fn unasked(self) -> Box<Opening> {
        match self {
            Self::Open(opening) => opening,
            Self::Ask(asked) => Box::new(asked.yes()),
        }
    }
}

impl Looked {
    /// What knows of the audio files.
    fn store(&self) -> AudioStore {
        let mut store = AudioStore::default();
        store.looks = self.looks.clone();
        store.limits = self.read.limits;
        store
    }

    /// What `patch` holds, as the only audio of an engine at `rate`.
    fn count(&self, patch: &Patch, registry: &Registry, rate: f32) -> Count {
        self.store().count(patch.clone(), registry, rate)
    }

    /// The patch with the newest copy of each item that it takes, beside `beside` in
    /// the same patch. `whole` is what a check found. Without one, every file counts
    /// as whole.
    fn refreshed(&self, registry: &Arc<Registry>, rate: f32, beside: Amounts, whole: Option<&WholeAudio>) -> Refreshed {
        let stored = self.count(&self.read.patch, registry, rate).amounts;
        let opened = OpenLibrary::new(self, registry, rate, beside.plus(stored), whole, true);
        let mut patch = self.read.patch.clone();
        let notes = match &opened {
            Some(library) if patch.has_links() => patch.refresh_linked(library, registry),
            _ => Vec::new(),
        };
        let (total, needs_check) = match &opened {
            Some(library) => (library.total.get().beyond(beside), library.unseen.get()),
            None => (stored, false),
        };
        Refreshed {
            patch,
            notes,
            total,
            needs_check,
        }
    }

    /// Opens it in an engine at `rate` with nobody to ask, after `check` found what is
    /// whole.
    ///
    /// # Errors
    ///
    /// The hard limit that it goes past, or what it needs without `consent`.
    pub fn open(
        self,
        registry: &Arc<Registry>,
        rate: f32,
        consent: Consent,
        check: impl FnOnce(&Opening) -> WholeAudio,
    ) -> Result<Box<Opening>, Refused> {
        let consented = |decided: Result<Decision, Limit>| match decided.map_err(Refused::Limit)? {
            Decision::Open(opening) => Ok(opening),
            Decision::Ask(asked) if consent == Consent::Refuse => Err(Refused::Asks(*asked.needs())),
            Decision::Ask(asked) => Ok(Box::new(asked.yes())),
        };
        let opening = consented(self.decide(registry, rate))?;
        if !opening.needs_check() {
            return Ok(opening);
        }
        let whole = check(&opening);
        consented(opening.again(registry, rate, Some(whole)))
    }

    /// [`Looked::open`], which checks here and now, however long that takes: for a tool
    /// that runs on its own.
    ///
    /// # Errors
    ///
    /// The hard limit that it goes past, or what it needs without `consent`.
    pub fn open_now(self, registry: &Arc<Registry>, rate: f32, consent: Consent) -> Result<Box<Opening>, Refused> {
        self.open(registry, rate, consent, |opening| {
            let found = WholeAudio::default();
            let check = AudioCheck::filling(found.clone(), || false);
            opening.check().run(check, registry);
            found
        })
    }

    /// What the player has to know before it opens in an engine at `rate`.
    ///
    /// # Errors
    ///
    /// The hard limit that it goes past.
    pub fn decide(self, registry: &Arc<Registry>, rate: f32) -> Result<Decision, Limit> {
        self.decide_after(registry, rate, None, None)
    }

    /// [`Looked::decide`], after the player said `yes` to as much, and a check found
    /// `whole`.
    fn decide_after(
        self,
        registry: &Arc<Registry>,
        rate: f32,
        yes: Option<Needs>,
        whole: Option<WholeAudio>,
    ) -> Result<Decision, Limit> {
        let limits = self.read.limits;
        let refreshed = self.refreshed(registry, rate, Amounts::default(), whole.as_ref());
        // Which sounds have room depends on the order, so that is counted for both.
        let stored = self.count(&self.read.patch, registry, rate);
        let taken = self.count(&refreshed.patch, registry, rate);
        let converted = refreshed.total.converted.min(limits.converted);
        let needs = Needs {
            amounts: Amounts {
                converted: converted.max(stored.amounts.converted).max(taken.amounts.converted),
                ..refreshed.total
            },
            silent: stored.silent_sounds.max(taken.silent_sounds),
            rate,
            limits,
        };
        if let Some(limit) = needs.amounts.past(&limits) {
            return Err(limit);
        }
        let asks = needs.asks() && yes.is_none_or(|yes| needs.is_more_than(&yes));
        let opening = Opening {
            looked: self,
            needs,
            yes,
            needs_check: refreshed.needs_check,
            whole,
        };
        Ok(match asks {
            true => Decision::Ask(Box::new(Asked(opening))),
            false => Decision::Open(Box::new(opening)),
        })
    }

    /// What it adds to a patch that has `beside`, in an engine at `rate`. `whole` is
    /// what a check found.
    pub fn added(&self, registry: &Arc<Registry>, rate: f32, beside: Amounts, whole: Option<&WholeAudio>) -> Added {
        let Refreshed {
            patch,
            notes,
            total,
            needs_check,
        } = self.refreshed(registry, rate, beside, whole);
        // Nothing of it is silent, so all of it counts.
        let all = |patch: &Patch| {
            let places = self.store().places(patch.clone(), registry, rate);
            let converted = places.iter().map(|place| place.audio.converted);
            converted.fold(0, u64::saturating_add)
        };
        Added {
            amounts: Amounts {
                converted: all(&self.read.patch).max(all(&patch)),
                ..total
            },
            patch,
            notes,
            needs_check,
            looks: self.looks.clone(),
        }
    }

    /// The check of the items it links, for another thread.
    pub fn check(&self) -> ItemCheck {
        ItemCheck(self.read.clone())
    }
}

/// A patch with its items refreshed.
struct Refreshed {
    patch: Patch,
    notes: Vec<LoadWarning>,
    total: Amounts,
    needs_check: bool,
}

/// A check whether the audio of the items that a patch links is whole.
pub struct ItemCheck(ReadPatch);

impl ItemCheck {
    /// Reads all of it with `check`.
    pub fn run(self, check: AudioCheck, registry: &Registry) {
        let Self(ReadPatch { mut patch, items, .. }) = self;
        if let Some(items) = items {
            let check = Rc::new(RefCell::new(check));
            patch.refresh_linked(&CheckingLibrary { items, check }, registry);
        }
    }
}

/// The items of a patch, whose audio is read.
struct CheckingLibrary {
    items: Items,
    check: Rc<RefCell<AudioCheck>>,
}

impl Library for CheckingLibrary {
    fn read(&self, path: &str) -> Result<Patch, LibraryError> {
        self.items.read(path)
    }

    fn audio_check(&self) -> Box<IsWholeAudio> {
        let check = Rc::clone(&self.check);
        Box::new(move |base, file| check.borrow_mut().is_whole(base, file))
    }
}

impl Library for Items {
    fn read(&self, path: &str) -> Result<Patch, LibraryError> {
        self.0.get(path).cloned().unwrap_or(Err(LibraryError::NotRead))
    }
}

/// The items of a patch that opens, as they were read, with what is known of their
/// audio.
struct OpenLibrary<'a> {
    items: &'a Items,
    whole: Option<WholeAudio>,
    /// Whether a file that no check has seen counts as whole.
    trusts: bool,
    /// Whether a file was asked about that no check has seen.
    unseen: Rc<Cell<bool>>,
    /// All audio so far, with each item as the larger of its own and its stored copy.
    total: Rc<Cell<Amounts>>,
    /// How much audio a patch has, as the only one.
    weigh: Rc<dyn Fn(&Patch) -> Amounts>,
    limits: Limits,
}

impl<'a> OpenLibrary<'a> {
    /// Of `looked`, beside `total` with the stored copies. `None` for a patch that
    /// follows no library.
    fn new(
        looked: &'a Looked,
        registry: &Arc<Registry>,
        rate: f32,
        total: Amounts,
        whole: Option<&WholeAudio>,
        trusts: bool,
    ) -> Option<Self> {
        let store = looked.store();
        let registry = Arc::clone(registry);
        Some(Self {
            items: looked.read.items.as_ref()?,
            whole: whole.cloned(),
            trusts,
            unseen: Rc::default(),
            total: Rc::new(Cell::new(total)),
            weigh: Rc::new(move |patch| store.count(patch.clone(), &registry, rate).amounts),
            limits: looked.read.limits,
        })
    }
}

impl Library for OpenLibrary<'_> {
    fn read(&self, path: &str) -> Result<Patch, LibraryError> {
        self.items.read(path)
    }

    fn audio_check(&self) -> Box<IsWholeAudio> {
        let (whole, trusts) = (self.whole.clone(), self.trusts);
        let unseen = Rc::clone(&self.unseen);
        Box::new(move |base, file| {
            let found = whole.as_ref().map(|whole| whole.is_whole_still(base, file));
            found.unwrap_or_else(|| {
                unseen.set(true);
                trusts
            })
        })
    }

    fn room(&self) -> Box<HasRoom> {
        let total = Rc::clone(&self.total);
        let weigh = Rc::clone(&self.weigh);
        let limits = self.limits;
        Box::new(move |stored, item| {
            let (stored, now) = (weigh(stored), total.get());
            let then = now.plus(stored.larger(weigh(item)).beyond(stored));
            let fits = then.past_more(&now, &limits).is_none();
            if fits {
                total.set(then);
            }
            fits
        })
    }
}

/// A patch that opens only when the player says yes.
pub struct Asked(Opening);

impl Asked {
    /// What the player is asked about.
    pub fn needs(&self) -> &Needs {
        &self.0.needs
    }

    /// The player said yes.
    pub fn yes(self) -> Opening {
        let Self(opening) = self;
        Opening {
            yes: Some(opening.needs),
            ..opening
        }
    }
}

/// A patch that opens: there was nothing to ask, or the player said yes.
pub struct Opening {
    looked: Looked,
    needs: Needs,
    /// What the player said yes to.
    yes: Option<Needs>,
    needs_check: bool,
    /// What a check of the items found.
    whole: Option<WholeAudio>,
}

impl Opening {
    /// The file it is in.
    pub fn file(&self) -> Option<&Path> {
        self.looked.read.file.as_deref()
    }

    /// The engine's rate that it was counted for, in Hz.
    pub fn rate(&self) -> f32 {
        self.needs.rate
    }

    /// Whether it links items with audio that no check has seen.
    pub fn needs_check(&self) -> bool {
        self.needs_check && self.whole.is_none()
    }

    /// The check of the items it links, for another thread.
    pub fn check(&self) -> ItemCheck {
        self.looked.check()
    }

    /// Counts again, for an engine at `rate`, and with what a check found, `whole`.
    ///
    /// # Errors
    ///
    /// The hard limit that it goes past.
    pub fn again(self, registry: &Arc<Registry>, rate: f32, whole: Option<WholeAudio>) -> Result<Decision, Limit> {
        let whole = whole.or(self.whole);
        self.looked.decide_after(registry, rate, self.yes, whole)
    }

    /// Prepares the patch for an engine, with what knows of its audio files.
    ///
    /// # Errors
    ///
    /// The stored patch's validation or capacity error if it cannot play.
    pub fn prepare(
        self,
        registry: Arc<Registry>,
        config: EngineConfig,
    ) -> Result<(PreparedPatch, AudioStore), PatchError> {
        let looked = &self.looked;
        let rate = config.sample_rate;
        let stored = looked.count(&looked.read.patch, &registry, rate).amounts;
        let library = OpenLibrary::new(looked, &registry, rate, stored, self.whole.as_ref(), false);
        let patch = looked.read.patch.clone();
        let mut store = looked.store();
        if let Some(file) = &looked.read.file {
            // As the file names them, before a library item changes that.
            store.opened(&patch, file);
        }
        let library = library.as_ref().map(|library| library as &dyn Library);
        let prepared = patch.prepare(registry, config, library)?;
        Ok((prepared, store))
    }
}

#[cfg(test)]
mod tests;
