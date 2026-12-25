//! The picking that Selector and the Distributor share: which of up to eight
//! places is chosen, by a trigger, a value, or at random, and the linear fade
//! of each place's gain. Spec: `docs/design/p2-modules.md`, Selector, and
//! `docs/design/routing.md`, Distributor.

use super::ramp;
use crate::rand::{Streams, seed_from};
use kudelma_core::signal::EdgeDetector;
use kudelma_core::{
    DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, LampCells, LampLit, LampWords,
    LampsDraw, Param,
};
use kudelma_dsp::random::Rng;

/// The most places a picker chooses between.
pub(crate) const PLACES: usize = 8;

/// The display values a picker's module shows on its lamp column, with
/// `places` naming what it picks: "input" or "output" (module-faces.md,
/// The lamp column).
pub(crate) const fn displays(picked: &'static str, from: &'static str) -> [DisplaySpec; 3] {
    const fn place(name: &'static str, label: &'static str, description: &'static str) -> DisplaySpec {
        DisplaySpec {
            name,
            label,
            description,
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: PLACES as f32,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        }
    }
    [
        place("picked", "Picked", picked),
        place("fading", "Fading from", from),
        DisplaySpec {
            name: "mix",
            label: "Mix",
            description: "How far the fade to the one picked has gone, from 0 to 1; 1 when no fade runs.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 1.0,
                unit: "",
                format: DisplayFormat::Number { decimals: 2 },
            },
            text: None,
        },
    ]
}

/// The lamp column of a picker's module, beside its `outputs` or its
/// inputs from `first`: lit for the place picked, and two in part during
/// a fade (module-faces.md, The lamp column).
pub(crate) const fn face(outputs: bool, first: usize, noun: &'static str, verb: &'static str) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::Lamps,
        handles: &[],
        reads: &["picked", "fading", "mix"],
        mode: Some("mode"),
        draws: FaceDraw::Lamps(LampsDraw {
            outputs,
            first,
            cells: LampCells::Count("count"),
            lit: LampLit::Port("picked"),
            fade: Some(("fading", "mix")),
            noun,
            words: LampWords::Port(verb),
            off: None,
            names: false,
        }),
    }
}

/// How a picker chooses.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Mode {
    Step,
    Select,
    Random,
}

impl Mode {
    /// The mode a value of the `mode` parameter names.
    pub(crate) fn from_value(value: f32) -> Self {
        match value.round() as i32 {
            1 => Self::Select,
            2 => Self::Random,
            _ => Self::Step,
        }
    }
}

/// Where a module's picking parameters sit, so one picker serves two
/// descriptors whose parameters have the same meaning.
#[derive(Clone, Copy)]
pub(crate) struct PickerParams {
    pub(crate) mode: usize,
    pub(crate) count: usize,
    pub(crate) fade: usize,
    pub(crate) repeats: usize,
    pub(crate) seed: usize,
}

/// The modulated picking parameters for one block.
#[derive(Clone, Copy)]
pub(crate) struct PickerBlock<'a> {
    pub(crate) mode: Param<'a>,
    pub(crate) count: Param<'a>,
    pub(crate) fade: Param<'a>,
    pub(crate) repeats: Param<'a>,
    pub(crate) seed: Param<'a>,
}

/// The state of one picker: the chosen place, the wait after a start or a
/// reset, the random stream, and each place's gain.
#[derive(Clone)]
pub(crate) struct Picker {
    params: PickerParams,
    /// The owning module's streams: Selector and the Distributor each draw
    /// from their own key (p2-modules.md, rule 1).
    streams: &'static Streams,
    mode: Mode,
    count: usize,
    fade: f32,
    allow_repeats: bool,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the stream last started from: the modulated seed while an
    /// assignment is active, otherwise the base.
    active: u32,
    rng: Rng,
    /// Voice identity; stereo sides deliberately share a stream.
    voice: usize,
    /// The place chosen now, from 0.
    current: usize,
    /// True after a start or a reset, until the next `step`, which stays on
    /// place 1 in Step mode, so a clock that arrives after a reset plays it.
    waiting: bool,
    /// Each place's gain, moving linearly toward 1 for the chosen place and 0
    /// for the others.
    pub(crate) gains: [f32; PLACES],
    /// The sum of `gains` after the last frame.
    pub(crate) total: f32,
    step: EdgeDetector,
    reset: EdgeDetector,
    sample_rate: f32,
}

impl Picker {
    /// A picker with every parameter at its default, on place 1, drawing from
    /// `streams`.
    pub(crate) fn new(params: PickerParams, streams: &'static Streams, sample_rate: f32) -> Self {
        Self {
            params,
            streams,
            mode: Mode::Step,
            count: 4,
            fade: 0.005,
            allow_repeats: false,
            seed: 1,
            active: 1,
            rng: streams.rng(1, 0, 0),
            voice: 0,
            current: 0,
            waiting: true,
            gains: Self::on_place_one(),
            total: 1.0,
            step: EdgeDetector::new(),
            reset: EdgeDetector::new(),
            sample_rate,
        }
    }

    /// Gains with only place 1 open.
    fn on_place_one() -> [f32; PLACES] {
        let mut gains = [0.0; PLACES];
        gains[0] = 1.0;
        gains
    }

    /// The random stream for `seed`. The stereo channel stays out of it, so both
    /// sides of a stereo signal make the same picks (ADR-0036).
    fn stream_from(&self, seed: u32, voice: usize) -> Rng {
        self.streams.rng(seed, voice * 2, 0)
    }

    /// A count from a value of the `count` parameter.
    fn count_from(value: f32) -> usize {
        value.round().clamp(2.0, PLACES as f32) as usize
    }

    /// A random place of the first `count`. Avoid takes one number from one
    /// fewer choices and steps over the current place, so it uses one draw per
    /// pick and can never repeat.
    fn pick(&mut self, count: usize, allow_repeats: bool) -> usize {
        let draw = self.rng.draw();
        if allow_repeats {
            (draw * count as f32) as usize
        } else {
            let pick = (draw * (count - 1) as f32) as usize;
            if pick >= self.current { pick + 1 } else { pick }
        }
    }

    /// Restarts the stream for a new voice, once per block.
    pub(crate) fn set_voice(&mut self, voice: usize) {
        if self.voice != voice {
            self.voice = voice;
            self.rng = self.stream_from(self.active, self.voice);
        }
    }

    /// Moves one frame on: takes the `reset` and `step` edges and the
    /// `select` value, then moves each gain one step of the fade.
    pub(crate) fn frame(&mut self, block: &PickerBlock<'_>, i: usize, step: f32, select: f32, reset: f32) {
        let next = block.seed.map_or(i, self.seed, seed_from);
        if next != self.active {
            self.active = next;
            self.rng = self.stream_from(next, self.voice);
        }
        let mode = block.mode.map_or(i, self.mode, Mode::from_value);
        let count = block.count.map_or(i, self.count, Self::count_from);
        // A reset comes before a step on the same frame, so the step is the
        // one that finds the wait, or takes the first random pick.
        if self.reset.rising(reset) {
            self.rng = self.stream_from(self.active, self.voice);
            self.current = 0;
            self.waiting = true;
        }
        // Before the step, so a step on the frame `count` drops goes from the
        // last place now in use.
        self.current = self.current.min(count - 1);
        if self.step.rising(step) {
            match mode {
                Mode::Step if self.waiting => self.waiting = false,
                Mode::Step => self.current = (self.current + 1) % count,
                Mode::Random => {
                    self.waiting = false;
                    let allow = block.repeats.map_or(i, self.allow_repeats, |v| v >= 0.5);
                    self.current = self.pick(count, allow);
                }
                Mode::Select => {}
            }
        }
        // `clamp` passes NaN, and a bad value holds the current place.
        if mode == Mode::Select && select.is_finite() {
            self.current = (select.clamp(0.0, 1.0) * count as f32) as usize;
        }
        self.current = self.current.min(count - 1);

        let most = ramp::most_per_frame(block.fade.at_or(i, self.fade), self.sample_rate);
        let mut total = 0.0;
        for (place, gain) in self.gains.iter_mut().enumerate() {
            let target = if place == self.current { 1.0 } else { 0.0 };
            ramp::toward(gain, target, most);
            total += *gain;
        }
        self.total = total;
    }

    /// Takes a parameter change. Returns false for a parameter that is not a
    /// picking one.
    pub(crate) fn set_param(&mut self, index: usize, value: f32) -> bool {
        let p = self.params;
        if index == p.mode {
            self.mode = Mode::from_value(value);
        } else if index == p.count {
            self.count = Self::count_from(value);
        } else if index == p.fade {
            self.fade = value;
        } else if index == p.repeats {
            self.allow_repeats = value >= 0.5;
        } else if index == p.seed {
            self.seed = seed_from(value);
            self.active = self.seed;
            self.rng = self.stream_from(self.seed, self.voice);
        } else {
            return false;
        }
        true
    }

    /// Writes the face's three display values: the place in use, the place
    /// a fade leaves, and how far the fade has gone (module-faces.md, The
    /// lamp column). The place a fade leaves is the loudest other place
    /// still sounding, so a new pick in the middle of a fade shows the two
    /// loudest places.
    pub(crate) fn displays(&self, values: &mut [f32]) {
        let total = self.total.max(f32::MIN_POSITIVE);
        let from = (0..PLACES)
            .filter(|&place| place != self.current && self.gains[place] > 0.0)
            .max_by(|&a, &b| self.gains[a].total_cmp(&self.gains[b]));
        values[0] = (self.current + 1) as f32;
        values[1] = from.map_or(0.0, |place| (place + 1) as f32);
        values[2] = if from.is_some() {
            (self.gains[self.current] / total).clamp(0.0, 1.0)
        } else {
            1.0
        };
    }

    /// Back to place 1 and the start of the picks.
    pub(crate) fn reset(&mut self) {
        self.step.reset();
        self.reset.reset();
        self.current = 0;
        self.waiting = true;
        self.gains = Self::on_place_one();
        self.total = 1.0;
        self.rng = self.stream_from(self.active, self.voice);
    }
}
