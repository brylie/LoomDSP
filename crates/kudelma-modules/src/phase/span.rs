//! Phase Span (MT-PHASE-07): a phase over a number of bars, again and again
//! from bar 1, or once from a trigger
//! (`docs/design/clock.md`, Phase Span details).

use super::ring_face;
use kudelma_core::signal::{EdgeDetector, WrapDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, FaceSpec, Module, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, RingForm, SignalType, TransportInfo,
    Widget, param_index,
};
use kudelma_dsp::phase::fraction;

/// The most bars a span covers.
const BARS_MAX: f32 = 64.0;

/// `core.phase.span`: a phase that covers a number of bars, counted from
/// bar 1 or from a trigger.
pub static SPAN: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.span",
    version: 1,
    name: "Phase Span",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "A phase that runs across a number of bars, again and again from bar 1, or once from a trigger.",
    inputs: &[PortSpec {
        name: "start",
        label: "Start",
        signal: SignalType::Gate,
        description: "In Once, a rising edge starts one run from where the song is. In Repeat it does nothing.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "Rises from 0 to 1 across each span. After a run in Once it waits just below 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "Fires at the start of each span or run, while the transport runs.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "end",
            label: "End",
            signal: SignalType::Gate,
            description: "Fires when a span or a run is over. In Repeat that is the frame where the next span starts.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "bar_number",
            label: "Bar number",
            signal: SignalType::Phase,
            description: "The bar inside the span as a count: 0 in the first, then up by 1 / Bars for each.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Repeat: one span after another, counted from bar 1, so the phase is the same at the same place in the song. Once: one run from each trigger in Start. A return to bar 1 ends a run early, without the End trigger.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Repeat", "Once"]),
        ParamSpec {
            name: "bars",
            label: "Bars",
            description: "How many bars one span covers. In Once it is read at the start of a run.",
            min: 1.0,
            max: BARS_MAX,
            default: 4.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(SpanPhase::new())),
    panel: Panel::new(
        13,
        7,
        &[
            Widget::face(0, 0, 13, 4, &SPAN_FACE),
            Widget::two_way(0, 4, "mode"),
            Widget::number(7, 4, "bars").wide(5),
            Widget::light(0, 0, "fired").beside("trigger"),
            Widget::light(0, 0, "ended").beside("end"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "fired",
            label: "Fired",
            description: "Flashes at the start of each span or run.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "ended",
            label: "Ended",
            description: "Flashes when a span or a run is over.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Phase Span's face: one ring, the phase it makes from the transport.
static SPAN_FACE: FaceSpec = ring_face(
    &[],
    RingForm::One {
        output: "phase",
        words: "Span phase",
        from_transport: true,
        running: None,
        follows: None,
    },
);

/// A whole-number parameter's value as a number of bars.
fn bars(value: f32) -> u32 {
    value.round().clamp(1.0, BARS_MAX) as u32
}

/// Where a run in Once is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Run {
    /// Nothing to play: the phase is 0.
    Waiting,
    /// A start came. The run begins on the next frame the transport plays,
    /// which can be this one.
    Started,
    /// It runs. All three are fixed at its start.
    Running {
        /// The transport's position at the start, in quarter notes.
        start: f64,
        /// The length in quarter notes.
        length: f64,
        /// The length in bars.
        bars: u32,
    },
    /// It is over, after this many bars: the phase waits just below 1.
    Over { bars: u32 },
}

/// One frame of the outputs.
struct Frame {
    phase: f32,
    fired: bool,
    ended: bool,
    /// The bar inside the span, from 0, and how many bars the span has.
    bar: (u32, u32),
}

/// State for `core.phase.span`. The phase comes from the transport's
/// position, in Once less the position at the start, so nothing adds up.
#[derive(Clone)]
struct SpanPhase {
    once: bool,
    bars: u32,
    /// The mode of the last frame. A change drops the run.
    active_once: bool,
    /// The bars the last frame of Repeat used. A change re-arms the trigger.
    active: u32,
    wrap: WrapDetector,
    /// True when the last frame was inside a span that `wrap` follows, so
    /// that the next start is an end too.
    inside: bool,
    start: EdgeDetector,
    run: Run,
    /// The position the next frame has when nothing jumps.
    next: f64,
    fired: BlockFlag,
    ended: BlockFlag,
}

impl SpanPhase {
    const MODE: usize = param_index!(SPAN, "mode");
    const BARS: usize = param_index!(SPAN, "bars");

    fn new() -> Self {
        Self {
            once: false,
            bars: 4,
            active_once: false,
            active: 4,
            wrap: WrapDetector::new(),
            inside: false,
            start: EdgeDetector::new(),
            run: Run::Waiting,
            next: 0.0,
            fired: BlockFlag::default(),
            ended: BlockFlag::default(),
        }
    }

    /// Starts the wrap rule afresh, so the next playing frame fires only
    /// exactly at a span's start.
    fn rearm(&mut self) {
        self.wrap.reset();
        self.inside = false;
    }

    /// Follows a jump of the transport at the first frame of a call. A
    /// return to bar 1 drops the run. Any other jump moves its start by the
    /// same amount, so the run goes on from where it was.
    fn jump(&mut self, transport: &TransportInfo) {
        self.rearm();
        if transport.was_reset() {
            self.run = Run::Waiting;
        } else if let Run::Running { start, .. } = &mut self.run {
            *start += transport.position() - self.next;
        }
    }

    /// Frame `i` of Repeat: the span the position is in.
    fn repeat(&mut self, transport: &TransportInfo, i: usize, bars: u32) -> Frame {
        if bars != self.active {
            // A new length moves the phase at once; it must not fire.
            self.active = bars;
            self.rearm();
        }
        // Phase and bar from one quotient, so a span that starts reads
        // bar 0 on the frame its phase wraps.
        let (phase, bar) = transport.span_at(i, bars);
        let fired = transport.playing() && self.wrap.wrapped(phase);
        let ended = fired && self.inside;
        self.inside = transport.playing();
        Frame {
            phase,
            fired,
            ended,
            bar: (bar, bars),
        }
    }

    /// Frame `i` of Once. A run that is over ends before a start on the same
    /// frame, so both fire.
    fn once(&mut self, transport: &TransportInfo, i: usize, bars: u32, started: bool) -> Frame {
        let position = transport.position_at(i);
        let mut ended = false;
        if let Run::Running { start, length, bars } = self.run
            && Self::share(position, start, length) >= 1.0
        {
            self.run = Run::Over { bars };
            ended = true;
        }
        if started {
            self.run = Run::Started;
        }
        let fired = self.run == Run::Started && transport.playing();
        if fired {
            self.run = Run::Running {
                start: position,
                length: f64::from(bars) * transport.quarters_per_bar(),
                bars,
            };
        }
        let (phase, bar) = match self.run {
            Run::Waiting | Run::Started => (0.0, (0, bars)),
            Run::Running { start, length, bars } => {
                let phase = Self::share(position, start, length);
                let bar = (f64::from(phase) * f64::from(bars)) as u32;
                (phase, (bar.min(bars - 1), bars))
            }
            // Below 1: 1 is the same place as 0, so a reader would jump back
            // to the beginning.
            Run::Over { bars } => (1.0_f32.next_down(), (bars - 1, bars)),
        };
        Frame {
            phase,
            fired,
            ended,
            bar,
        }
    }

    /// How much of a run has passed at `position`. It divides in `f64` and
    /// converts last, so a run is over on the frame where the transport's
    /// own phases wrap.
    fn share(position: f64, start: f64, length: f64) -> f32 {
        ((position - start) / length).max(0.0) as f32
    }
}

impl Module for SpanPhase {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        if transport.jumped() {
            self.jump(transport);
        } else if !transport.playing() {
            // As on the Clock, a stop starts the wrap rule afresh too.
            self.rearm();
        }
        let (mode_mod, bars_mod) = (io.param(Self::MODE), io.param(Self::BARS));
        let ([start], [phase_out, trigger_out, end_out, bar_out]) = io.split::<1, 4>();
        let frames = phase_out.len();
        for i in 0..frames {
            let once = mode_mod.map_or(i, self.once, |v| v >= 0.5);
            let bars = bars_mod.map_or(i, self.bars, bars);
            // The detector sees every frame, so a change of mode is no start.
            let started = self.start.rising(start[i]);
            if once != self.active_once {
                self.active_once = once;
                self.run = Run::Waiting;
                self.rearm();
            }
            let frame = if once {
                self.once(transport, i, bars, started)
            } else {
                self.repeat(transport, i, bars)
            };
            self.fired.record(frame.fired);
            self.ended.record(frame.ended);
            phase_out[i] = frame.phase;
            trigger_out[i] = trigger(frame.fired);
            end_out[i] = trigger(frame.ended);
            bar_out[i] = fraction(u64::from(frame.bar.0), u64::from(frame.bar.1));
        }
        self.next = transport.position_at(frames);
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.fired.take();
        values[1] = self.ended.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.once = value >= 0.5,
            Self::BARS => self.bars = bars(value),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.rearm();
        self.start.reset();
        self.run = Run::Waiting;
    }
}

#[cfg(test)]
mod tests;
