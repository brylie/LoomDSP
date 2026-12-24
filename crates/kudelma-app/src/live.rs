//! Engine telemetry in the app (FR-VIS-04).
//!
//! [`Live`] keeps meter probes in step with the graph and with the meters on
//! screen ([`Live::sync`], called before every commit). [`Levels`] turns the
//! meter readings into falling levels on the telemetry thread (see
//! `monitor.rs`). [`ScopeTrace`] turns the samples of a scope probe into a
//! stable, triggered trace with a fitting vertical range, and the points the
//! canvas draws in the scope's tile (#62). See `docs/design/telemetry.md`
//! and `docs/design/panels.md`.

#[cfg(test)]
use kudelma_core::Telemetry;
use kudelma_core::{Controller, InputRef, MeterReading, OutputRef, ProbeId, ProbeKind, ScopeChunk};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::time::Instant;

/// Levels from -60 dB to 0 dB map to 0..1.
const FLOOR_DB: f32 = -60.0;

/// How fast a level falls, in level units per second. Levels rise at once
/// and fall over about a second, so short notes stay visible.
const RELEASE_PER_SECOND: f32 = 1.0;

/// Vertical ranges a scope picks from. Half-steps keep the trace large
/// without the range jumping on every frame.
const RANGES: [f32; 10] = [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0];

/// Meter probes, kept in step with the graph and with the meters on screen.
/// Lives on the UI thread, beside the `Controller`.
/// What an XY scope reads (panel-widgets.md, XY scope).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XySource {
    /// Two outputs, one pair per frame.
    Ports {
        /// The output drawn across.
        x: OutputRef,
        /// The output drawn up.
        y: OutputRef,
        /// The input that feeds `y`, if the module has one at its port.
        y_input: Option<InputRef>,
    },
    /// The module's own state, from a state probe.
    State(kudelma_core::ModuleId),
}

impl XySource {
    /// The key its probe is kept under: the input that feeds `y` does not
    /// change which probe it is.
    fn key(self) -> XyKey {
        match self {
            Self::Ports { x, y, .. } => XyKey::Ports(x, y),
            Self::State(module) => XyKey::State(module),
        }
    }
}

/// What a probe for an XY scope is kept under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum XyKey {
    /// Two outputs.
    Ports(OutputRef, OutputRef),
    /// A module's state.
    State(kudelma_core::ModuleId),
}

#[derive(Default)]
pub struct Live {
    activity: bool,
    meters: BTreeMap<OutputRef, ProbeId>,
    /// Scope probes, for the scopes on screen.
    scopes: BTreeMap<OutputRef, ProbeId>,
    /// Paired probes and state probes, for the XY scopes on screen, by what
    /// they read.
    pairs: BTreeMap<XyKey, ProbeId>,
    /// Meter probes on what no output carries: what an audio output module
    /// plays, for the meter in its port row (module-faces.md, The meter in a
    /// port row), and the transport's phases, for the phase rings on screen
    /// that read them (A probe on the transport's phases).
    others: BTreeMap<kudelma_core::ProbeTarget, ProbeId>,
}

impl Live {
    /// No probes until something asks for them, and activity off.
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Probes as the app starts them: activity on, the default
    /// (`docs/design/panels.md`, Signal activity on ports).
    pub fn showing_activity() -> Self {
        Self {
            activity: true,
            ..Self::default()
        }
    }

    /// Probes with activity on or off, as the player's saved setting says.
    pub fn with_activity(on: bool) -> Self {
        Self {
            activity: on,
            ..Self::default()
        }
    }

    /// Turns metering of every connected output on or off. Call
    /// [`Live::sync`] and commit after.
    pub fn set_activity(&mut self, on: bool) {
        self.activity = on;
    }

    /// The meter probe on an output, if it has one.
    pub fn probe(&self, output: OutputRef) -> Option<ProbeId> {
        self.meters.get(&output).copied()
    }

    /// The meter probes that show activity: those on outputs with a cable,
    /// while activity is on.
    pub fn activity_probes(&self) -> impl Iterator<Item = ProbeId> + '_ {
        let on = self.activity;
        self.meters.values().copied().filter(move |_| on)
    }

    /// The output a meter probe reads.
    pub fn output_of(&self, probe: ProbeId) -> Option<OutputRef> {
        self.meters.iter().find(|(_, p)| **p == probe).map(|(&o, _)| o)
    }

    /// The scope probe on an output, if it has one.
    pub fn scope_probe(&self, output: OutputRef) -> Option<ProbeId> {
        self.scopes.get(&output).copied()
    }

    /// The paired probe on two outputs, if it has one.
    #[cfg(test)]
    pub fn pair_probe(&self, x: OutputRef, y: OutputRef) -> Option<ProbeId> {
        self.pairs.get(&XyKey::Ports(x, y)).copied()
    }

    /// The probe an XY scope reads, if it has one: a paired probe on two
    /// outputs, or a state probe on a module.
    pub fn xy_probe(&self, source: XySource) -> Option<ProbeId> {
        self.pairs.get(&source.key()).copied()
    }

    /// Brings the paired probes and state probes in line with the graph and
    /// with `wanted`, what each XY scope on screen reads. Call it before
    /// [`Controller::commit`], as [`Live::sync`].
    pub fn sync_pairs(&mut self, controller: &mut Controller, wanted: &[XySource]) {
        let stale: Vec<XyKey> = self
            .pairs
            .iter()
            .filter(|(key, probe)| {
                !wanted.iter().any(|source| source.key() == **key) || !controller.has_probe_pair(**probe)
            })
            .map(|(&key, _)| key)
            .collect();
        for key in stale {
            if let Some(probe) = self.pairs.remove(&key) {
                // Already gone if its module was removed.
                let _ = controller.remove_probe(probe);
            }
        }
        for &source in wanted {
            if self.pairs.contains_key(&source.key()) {
                continue;
            }
            let probe = match source {
                XySource::Ports { x, y, y_input } => controller.add_probe_pair(x, y, y_input),
                XySource::State(module) => controller.add_state_probe(module),
            };
            if let Ok(probe) = probe {
                self.pairs.insert(source.key(), probe);
            }
        }
    }

    /// The probes this `Live` still owns: meters, then scopes, then what
    /// no output carries.
    pub fn probes(&self) -> impl Iterator<Item = ProbeId> + '_ {
        self.meters
            .values()
            .chain(self.scopes.values())
            .chain(self.others.values())
            .copied()
    }

    /// The meter probe on `target`, an output or not, if it has one.
    pub fn meter_probe(&self, target: kudelma_core::ProbeTarget) -> Option<ProbeId> {
        match target.output() {
            Some(output) => self.probe(output),
            None => self.other_probe(target),
        }
    }

    /// The meter probe on a transport phase or on what an audio output
    /// module plays, if it has one.
    pub fn other_probe(&self, target: kudelma_core::ProbeTarget) -> Option<ProbeId> {
        self.others.get(&target).copied()
    }

    /// The probes on what no output carries, for the telemetry thread's
    /// list of meters.
    pub fn other_probes(&self) -> impl Iterator<Item = ProbeId> + '_ {
        self.others.values().copied()
    }

    /// Brings the probes on what no output carries in line with `wanted`.
    /// Call it before [`Controller::commit`], as [`Live::sync`].
    pub fn sync_others(&mut self, controller: &mut Controller, wanted: &BTreeSet<kudelma_core::ProbeTarget>) {
        let stale: Vec<_> = self
            .others
            .iter()
            .filter(|(target, probe)| !wanted.contains(target) || controller.probe(**probe).is_none())
            .map(|(&target, _)| target)
            .collect();
        for target in stale {
            if let Some(probe) = self.others.remove(&target) {
                let _ = controller.remove_probe(probe);
            }
        }
        for &target in wanted {
            if self.others.contains_key(&target) {
                continue;
            }
            if let Ok(probe) = controller.add_probe(target, ProbeKind::Meter) {
                self.others.insert(target, probe);
            }
        }
    }

    /// True if any probe is active, so telemetry may arrive.
    #[cfg(test)]
    pub fn has_probes(&self) -> bool {
        !self.meters.is_empty() || !self.scopes.is_empty()
    }

    /// Brings the scope probes in line with the graph and with `wanted`,
    /// the outputs of scopes on screen. Call it before
    /// [`Controller::commit`], as [`Live::sync`].
    pub fn sync_scopes(&mut self, controller: &mut Controller, wanted: &BTreeSet<OutputRef>) {
        keep_probes(&mut self.scopes, controller, wanted, ProbeKind::Scope);
    }

    /// Brings the probes in line with the graph and with `wanted`, the
    /// outputs of meters on screen. Call it before [`Controller::commit`],
    /// so the changes take effect together.
    ///
    /// Probes whose module was removed are forgotten. With activity on,
    /// every output that has a cable gets a meter too.
    pub fn sync(&mut self, controller: &mut Controller, wanted: &BTreeSet<OutputRef>) {
        let mut wanted = wanted.clone();
        if self.activity {
            wanted.extend(controller.graph().cables().map(|(from, _)| from));
        }
        keep_probes(&mut self.meters, controller, &wanted, ProbeKind::Meter);
    }
}

/// Removes the probes in `probes` that are not wanted or whose module is
/// gone, and adds one of `kind` for each wanted output that has none.
fn keep_probes(
    probes: &mut BTreeMap<OutputRef, ProbeId>,
    controller: &mut Controller,
    wanted: &BTreeSet<OutputRef>,
    kind: ProbeKind,
) {
    let stale: Vec<OutputRef> = probes
        .iter()
        .filter(|(output, probe)| !wanted.contains(output) || controller.probe(**probe).is_none())
        .map(|(&output, _)| output)
        .collect();
    for output in stale {
        if let Some(probe) = probes.remove(&output) {
            // Already gone if its module was removed.
            let _ = controller.remove_probe(probe);
        }
    }
    for &output in wanted {
        if probes.contains_key(&output) || controller.graph().node(output.module).is_none() {
            continue;
        }
        if let Ok(probe) = controller.add_probe(output, kind) {
            probes.insert(output, probe);
        }
    }
}

/// The level of one meter probe.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Level {
    /// RMS level, 0..1.
    pub rms: f32,
    /// Peak level, 0..1. Never below `rms`.
    pub peak: f32,
    /// Normalised RMS and peak of the right channel, if stereo.
    pub right: Option<(f32, f32)>,
    /// The newest reading's last sample, signed, as it is: where a face's
    /// dot or hand sits (module-faces.md, The probe's reading).
    pub last: f32,
}

#[derive(Default)]
struct Tracked {
    /// Highest peak since the last drain.
    peak: f32,
    /// Sum of squares and frame count since the last drain. A block can be
    /// shorter than one cycle of the signal, so the RMS is taken over every
    /// frame since the last drain, not as the loudest block.
    squares: f64,
    frames: u64,
    right_peak: f32,
    right_squares: f64,
    right_frames: u64,
    stereo: bool,
    level: Level,
    /// The newest reading's last sample.
    last: f32,
    /// When the last reading arrived.
    heard: Option<Instant>,
}

/// Meter levels from the telemetry queues. Lives on the telemetry thread.
#[derive(Default)]
pub struct Levels {
    meters: HashMap<ProbeId, Tracked>,
    last: Option<Instant>,
}

impl Levels {
    /// The level of a probe, if any reading has arrived for it.
    #[cfg(test)]
    pub fn get(&self, probe: ProbeId) -> Option<Level> {
        self.meters.get(&probe).map(|m| m.level)
    }

    /// Every probe's level.
    pub fn all(&self) -> impl Iterator<Item = (ProbeId, Level)> + '_ {
        self.meters.iter().map(|(&p, m)| (p, m.level))
    }

    /// Takes all waiting telemetry and updates the levels, for tests. The
    /// telemetry thread drains the queues itself (`monitor.rs`).
    #[cfg(test)]
    pub fn drain(&mut self, telemetry: &mut Telemetry, now: Instant) {
        let readings: Vec<MeterReading> = telemetry.meters().collect();
        telemetry.scope().for_each(drop);
        self.update(&readings, now);
    }

    /// Takes meter readings and updates the levels. Levels fall with the
    /// time since the last call, so the call rate does not change them. A
    /// probe that has been silent at level 0 for two seconds is forgotten.
    pub fn update(&mut self, readings: &[MeterReading], now: Instant) {
        for reading in readings {
            let meter = self.meters.entry(reading.probe).or_default();
            meter.peak = meter.peak.max(reading.peak);
            meter.squares += f64::from(reading.rms).powi(2) * f64::from(reading.frames);
            meter.frames += u64::from(reading.frames);
            meter.stereo = reading.right.is_some();
            if let Some((peak, rms)) = reading.right {
                meter.right_peak = meter.right_peak.max(peak);
                meter.right_squares += f64::from(rms).powi(2) * f64::from(reading.frames);
                meter.right_frames += u64::from(reading.frames);
            }
            meter.last = reading.last;
            meter.heard = Some(now);
        }

        let dt = self.last.map_or(0.0, |last| (now - last).as_secs_f32()).min(0.25);
        self.last = Some(now);
        for meter in self.meters.values_mut() {
            let window_rms = if meter.frames > 0 {
                (meter.squares / meter.frames as f64).sqrt() as f32
            } else {
                0.0
            };
            let rms = decay(meter.level.rms, normalise(window_rms), dt);
            let peak = decay(meter.level.peak, normalise(meter.peak), dt).max(rms);
            let right = meter.stereo.then(|| {
                let previous = meter.level.right.unwrap_or_default();
                let window = if meter.right_frames > 0 {
                    (meter.right_squares / meter.right_frames as f64).sqrt() as f32
                } else {
                    0.0
                };
                let rms = decay(previous.0, normalise(window), dt);
                let peak = decay(previous.1, normalise(meter.right_peak), dt).max(rms);
                (rms, peak)
            });
            meter.level = Level {
                rms,
                peak,
                right,
                last: meter.last,
            };
            meter.peak = 0.0;
            meter.squares = 0.0;
            meter.frames = 0;
            meter.right_peak = 0.0;
            meter.right_squares = 0.0;
            meter.right_frames = 0;
        }
        self.meters.retain(|_, m| {
            m.level.peak > 0.0
                || m.level.right.is_some_and(|(_, peak)| peak > 0.0)
                || m.heard
                    .is_some_and(|heard| now - heard < std::time::Duration::from_secs(2))
        });
    }
}

/// Recent samples of one probe, in order, with gaps detected.
struct History {
    samples: VecDeque<f32>,
    capacity: usize,
    /// Engine frame of the next expected sample.
    next: Option<u64>,
}

impl History {
    fn new(capacity: usize) -> Self {
        Self {
            samples: VecDeque::with_capacity(capacity),
            capacity,
            next: None,
        }
    }

    /// Appends samples that start at engine frame `frame`. If chunks were
    /// lost in between, the old samples are dropped: splicing across a gap
    /// would draw a step that is not in the signal.
    fn push(&mut self, frame: u64, samples: &[f32]) {
        if self.next.is_some_and(|next| next != frame) {
            self.samples.clear();
        }
        self.next = Some(frame + samples.len() as u64);
        self.samples.extend(samples);
        let excess = self.samples.len().saturating_sub(self.capacity);
        self.samples.drain(..excess);
    }
}

/// Which edge starts a scope's trace (`docs/design/panels.md`, Scope module,
/// Trigger).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Slope {
    /// The signal crosses the level going up.
    #[default]
    Rising,
    /// The signal crosses the level going down.
    Falling,
}

impl Slope {
    /// The slope a scope module's `slope` parameter asks for.
    pub fn from_param(slope: f32) -> Self {
        if slope >= 0.5 { Self::Falling } else { Self::Rising }
    }
}

/// Where a scope's trace starts: the level an edge must cross
/// (`docs/design/panels.md`, Scope module, Trigger).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trigger {
    /// Halfway between the lowest and highest sample in the history, so
    /// signals with an offset trigger too.
    Auto,
    /// A fixed level. If no edge crosses it, the trace runs free.
    Level(f32),
}

impl Trigger {
    /// The trigger a scope module's `auto` and `level` parameters ask for.
    pub fn from_params(auto: f32, level: f32) -> Self {
        if auto >= 0.5 { Self::Auto } else { Self::Level(level) }
    }
}

/// A triggered oscilloscope trace for one scope probe (FR-VIS-02).
///
/// Push every [`ScopeChunk`] of the probe, then call [`ScopeTrace::update`]
/// once per frame with the window to show and the trigger.
pub struct ScopeTrace {
    history: History,
    /// Samples to draw. A triggered trace has one window plus two samples,
    /// from the sample before the trigger, so after the shift by `offset`
    /// its line reaches past both edges of the frame. A free-running trace
    /// has one window plus one sample, which spans the frame exactly.
    pub trace: Vec<f32>,
    /// How far the trigger lies past `trace[0]`, as a fraction of a sample.
    /// Shift the drawing left by this much, so the wave stays still even when
    /// its period is not a whole number of samples.
    pub offset: f32,
    /// Samples across the full width.
    pub span: f32,
    /// Value at the top edge. The bottom edge is `-range`.
    pub range: f32,
    /// True if the last update found a trigger. Otherwise the trace is the
    /// latest window ("free run").
    pub triggered: bool,
}

impl ScopeTrace {
    /// A trace that keeps one second of history at this sample rate: enough
    /// for long windows and some room to look back for a trigger.
    pub fn new(sample_rate: f32) -> Self {
        Self {
            history: History::new((sample_rate as usize).max(8192)),
            trace: Vec::new(),
            offset: 0.0,
            span: 1.0,
            range: 1.0,
            triggered: false,
        }
    }

    /// Adds a chunk from the probe.
    pub fn push(&mut self, chunk: &ScopeChunk) {
        self.history.push(chunk.frame, chunk.samples());
    }

    /// Fills the trace with `window` samples from the latest trigger.
    pub fn update(&mut self, window: usize, trigger: Trigger, slope: Slope) {
        let window = window.max(1);
        let samples = self.history.samples.make_contiguous();
        self.span = window as f32;
        self.trace.clear();
        if samples.is_empty() {
            self.triggered = false;
            return;
        }
        match find_trigger(samples, window, trigger, slope) {
            Some(position) => {
                let start = position.floor() as usize;
                self.offset = position - start as f32;
                self.trace
                    .extend_from_slice(&samples[start..(start + window + 2).min(samples.len())]);
                self.triggered = true;
            }
            None => {
                // Free run: the latest window.
                let start = samples.len().saturating_sub(window + 1);
                self.offset = 0.0;
                self.trace.extend_from_slice(&samples[start..]);
                self.triggered = false;
            }
        }
        let peak = self.trace.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        self.range = pick_range(self.range, peak);
    }

    /// What the canvas draws of the last [`ScopeTrace::update`]
    /// (`docs/design/panels.md`, Drawing the scope trace). With `full`
    /// (the Full step), the points across the frame, shifted left by
    /// [`ScopeTrace::offset`] so a periodic wave holds still. Otherwise
    /// (the Reduced step) only the level, for a flat line, in 256 steps so a
    /// level that looks the same is the same.
    ///
    /// More than [`kudelma_canvas::MAX_TRACE_POINTS`] samples are reduced by
    /// groups, keeping the lowest and highest sample of each in time order,
    /// so a one-sample trigger always shows (ADR-0007). The first and last
    /// samples are kept too, with room left for them, so the reduced line
    /// still reaches past both edges of the frame: a group's lowest and
    /// highest can both lie inside it, as in a constant last group.
    ///
    /// Every point has a finite x and y (`docs/design/panels.md`, Drawing
    /// the scope trace, Values that are not finite). A NaN sample has no
    /// value, so it adds no point, and the line joins the samples on each
    /// side. A group of only NaN adds none. An infinite sample is pinned to
    /// the frame's edge by the clamp, as any value past the range is.
    pub fn canvas_trace(&self, full: bool) -> kudelma_canvas::Trace {
        let peak = self.trace.iter().fold(f32::NAN, |peak, x| peak.max(x.abs()));
        if peak.is_nan() {
            return kudelma_canvas::Trace {
                invalid: !self.trace.is_empty(),
                ..Default::default()
            };
        }
        let level = (normalise(peak) * 255.0).round() / 255.0;
        if !full {
            return kudelma_canvas::Trace {
                level,
                ..kudelma_canvas::Trace::default()
            };
        }
        let point = |i: usize| {
            let x = (i as f32 - self.offset) / self.span;
            [x, (self.trace[i] / self.range).clamp(-1.0, 1.0)]
        };
        let n = self.trace.len();
        let max = kudelma_canvas::MAX_TRACE_POINTS;
        let has_value = |&i: &usize| !self.trace[i].is_nan();
        let points = if n <= max {
            (0..n).filter(has_value).map(point).collect()
        } else {
            // Two points a group, and two left for the first and last
            // samples, so the total stays within `max`.
            let group = n.div_ceil((max - 2) / 2);
            let mut kept: Vec<usize> = Vec::with_capacity(max);
            // Keeps sample `i` unless it is already kept, so x keeps
            // rising.
            let mut keep = |i: usize| {
                if kept.last().is_none_or(|&last| i > last) {
                    kept.push(i);
                }
            };
            // The first and last samples that have a value: a NaN adds no
            // point.
            if let Some(first) = (0..n).find(has_value) {
                keep(first);
            }
            for start in (0..n).step_by(group) {
                let end = (start + group).min(n);
                let mut values = (start..end).filter(has_value);
                let Some(first) = values.next() else { continue };
                let (low, high) = values.fold((first, first), |(lo, hi), i| {
                    let v = self.trace[i];
                    (
                        if v < self.trace[lo] { i } else { lo },
                        if v > self.trace[hi] { i } else { hi },
                    )
                });
                keep(low.min(high));
                keep(low.max(high));
            }
            if let Some(last) = (0..n).rev().find(has_value) {
                keep(last);
            }
            kept.into_iter().map(point).collect()
        };
        kudelma_canvas::Trace {
            points,
            level,
            ..Default::default()
        }
    }
}

/// Peak to level: -60 dB and below is 0, 0 dB (1.0, or 10 V) and above is 1.
pub(crate) fn normalise(peak: f32) -> f32 {
    if peak <= 0.0 {
        return 0.0;
    }
    ((kudelma_dsp::decibels::gain_to_db(peak) - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
}

/// Level to dB, the inverse of [`normalise`]: 0 is -60 dB, 1 is 0 dB.
pub fn position_db(level: f32) -> f32 {
    FLOOR_DB + level.clamp(0.0, 1.0) * -FLOOR_DB
}

/// Rises at once, falls at [`RELEASE_PER_SECOND`].
fn decay(level: f32, target: f32, dt: f32) -> f32 {
    let fallen = level - RELEASE_PER_SECOND * dt;
    let next = target.max(fallen);
    if next < 0.001 { 0.0 } else { next }
}

/// The latest edge of `slope` through the trigger level that still has
/// `window + 2` samples from the sample before it, as a sample position
/// with a fraction.
///
/// With [`Trigger::Auto`] the level is halfway between the lowest and
/// highest sample in the history, so signals with an offset (envelopes,
/// pitch) trigger too. An edge counts only if the signal was clearly on the
/// far side of the level before it (hysteresis of a tenth of the swing in the
/// history), so noise on a slow edge cannot trigger twice. Returns `None` for
/// a flat signal or when no edge is found.
///
/// A NaN never makes a crossing, since a comparison with it is false. A
/// crossing whose fraction is not finite, which an infinity next to it can
/// give, counts as no trigger, so the trace runs free and no point gets a NaN
/// x (`docs/design/panels.md`, Drawing the scope trace, Values that are not
/// finite).
///
/// A falling edge is a rising edge of the signal turned upside down, so both
/// slopes share one search.
fn find_trigger(samples: &[f32], window: usize, trigger: Trigger, slope: Slope) -> Option<f32> {
    let n = samples.len();
    // A start that leaves `window + 2` samples, so the line still reaches
    // the right edge after the shift by the trigger's fraction.
    let last_start = n.checked_sub(window + 2)?;
    let sign = match slope {
        Slope::Rising => 1.0,
        Slope::Falling => -1.0,
    };
    let at = |i: usize| sign * samples[i];
    // Level from the whole history (about a second), so that a slow signal
    // still has a full cycle in it.
    let (low, high) = samples.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &x| {
        (lo.min(sign * x), hi.max(sign * x))
    });
    let swing = high - low;
    if swing.is_nan() || swing <= 1e-6 {
        return None;
    }
    let level = match trigger {
        Trigger::Auto => low + swing * 0.5,
        Trigger::Level(level) => sign * level,
    };
    // Hysteresis of a tenth of the swing, but never as deep as the far end of
    // the signal: a fixed level near that end must still arm.
    let arm = level - (swing * 0.1).min((level - low) * 0.5);

    // Walk back from the newest possible start. A crossing between i - 1 and
    // i is accepted once, walking further back, the signal dips below the
    // arm level. If it rises to the trigger level first, that crossing was
    // a wiggle on the edge, and the search goes on.
    let mut candidate: Option<usize> = None;
    for i in (1..=last_start + 1).rev() {
        let (before, now) = (at(i - 1), at(i));
        if let Some(found) = candidate {
            if now < arm {
                let fraction = (level - at(found - 1)) / (at(found) - at(found - 1));
                return fraction.is_finite().then_some((found - 1) as f32 + fraction);
            }
            if now >= level {
                candidate = None;
            }
        }
        if candidate.is_none() && before < level && now >= level {
            candidate = Some(i);
        }
    }
    None
}

/// The smallest range in [`RANGES`] that fits `peak`. It grows at once but
/// shrinks only when the signal uses less than 40% of the range, so it does
/// not flicker between two steps.
fn pick_range(current: f32, peak: f32) -> f32 {
    let fit = RANGES
        .iter()
        .copied()
        .find(|&r| r >= peak)
        .unwrap_or(RANGES[RANGES.len() - 1]);
    if fit > current || peak < current * 0.4 {
        fit
    } else {
        current
    }
}

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod tests;
