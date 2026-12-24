//! Reading a lane of steps: the rules the stepping modules share
//! (`docs/design/p2-modules.md`, Multi-lane sequencer, Reading; Chord,
//! Reading).
//!
//! The [`StepReader`] turns the module's inputs into a [`Frame`]: where the
//! source is, with no lane length or division in it. Each lane has a
//! [`LaneEntry`] that turns the frame into the step it enters, if any, with
//! its own length, rate, and the division it entered with. Chord has one
//! lane; the multi-lane sequencer has four, each with its own [`Rate`].
//!
//! - **Phase, with no cable:** the source is the transport's position, in
//!   bars. A transport Reset goes to step 1, a jump lands on the step for its
//!   position, and a stopped transport holds the step.
//! - **A phase cable** drives the lane in every mode (ADR-0066). Its phase is
//!   wrapped into 0 to 1, and its cycles are counted both ways: a fall of more
//!   than 0.5 is one more, a rise of more than 0.5 one less
//!   (`docs/learn/phase-and-cycles.md`).
//! - **Clock** waits for its first clock; each clock then moves one step.
//! - **Select** plays step `floor(select × steps)`.
//!
//! In Phase and Select modes, `reset` makes the frame step 0. A reset stores
//! the source's place, so later counts are measured from it with the
//! division in use.

use kudelma_core::signal::EdgeDetector;

/// Where the step comes from, as the module's `read` setting picks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// The phase: the transport's bar with no cable.
    Phase,
    /// One step per clock.
    Clock,
    /// The `select` input picks the step.
    Select,
}

impl Source {
    /// The source a `read` value picks: 0 Phase, 1 Clock, 2 Select.
    pub(crate) fn from_value(value: f32) -> Self {
        match value.round() as i32 {
            1 => Self::Clock,
            2 => Self::Select,
            _ => Self::Phase,
        }
    }
}

/// What the reader is driven by on one frame: the source, unless a phase
/// cable overrides it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// The transport's position.
    Transport,
    /// A phase cable.
    Cable,
    /// The clock.
    Clock,
    /// The `select` input.
    Select,
}

/// One frame of the module's inputs, as the reader takes them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Input {
    /// The `read` setting.
    pub(crate) source: Source,
    /// True when a cable is in `phase`.
    pub(crate) cabled: bool,
    /// The cable's phase. Read only while `cabled`.
    pub(crate) phase: f32,
    /// The transport's position in bars, on this frame.
    pub(crate) bars: f64,
    /// True when the transport jumped on this frame: a reset or a time
    /// signature change.
    pub(crate) jumped: bool,
    /// The `clock` input.
    pub(crate) clock: f32,
    /// The `reset` input.
    pub(crate) reset: f32,
    /// The `select` input, finite: a non-finite value reads its port default
    /// before it gets here.
    pub(crate) select: f32,
}

/// Where the source is on one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Position {
    /// A phase source: `at` cycles (bars, or a cable's cycles plus its phase),
    /// counted from `origin`, the place of the last reset.
    Cycles {
        /// The place now.
        at: f64,
        /// The place of the last reset, 0 when none is stored.
        origin: f64,
    },
    /// The clock: true on a frame with a rising edge.
    Clock(bool),
    /// The `select` value, from 0 to 1.
    Select(f32),
}

/// One frame read: the position, and whether `reset` rose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    /// Where the source is.
    pub(crate) position: Position,
    /// True on a frame where `reset` rose.
    pub(crate) reset: bool,
}

/// Reads the source of a lane of steps. It holds what the rules need across
/// frames, and nothing that depends on a lane's length or division.
#[derive(Clone, Debug)]
pub(crate) struct StepReader {
    /// The mode of the last frame, `None` before the first.
    mode: Option<Mode>,
    /// A cable's whole cycles since it was plugged or reset.
    cycles: i64,
    /// A cable's last wrapped phase, `None` when the wrap test starts afresh.
    last_phase: Option<f32>,
    /// The place of the last reset in the current mode.
    origin: f64,
    /// Rising edges of `clock`.
    clock: EdgeDetector,
    /// Rising edges of `reset`.
    reset: EdgeDetector,
}

impl StepReader {
    /// A reader before its first frame.
    pub(crate) const fn new() -> Self {
        Self {
            mode: None,
            cycles: 0,
            last_phase: None,
            origin: 0.0,
            clock: EdgeDetector::new(),
            reset: EdgeDetector::new(),
        }
    }

    /// Reads one frame.
    pub(crate) fn frame(&mut self, input: Input) -> Frame {
        // The detectors see every frame, so a change of source is no edge.
        let clock = self.clock.rising(input.clock);
        let reset = self.reset.rising(input.reset);
        let mode = match (input.cabled, input.source) {
            (true, _) => Mode::Cable,
            (false, Source::Phase) => Mode::Transport,
            (false, Source::Clock) => Mode::Clock,
            (false, Source::Select) => Mode::Select,
        };
        if self.mode != Some(mode) {
            // A change of source starts the wrap test afresh, and a plugged
            // cable counts from its own phase.
            self.mode = Some(mode);
            self.cycles = 0;
            self.last_phase = None;
            self.origin = 0.0;
        }
        let position = match mode {
            Mode::Transport => {
                // The jump clears first, so a reset on its frame stores.
                if input.jumped {
                    self.origin = 0.0;
                }
                if reset {
                    self.origin = input.bars;
                }
                Position::Cycles {
                    at: input.bars,
                    origin: self.origin,
                }
            }
            Mode::Cable => {
                let phase = self.cable_phase(input.phase);
                // The reset applies after the wrap, so the frame is step 0.
                if reset {
                    self.cycles = 0;
                    self.origin = f64::from(phase);
                }
                Position::Cycles {
                    at: self.cycles as f64 + f64::from(phase),
                    origin: self.origin,
                }
            }
            Mode::Clock => Position::Clock(clock),
            Mode::Select => Position::Select(input.select.clamp(0.0, 1.0)),
        };
        Frame { position, reset }
    }

    /// The cable's phase wrapped into 0 to 1, counting its cycles. A phase
    /// that is not finite holds the last one.
    fn cable_phase(&mut self, phase: f32) -> f32 {
        if !phase.is_finite() {
            return self.last_phase.unwrap_or(0.0);
        }
        let wrapped = phase - phase.floor();
        // `floor` of a value just below 0 can round the difference up to 1.
        let wrapped = if wrapped >= 1.0 { 0.0 } else { wrapped };
        if let Some(last) = self.last_phase {
            if last - wrapped > 0.5 {
                self.cycles = self.cycles.saturating_add(1);
            } else if wrapped - last > 0.5 {
                self.cycles = self.cycles.saturating_sub(1);
            }
        }
        self.last_phase = Some(wrapped);
        wrapped
    }

    /// Back to before the first frame. Call it from `Module::reset`.
    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }
}

/// When a lane enters a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Enter {
    /// On every move of the count, so a lane of one step enters it again
    /// each time: Chord.
    OnCount,
    /// Only when the step number changes: a sequencer lane.
    OnStep,
}

/// How many steps a lane moves for each step of the shared count: `num`
/// steps when `num` is above 1, or one step every `den` steps
/// (`docs/design/p2-modules.md`, Multi-lane sequencer, Rate).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rate {
    /// Steps per step of the shared count: 1 to 4.
    num: u32,
    /// Steps of the shared count per step: 1 to 4. One of `num` and `den`
    /// is 1.
    den: u32,
}

impl Rate {
    /// One step per step of the shared count.
    pub(crate) const ONE: Self = Self { num: 1, den: 1 };

    /// The rates a lane can take, in the order of its choice list: ×¼, ×⅓,
    /// ×½, ×1, ×2, ×3, ×4.
    pub(crate) const CHOICES: [Self; 7] = [
        Self { num: 1, den: 4 },
        Self { num: 1, den: 3 },
        Self { num: 1, den: 2 },
        Self::ONE,
        Self { num: 2, den: 1 },
        Self { num: 3, den: 1 },
        Self { num: 4, den: 1 },
    ];

    /// The rate a stored choice picks. A value out of range or NaN gives ×1.
    pub(crate) fn from_value(value: f32) -> Self {
        let index = value.round();
        if (0.0..7.0).contains(&index) {
            Self::CHOICES[index as usize]
        } else {
            Self::ONE
        }
    }

    /// The step of the shared count that a lane's `count` at this rate
    /// falls in.
    const fn shared(self, count: i64) -> i64 {
        if self.num > 1 {
            count.div_euclid(self.num as i64)
        } else {
            count.saturating_mul(self.den as i64)
        }
    }

    /// Twelfths of a step of the shared count that one step of this rate
    /// lasts: a whole number for every rate.
    pub(crate) const fn twelfths(self) -> u64 {
        12 * self.den as u64 / self.num as u64
    }

    /// The lane's count at the place `at` measured from `origin`, with
    /// `division` steps of the shared count per cycle. Both are split into
    /// the shared step and its fraction, so a lane at any rate moves on the
    /// same frame as a lane at ×1 wherever the two meet.
    fn count(self, at: f64, origin: f64, division: u32) -> i64 {
        let d = f64::from(division);
        let (step, frac) = split(at * d);
        let (from, from_frac) = split(origin * d);
        if self.num > 1 {
            let n = i64::from(self.num);
            // `as` saturates, so no place panics.
            (step - from).saturating_mul(n) + (frac * f64::from(self.num)).floor() as i64
                - (from_frac * f64::from(self.num)).floor() as i64
        } else {
            let n = i64::from(self.den);
            step.div_euclid(n) - from.div_euclid(n)
        }
    }

    /// How much of its step a lane at this rate has passed at the place
    /// `at`, from 0 to 1, with `division` steps of the shared count per cycle.
    fn within(self, at: f64, division: u32) -> f64 {
        let (step, frac) = split(at * f64::from(division));
        if self.num > 1 {
            split(frac * f64::from(self.num)).1
        } else {
            let n = i64::from(self.den);
            (step.rem_euclid(n) as f64 + frac) / f64::from(self.den)
        }
    }
}

/// `x` as its whole part, rounded down, and what is left, from 0 to 1.
fn split(x: f64) -> (i64, f64) {
    let whole = x.floor();
    // `as` saturates, so no place panics.
    (whole as i64, x - whole)
}

/// One lane's place: the count and step it entered, and the division it
/// entered with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LaneEntry {
    /// When this lane enters a step.
    enter: Enter,
    /// The count when it last moved, `None` before the first step or while
    /// Clock mode waits.
    count: Option<i64>,
    /// The step playing, `None` before the first.
    step: Option<u32>,
    /// The division the count is judged with: the one in use at the last
    /// entry, so turning the knob waits for the next step.
    division: u32,
    /// The rate the count is judged with: the one in use at the last move.
    rate: Rate,
    /// In Select mode after a reset: the step `select` pointed at then. Step 0
    /// holds until it points elsewhere.
    held_select: Option<u32>,
    /// Clock mode: the clocks since the start or the last reset, from 0 at
    /// the first, `None` while it waits.
    clocks: Option<i64>,
    /// Clock mode: frames since the last clock.
    since: u64,
    /// Clock mode: frames between the last two clocks, `None` before the
    /// second.
    interval: Option<u64>,
    /// Clock mode: the steps between clocks a fast lane has taken since the
    /// last clock.
    sub: u32,
    /// Clock mode: frames since the lane last moved.
    moved: u64,
}

impl LaneEntry {
    /// A lane before its first step.
    pub(crate) const fn new(enter: Enter) -> Self {
        Self {
            enter,
            count: None,
            step: None,
            division: 1,
            rate: Rate::ONE,
            held_select: None,
            clocks: None,
            since: 0,
            interval: None,
            sub: 0,
            moved: 0,
        }
    }

    /// The step playing, `None` before the first step and while Clock mode
    /// waits.
    pub(crate) fn step(&self) -> Option<u32> {
        self.step
    }

    /// The count at the last move, `None` before the first step, in Select
    /// mode, and while Clock mode waits.
    pub(crate) fn count(&self) -> Option<i64> {
        self.count
    }

    /// The step this lane enters on `frame`, if any, with `steps` steps and
    /// `division` steps per cycle. Both are at least 1.
    pub(crate) fn frame(&mut self, frame: &Frame, steps: u32, division: u32) -> Option<u32> {
        self.frame_at(frame, steps, division, Rate::ONE)
    }

    /// The step this lane enters on `frame`, if any, with `steps` steps,
    /// `division` steps per cycle, and `rate`. A change of `division` or
    /// `rate` reaches the lane at its next move.
    pub(crate) fn frame_at(&mut self, frame: &Frame, steps: u32, division: u32, rate: Rate) -> Option<u32> {
        let steps = steps.max(1);
        let division = division.max(1);
        match frame.position {
            Position::Cycles { at, origin } => {
                self.leave_clock();
                let moved = frame.reset
                    || self
                        .count
                        .is_none_or(|count| self.rate.count(at, origin, self.division) != count);
                if !moved {
                    return None;
                }
                self.division = division;
                self.rate = rate;
                let count = rate.count(at, origin, division);
                self.held_select = None;
                self.move_to(count, Self::step_of(count, steps), frame.reset)
            }
            Position::Clock(tick) => self.clock(tick, frame.reset, steps, rate),
            Position::Select(value) => {
                self.leave_clock();
                let pointed = ((value * steps as f32) as u32).min(steps - 1);
                self.count = None;
                if frame.reset {
                    self.held_select = Some(pointed);
                    return self.enter_step(0, true);
                }
                match self.held_select {
                    Some(held) if held == pointed => None,
                    _ => {
                        self.held_select = None;
                        self.enter_step(pointed, false)
                    }
                }
            }
        }
    }

    /// Back to before the first step. Call it from `Module::reset`.
    pub(crate) fn reset(&mut self) {
        *self = Self::new(self.enter);
    }

    /// How much of the step playing has passed on `frame`, from 0 to 1, by
    /// the phase, or in Clock mode by the frames since the lane moved over
    /// the step's length, where 1 means the step has run its length and the
    /// clock is late. `None` in Select mode, before the first step, and
    /// in Clock mode before the second clock, when no step has a length.
    pub(crate) fn within(&self, frame: &Frame) -> Option<f64> {
        self.step?;
        match frame.position {
            Position::Cycles { at, .. } => Some(self.rate.within(at, self.division)),
            Position::Clock(_) => {
                let interval = self.interval? as f64;
                let length = interval * f64::from(self.rate.den) / f64::from(self.rate.num);
                Some((self.moved as f64 / length.max(1.0)).min(1.0))
            }
            Position::Select(_) => None,
        }
    }

    /// Forgets the clocks, as the lane reads another source: a later clock
    /// goes on from the count, and its interval is measured again.
    fn leave_clock(&mut self) {
        self.clocks = None;
        self.interval = None;
        self.sub = 0;
    }

    /// One frame in Clock mode: a clock lands the count on `clocks × num`,
    /// or `clocks / den` rounded down, and a fast lane moves through the
    /// steps between at equal parts of the last interval. An early clock
    /// cuts those short; a late one finds the lane on its last.
    fn clock(&mut self, tick: bool, reset: bool, steps: u32, rate: Rate) -> Option<u32> {
        if reset {
            self.count = None;
            self.step = None;
            self.held_select = None;
            self.clocks = None;
            self.interval = None;
        }
        self.since = self.since.saturating_add(1);
        self.moved = self.moved.saturating_add(1);
        if tick {
            self.held_select = None;
            if self.clocks.is_some() {
                self.interval = Some(self.since);
            }
            self.since = 0;
            // A lane that comes from another source keeps its count, and the
            // clock adds one step of the shared count to it.
            let clocks = match (self.clocks, self.count) {
                (Some(clocks), _) => clocks.saturating_add(1),
                (None, Some(count)) => self.rate.shared(count).saturating_add(1),
                (None, None) => 0,
            };
            self.clocks = Some(clocks);
            self.rate = rate;
            self.sub = 0;
            let count = if rate.num > 1 {
                clocks.saturating_mul(i64::from(rate.num))
            } else {
                clocks.div_euclid(i64::from(rate.den))
            };
            if self.count == Some(count) {
                return None;
            }
            self.moved = 0;
            return self.move_to(count, Self::step_of(count, steps), false);
        }
        let (Some(clocks), Some(interval)) = (self.clocks, self.interval) else {
            return None;
        };
        let num = self.rate.num;
        let next = self.sub + 1;
        if next >= num || self.since.saturating_mul(u64::from(num)) < interval.saturating_mul(u64::from(next)) {
            return None;
        }
        self.sub = next;
        self.moved = 0;
        let count = clocks.saturating_mul(i64::from(num)).saturating_add(i64::from(next));
        self.move_to(count, Self::step_of(count, steps), false)
    }

    /// The step of `count` in a lane of `steps`, counting below 0 too.
    fn step_of(count: i64, steps: u32) -> u32 {
        count.rem_euclid(i64::from(steps)) as u32
    }

    /// Moves the count to `count` on `step`, and says whether that enters it.
    fn move_to(&mut self, count: i64, step: u32, force: bool) -> Option<u32> {
        self.count = Some(count);
        match self.enter {
            Enter::OnCount => {
                self.step = Some(step);
                Some(step)
            }
            Enter::OnStep => self.enter_step(step, force),
        }
    }

    /// Enters `step` if it is not the step playing, or when `force` is set.
    fn enter_step(&mut self, step: u32, force: bool) -> Option<u32> {
        if !force && self.step == Some(step) {
            return None;
        }
        self.step = Some(step);
        Some(step)
    }
}

#[cfg(test)]
mod tests;
