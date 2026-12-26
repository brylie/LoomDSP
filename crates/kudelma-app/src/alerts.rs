//! What the app tells the player: the status line, and audio load and
//! dropout warnings for the stats bar (FR-PERF-04,
//! `docs/design/panels.md`, Audio load and dropouts).

use serde::Serialize;
use std::time::{Duration, Instant};

/// The kept warning while a new graphics device is being made (ui-layer.md,
/// section 2, rule 12).
pub const GRAPHICS_RESTARTING: &str = "Graphics stopped and are restarting. The patch and audio keep playing.";

/// The kept warning once a new graphics device could not be made.
pub const GRAPHICS_FAILED: &str = "Graphics could not restart. The patch and audio keep playing; saving still works.";

/// How long a face's reading stays in the status line, unless another
/// message replaces it first (module-faces.md, Reading a face's whole
/// state).
pub const READING_LASTS: Duration = Duration::from_secs(10);

/// How long the dropout count stays red after it grows.
pub const DROPOUT_ALARM: Duration = Duration::from_secs(10);

/// How loudly the status bar shows a number or a message.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Severity {
    /// Plain. A message with this severity is info.
    #[default]
    #[serde(rename = "info")]
    Normal,
    /// A face's whole state, read once for S: spoken, but with no warning
    /// word, no tone, and never kept (module-faces.md, Reading a face's
    /// whole state).
    #[serde(rename = "reading")]
    Reading,
    /// Amber.
    #[serde(rename = "warning")]
    Warning,
    /// Red. A message with this severity is an error.
    #[serde(rename = "error")]
    Alarm,
}

/// What a kept error is about, which decides what clears it
/// (`docs/design/visual-system.md`, Status messages).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// The output device is lost. Clears when sound plays again or the
    /// player chooses a device, and has no dismiss button.
    AudioOutput,
    /// The input device failed. Clears when the stream opens, the player
    /// chooses an input, or an input is no longer wanted.
    AudioInput,
    /// A file could not be read or written. Clears after a later successful
    /// save, open, or new patch.
    File,
    /// Autosave cannot write, or is off for this run. A kept warning, not an
    /// error: the player's work is fine until a crash, and a performance may
    /// have better things to do than free disk space. Clears when autosave
    /// works again.
    Autosave,
    /// A refused commit. Clears when the graph reaches the engine.
    Commit,
    /// A change waits for room in the audio engine's queue: the graph's
    /// commit or a step grid's pattern. One cause for both, so the two
    /// never show at once. Clears when neither waits.
    EngineBusy,
    /// The window's graphics device was lost. A kept warning with no
    /// dismiss button: it clears when a new device draws its first frame
    /// (ui-layer.md, section 2, rule 12).
    Graphics,
    /// Anything else that lost the player's work.
    Other,
}

/// A problem that stays on screen after newer messages arrive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeptError {
    /// What it is about.
    pub cause: Cause,
    /// How it reads: an error, or for a lost autosave a warning.
    pub severity: Severity,
    /// The message, without its label.
    pub text: String,
    /// Whether the bar offers a × for it.
    pub dismissible: bool,
    /// The number of the message it is.
    #[serde(skip)]
    pub number: u64,
}

/// The text the bar shows for a message: its severity in words as well as in
/// colour (NFR-UX-03).
pub fn labelled(severity: Severity, text: &str) -> String {
    match severity {
        Severity::Normal | Severity::Reading => text.to_string(),
        Severity::Warning => format!("Warning: {text}"),
        Severity::Alarm => format!("Error: {text}"),
    }
}

/// Load below 70% is normal, from 70% amber, from 90% red. `load` is the
/// share of the callback's time budget, 1.0 = 100%.
pub fn load_severity(load: f64) -> Severity {
    if load >= 0.9 {
        Severity::Alarm
    } else if load >= 0.7 {
        Severity::Warning
    } else {
        Severity::Normal
    }
}

/// Remembers when a count last grew: the dropouts, and the output samples
/// silenced or clipped.
#[derive(Debug, Default)]
pub struct GrowthAlarm {
    count: u64,
    grew: Option<Instant>,
}

impl GrowthAlarm {
    /// Takes the latest count.
    pub fn update(&mut self, count: u64, now: Instant) {
        if count > self.count {
            self.grew = Some(now);
        }
        self.count = count;
    }

    /// The latest count.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Red for [`DROPOUT_ALARM`] after the count grows.
    pub fn severity(&self, now: Instant) -> Severity {
        match self.grew {
            Some(at) if now - at < DROPOUT_ALARM => Severity::Alarm,
            _ => Severity::Normal,
        }
    }
}

/// Keyboard help while the player navigates the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CanvasHint {
    /// Enter moves from the selected tile to its controls.
    Module,
    /// The focused control accepts an exact value.
    Control,
    /// The Panel pane itself has the keys, and its panel is larger than it.
    Panel,
    /// The Panel pane itself has the keys in Edit, with items selected.
    Selected,
}

impl CanvasHint {
    /// The status line shown while this gesture is available.
    fn text(self) -> &'static str {
        match self {
            Self::Module => "Enter for its controls",
            Self::Control => "Arrows change, Enter types a value, Escape leaves",
            Self::Panel => "Arrows scroll the panel, Escape leaves",
            Self::Selected => "Arrows move the selection. Escape clears it",
        }
    }
}

/// What the app tells the player: the status line, the dropout and input
/// drift warnings in the stats bar, and problems reported once. The app
/// owns one and reaches it through these methods.
#[derive(Debug, Default)]
pub struct Alerts {
    /// The status line: the result of the last action, or a problem.
    status: String,
    /// Temporary keyboard help. A warning or a later message takes precedence.
    pub(crate) canvas_hint: Option<CanvasHint>,
    /// What a drag with the held shortcut key would do, such as "Drag to
    /// the panel to expose Cutoff". It shows over the line while it is
    /// set, never over a warning, and is not spoken (panels.md, Expose by
    /// drag, How a player finds it). The app sets it after every update,
    /// through [`Alerts::set_expose_hint`].
    pub(crate) expose_hint: Option<String>,
    /// True once a spoken result came after the hint: the result keeps the
    /// line, as a later message does over the canvas's keyboard help, until
    /// the hint has new words in a later update or the key is held anew.
    hint_covered: bool,
    /// True once a result was spoken since the hint's words were last set:
    /// in the update that is ending when they are set next. Such a result
    /// keeps the line even when the hint's words change in that update.
    spoken_since_hint: bool,
    /// A result that keeps the line also from a hint with new words, until
    /// [`Alerts::release_result`].
    held_result: Option<String>,
    /// How the status line reads: info, a warning, or an error.
    severity: Severity,
    /// The problems kept on screen, one per cause, oldest first.
    kept: Vec<KeptError>,
    /// When the dropout count last grew.
    dropouts: GrowthAlarm,
    /// Input drift counts (underruns, overruns) while recently active.
    input_drift: Option<(u64, u64)>,
    /// The stats bar says the output silenced bad samples. The audio watcher
    /// owns the timing, so this holds no clock of its own.
    output_silenced: bool,
    /// The stats bar says the output clipped.
    output_clipped: bool,
    /// True while the live-value table is full and that was reported.
    live_values_full: bool,
    /// True once a recording that stopped early was reported.
    recording_failed: bool,
    /// While a face's reading shows: when it was posted, and its number,
    /// which keys its status node, so each press is a new node a screen
    /// reader speaks (module-faces.md, Reading a face's whole state).
    reading: Option<(Instant, u64)>,
    /// The number of the last message that is spoken: a reading, spoken
    /// info, a warning, or an error. No two messages have one number in a
    /// run.
    messages: u64,
    /// The number of the status line's warning or error.
    problem: u64,
    /// True while the app does what no player asked for anew: a check on a
    /// clock, news from the engine or a device, or a held key's repeat. A
    /// problem it raises again while it is still on screen is the same
    /// message.
    pub(crate) unasked: bool,
    /// The last info that a screen reader speaks, and the number of its node.
    /// It holds while the status line still is that text.
    announced: Option<(String, u64)>,
    /// What a screen reader hears of the announced info, when it is shorter
    /// than what the line shows: the result first, without a long path.
    announced_words: Option<String>,
}

impl Alerts {
    /// Starts with `notes` as a warning, or with nothing if it is empty.
    pub fn with_notes(notes: String) -> Self {
        let mut alerts = Self::default();
        if !notes.is_empty() {
            alerts.warn(notes);
        }
        alerts
    }

    /// Sets the expose hint's words, once at the end of every update. New
    /// words, or a hint after none, show over a spoken result from an
    /// earlier update. A result spoken in this update keeps the line, also
    /// when the words change with it, as an Undo with the key held does, so
    /// a screen reader hears what the line shows (WCAG 2.2, SC 4.1.3).
    pub(crate) fn set_expose_hint(&mut self, words: Option<String>) {
        if self.expose_hint != words {
            self.expose_hint = words;
            let held = self.held_result.as_ref().is_some_and(|held| *held == self.status);
            self.hint_covered = self.spoken_since_hint || held;
        }
        self.spoken_since_hint = false;
    }

    /// The status line.
    pub fn status(&self) -> &str {
        if self.severity != Severity::Normal {
            return &self.status;
        }
        match (
            self.expose_hint.as_ref().filter(|_| !self.hint_covered),
            self.canvas_hint,
        ) {
            (Some(hint), _) => hint,
            (None, Some(hint)) => hint.text(),
            (None, None) => &self.status,
        }
    }

    /// How the status line reads.
    pub fn severity(&self) -> Severity {
        self.severity
    }

    /// Replaces the status line with a face's whole state, for S: a status
    /// a screen reader speaks, a new node for each press, gone at the next
    /// message or after [`READING_LASTS`].
    pub fn read_out(&mut self, line: impl Into<String>, now: Instant) {
        self.canvas_hint = None;
        self.status = line.into();
        self.severity = Severity::Reading;
        self.reading = Some((now, self.next_message()));
    }

    /// The number of the reading the status line shows, if it shows one.
    pub fn reading(&self) -> Option<u64> {
        self.reading
            .filter(|_| self.severity == Severity::Reading)
            .map(|(_, number)| number)
    }

    /// The number of the status node for what the status line says, when that
    /// is spoken: a reading, spoken info, or a problem.
    pub fn spoken(&self) -> Option<u64> {
        if self.severity >= Severity::Warning {
            return Some(self.problem);
        }
        let announced = self.announced.as_ref();
        let announced = announced.filter(|(text, _)| self.severity == Severity::Normal && text == self.status());
        self.reading().or(announced.map(|&(_, number)| number))
    }

    /// When the reading on show is due to go.
    pub fn reading_deadline(&self) -> Option<Instant> {
        self.reading
            .filter(|_| self.severity == Severity::Reading)
            .map(|(at, _)| at + READING_LASTS)
    }

    /// Clears the reading once its time is up. Any other message has
    /// already replaced it.
    pub fn expire_reading(&mut self, now: Instant) {
        if self.reading_deadline().is_some_and(|due| now >= due) {
            self.reading = None;
            self.status.clear();
            self.severity = Severity::Normal;
        }
    }

    /// Replaces the status line with info.
    pub fn say(&mut self, status: impl Into<String>) {
        self.canvas_hint = None;
        self.status = status.into();
        self.severity = Severity::Normal;
    }

    /// Gives the line back to the expose or keys' hint, also when its words
    /// are the same as when a spoken result covered it, but only while the
    /// line still shows one of `words`: a move to another cell of a step
    /// grid shows that cell's hint again after "Let go." (panel-widgets.md,
    /// Step grid, Screen reader). Any other result, such as a refusal, keeps
    /// the line until the hint has new words, and a warning keeps it too.
    /// The words themselves go, so keys that left the grid for a part with
    /// no hint leave no grab words behind.
    pub(crate) fn uncover_hint_from(&mut self, words: &[&str]) {
        if self.severity == Severity::Normal && words.contains(&self.status.as_str()) {
            self.hint_covered = false;
            self.status.clear();
        }
    }

    /// Holds the result on the line over a hint with new words. An edit of
    /// a curve changes the hint one update later, and so does the menu that
    /// made it as it closes, so the result would be gone before anyone read
    /// it (panel-widgets.md, Curve).
    pub(crate) fn hold_result(&mut self) {
        self.held_result = Some(self.status.clone());
    }

    /// Gives the line back to the hint, if the held result still has it.
    pub(crate) fn release_result(&mut self) {
        if let Some(held) = self.held_result.take() {
            self.uncover_hint_from(&[&held]);
        }
    }

    /// Replaces the status line with info that a screen reader speaks, also
    /// when it is the same text again: progress and the result of work the
    /// player waits for (WCAG 2.2, SC 4.1.3).
    pub fn announce(&mut self, status: impl Into<String>) {
        self.say(status);
        // A spoken result takes the line from the expose hint, so a screen
        // reader hears what the line shows (panels.md, Expose by drag, How
        // a player finds it).
        self.hint_covered = true;
        self.spoken_since_hint = true;
        self.announced = Some((self.status.clone(), self.next_message()));
        self.announced_words = None;
    }

    /// [`Alerts::announce`] with `shown` on the line and `words` for a
    /// screen reader: a brief message that leads with the result (WCAG 2.2,
    /// SC 4.1.3), where the line also names a path.
    pub fn announce_as(&mut self, shown: impl Into<String>, words: impl Into<String>) {
        self.announce(shown);
        self.announced_words = Some(words.into());
    }

    /// What a screen reader hears of the status line while it is spoken,
    /// when that is not its text.
    pub fn spoken_words(&self) -> Option<&str> {
        let announced = self.announced.as_ref()?;
        let on_line = self.reading().is_none() && self.severity == Severity::Normal && announced.0 == self.status();
        self.announced_words.as_deref().filter(|_| on_line)
    }

    /// The number of the next message that is spoken.
    fn next_message(&mut self) -> u64 {
        self.messages += 1;
        self.messages
    }

    /// Puts a problem in the status line. It is a message of its own, also
    /// with the words of the last one, so a player who asks again hears the
    /// answer again (WCAG 2.2, SC 4.1.3). Only what the app does in the
    /// background, and a key that is held, may raise a problem that is still
    /// on screen without a word.
    fn problem(&mut self, severity: Severity, status: String) {
        let on_screen = self.unasked && self.severity == severity && self.status == status;
        let kept = self.kept.iter().filter(|_| self.unasked);
        let kept = kept
            .filter(|kept| kept.severity == severity && kept.text == status)
            .map(|kept| kept.number)
            .next();
        self.problem = match kept {
            Some(number) => number,
            None if on_screen => self.problem,
            None => self.next_message(),
        };
        self.canvas_hint = None;
        self.status = status;
        self.severity = severity;
    }

    /// What the status line says, when more can follow it: not a problem that
    /// stays on screen anyway, and not a face's reading.
    fn followed_by(&self, text: &str) -> Option<String> {
        if self.status.is_empty() || self.severity == Severity::Reading || self.status_is_kept() {
            return None;
        }
        let dot = if self.status.ends_with('.') { "" } else { "." };
        Some(format!("{}{dot} {text}", self.status))
    }

    /// Warns of `text` after what the status line says now.
    pub fn warn_after(&mut self, text: &str) {
        let status = self.followed_by(text).unwrap_or_else(|| text.to_string());
        self.warn(status);
    }

    /// Announces `text` after what the status line says now. A warning there
    /// stays one.
    pub fn announce_after(&mut self, text: &str) {
        match self.followed_by(text) {
            Some(status) if self.severity == Severity::Warning => self.warn(status),
            Some(status) => self.announce(status),
            None => self.announce(text),
        }
    }

    /// Puts `new` in the place of `old` at the end of the status line, such as
    /// a result in the place of the progress. Nothing changes when `old` is no
    /// longer there.
    pub fn replace_end(&mut self, old: &str, new: &str) {
        if self.severity == Severity::Reading || self.status_is_kept() {
            return;
        }
        let Some(before) = self.status.strip_suffix(old) else {
            return;
        };
        let status = format!("{before}{new}").trim_end().to_string();
        if self.severity >= Severity::Warning {
            self.warn(status);
        } else {
            self.announce(status);
        }
    }

    /// Replaces the status line with a warning: a refused gesture, or a
    /// problem that fixed itself. It is not kept.
    pub fn warn(&mut self, status: impl Into<String>) {
        self.problem(Severity::Warning, status.into());
    }

    /// Replaces the status line with an error, and keeps it on screen until
    /// its cause is gone. An error of the same cause gives way to it.
    pub fn error(&mut self, cause: Cause, status: impl Into<String>) {
        self.problem(Severity::Alarm, status.into());
        self.keep(cause, Severity::Alarm, self.status.clone(), self.problem);
    }

    /// Replaces the status line with a warning that stays on screen until
    /// its cause is gone, as an error does but without its alarm.
    pub fn warn_kept(&mut self, cause: Cause, status: impl Into<String>) {
        self.problem(Severity::Warning, status.into());
        self.keep(cause, Severity::Warning, self.status.clone(), self.problem);
    }

    /// Keeps a warning on screen and leaves the status line alone, so a
    /// message already there can still be read.
    pub fn keep_warning(&mut self, cause: Cause, text: impl Into<String>) {
        let number = self.next_message();
        self.keep(cause, Severity::Warning, text.into(), number);
    }

    /// Keeps the problem that is message `number`, in place of any other of
    /// the same cause.
    fn keep(&mut self, cause: Cause, severity: Severity, text: String, number: u64) {
        self.kept.retain(|kept| kept.cause != cause);
        self.kept.push(KeptError {
            cause,
            severity,
            text,
            dismissible: !matches!(cause, Cause::AudioOutput | Cause::Graphics),
            number,
        });
    }

    /// Whether the status line is saying this kept problem.
    fn says(&self, kept: &KeptError) -> bool {
        self.severity == kept.severity && self.status == kept.text
    }

    /// Whether the status line is saying a kept problem, so its hover text
    /// lists them all.
    pub fn status_is_kept(&self) -> bool {
        self.kept.iter().any(|kept| self.says(kept))
    }

    /// The cause of a kept problem is gone. Returns whether one was kept. If
    /// it was also the latest message, the status line empties, so it does
    /// not go on saying `Error:` or `Warning:`.
    pub fn clear(&mut self, cause: Cause) -> bool {
        let Some(at) = self.kept.iter().position(|kept| kept.cause == cause) else {
            return false;
        };
        let kept = self.kept.remove(at);
        if self.says(&kept) {
            self.say(String::new());
        }
        true
    }

    /// The player pressed × on a kept error. A lost output and lost
    /// graphics have no ×.
    pub fn dismiss(&mut self, cause: Cause) {
        if !matches!(cause, Cause::AudioOutput | Cause::Graphics) {
            self.clear(cause);
        }
    }

    /// The problems kept on screen, oldest first.
    pub fn kept(&self) -> &[KeptError] {
        &self.kept
    }

    /// The kept problem the bar leads with: the most severe, then the newest.
    /// *Why:* a warning that arrives later must not hide a lost device.
    pub fn top_kept(&self) -> Option<&KeptError> {
        // Of equal elements, `max_by_key` returns the last, here the newest.
        self.kept.iter().max_by_key(|kept| kept.severity)
    }

    /// The problem for the bar's own field: [`top_kept`](Self::top_kept),
    /// unless the status line already says it, so the same text never shows
    /// twice.
    pub fn kept_field(&self) -> Option<&KeptError> {
        self.top_kept().filter(|kept| !self.says(kept))
    }

    /// All the kept problems, newest first, for hover text.
    pub fn kept_hover(&self) -> String {
        self.kept
            .iter()
            .rev()
            .map(|kept| labelled(kept.severity, &kept.text))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Starts again for a new patch, with its load notes as a warning, or with
    /// nothing if it has none. Only the kept problems stay: they are about the
    /// run, and each goes when its cause is gone.
    pub fn begin_patch(&mut self, notes: String) {
        let next = Self {
            kept: std::mem::take(&mut self.kept),
            messages: self.messages,
            unasked: self.unasked,
            ..Self::default()
        };
        *self = next;
        if !notes.is_empty() {
            self.warn(notes);
        }
    }

    /// Adds `more` to the end of the status line. If the line is a kept
    /// problem, the kept text grows with it, so the two still match.
    pub fn append(&mut self, more: &str) {
        self.canvas_hint = None;
        let (severity, status) = (self.severity, &self.status);
        if let Some(kept) = self
            .kept
            .iter_mut()
            .find(|kept| kept.severity == severity && &kept.text == status)
        {
            kept.text.push_str(more);
        }
        self.status.push_str(more);
    }

    /// Adds `more` to the end of the status line, and makes the line at
    /// least a warning.
    pub fn append_warning(&mut self, more: &str) {
        self.append(more);
        if self.severity < Severity::Warning {
            self.severity = Severity::Warning;
            self.problem = self.next_message();
        }
    }

    /// Takes the latest dropout count.
    pub fn note_dropouts(&mut self, count: u64, now: Instant) {
        self.dropouts.update(count, now);
    }

    /// The latest dropout count.
    pub fn dropout_count(&self) -> u64 {
        self.dropouts.count()
    }

    /// Red for [`DROPOUT_ALARM`] after the dropout count grows.
    pub fn dropout_severity(&self, now: Instant) -> Severity {
        self.dropouts.severity(now)
    }

    /// The input drift counts to show, if any.
    pub fn input_drift(&self) -> Option<(u64, u64)> {
        self.input_drift
    }

    /// Shows or hides the input drift warning.
    pub fn set_input_drift(&mut self, drift: Option<(u64, u64)>) {
        self.input_drift = drift;
    }

    /// Whether the stats bar says the output silenced bad samples.
    pub fn output_silenced(&self) -> bool {
        self.output_silenced
    }

    /// Whether the stats bar says the output clipped.
    pub fn output_clipped(&self) -> bool {
        self.output_clipped
    }

    /// Takes what the audio watcher last said about the output.
    pub fn set_output_warnings(&mut self, silenced: bool, clipped: bool) {
        self.output_silenced = silenced;
        self.output_clipped = clipped;
    }

    /// Notes whether the live-value table is full after a compile. Returns
    /// true only on entering the full state, so it is reported once, and
    /// again after the patch has gone back below the limit.
    pub fn live_values_full(&mut self, full: bool) -> bool {
        let entered = full && !self.live_values_full;
        self.live_values_full = full;
        entered
    }

    /// Returns true the first time a stopped recording is reported, and
    /// false after.
    pub fn recording_stopped(&mut self) -> bool {
        !std::mem::replace(&mut self.recording_failed, true)
    }
}

#[cfg(test)]
mod tests;
