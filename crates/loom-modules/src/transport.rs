//! Transport: the patch's one control surface for musical time
//! (MT-CLOCK-01, FR-LIB-25, FR-LIB-27).
//!
//! The engine owns the transport (ADR-0015). This module is how a patch
//! changes it: its parameters (tempo, time signature, run, reset) and its
//! `run` and `reset` inputs become [`TransportRequest`]s, which the engine
//! applies before a block. Changes from parameters apply at once; edges on
//! the inputs wait for the next step of the transport grid (rule 11), so
//! the output is the same at any block size. Its outputs put the transport
//! on cables.
//! Spec: `docs/design/clock.md`, Controls live on the Transport module,
//! Starting and stopping, and the Transport row of Modules.

use loom_core::signal::{EdgeDetector, GateReader, WrapDetector, trigger};
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, TRANSPORT_MODULE, TimeSignature,
    TransportRequest, TriggerFlag, Widget,
};

/// The beat unit names, in order from 0: powers of two.
const DENOMINATORS: &[&str] = &["1", "2", "4", "8", "16"];

/// The Transport port and parameter layout, shared with its role declaration.
const TRANSPORT_LAYOUT: ModuleDescriptor = ModuleDescriptor {
    id: TRANSPORT_MODULE,
    version: 1,
    name: "Transport",
    category: "Clock",
    family: loom_core::Family::TimeAndRhythm,
    description: "The patch's tempo, time signature, and play state. Every patch has exactly one.",
    inputs: &[
        PortSpec {
            name: "run",
            label: "Run",
            signal: SignalType::Gate,
            description: "High runs, low stops. While connected, it decides over the Run toggle.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge returns to bar 1.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "bar_phase",
            label: "Bar phase",
            signal: SignalType::Phase,
            description: "Rises from 0 to 1 once per bar.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "beat_phase",
            label: "Beat phase",
            signal: SignalType::Phase,
            description: "Rises from 0 to 1 once per beat. A beat is the note value of the bottom number, so an eighth note in 6/8.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "playing",
            label: "Playing",
            signal: SignalType::Gate,
            description: "High while the transport runs.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "on_bar",
            label: "On bar",
            signal: SignalType::Gate,
            description: "Fires at the start of each bar while the transport runs.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "on_beat",
            label: "On beat",
            signal: SignalType::Gate,
            description: "Fires at the start of each beat while the transport runs.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "jump",
            label: "Jump",
            signal: SignalType::Gate,
            description: "Fires when the position jumps: a reset or a new time signature.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "Fires when the transport returns to bar 1 by the Reset button, a trigger into reset, or a MIDI Start, and not on a new time signature.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "tempo",
            label: "Tempo",
            description: "Quarter notes per minute, in any time signature. In 6/8 a beat is an eighth note, so Beat runs twice as fast as Tempo.",
            min: 20.0,
            max: 300.0,
            default: 120.0,
            unit: "BPM",
            options: ParamOptions::DEFAULT,
        }
        .key_step(1.0),
        ParamSpec {
            name: "beats",
            label: "Beats per bar",
            description: "The top number of the time signature: how many beats in a bar.",
            min: 1.0,
            max: 32.0,
            default: 4.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "beat_unit",
            label: "Beat unit",
            description: "The bottom number of the time signature: the note value of one beat.",
            min: 0.0,
            max: 4.0,
            default: 2.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(DENOMINATORS),
        ParamSpec {
            name: "run",
            label: "Run",
            description: "On runs the transport and Off stops it, holding the position.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        ParamSpec {
            name: "reset",
            label: "Reset",
            description: "Returns to bar 1 when pressed. Never saved.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .transient(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Transport::new())),
    panel: Panel::new(
        12,
        5 + crate::phase::RING_ONE_ROWS,
        &[
            Widget::face(0, 0, 12, crate::phase::RING_ONE_ROWS, &TRANSPORT_FACE),
            Widget::toggle(0, crate::phase::RING_ONE_ROWS, "run"),
            Widget::light(3, crate::phase::RING_ONE_ROWS, "beat"),
            Widget::momentary(0, crate::phase::RING_ONE_ROWS + 2, "reset"),
            Widget::number(6, crate::phase::RING_ONE_ROWS, "tempo"),
            Widget::knob(6, crate::phase::RING_ONE_ROWS + 2, "beats").captioned("Beats"),
            Widget::knob(9, crate::phase::RING_ONE_ROWS + 2, "beat_unit").captioned("Unit"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "running",
            label: "Running",
            description: "1 while the transport runs. The Run toggle shows it while a cable drives Run.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "beat",
            label: "Beat",
            description: "Flashes on each beat.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// `loom.clock.transport`: the panel, inputs and outputs of the patch clock.
pub static TRANSPORT: ModuleDescriptor = ModuleDescriptor {
    role: ModuleRole::Transport {
        create: TRANSPORT_LAYOUT.role.factory().unwrap(),
        run_input: TRANSPORT_LAYOUT.input_index("run").unwrap(),
    },
    ..TRANSPORT_LAYOUT
};

/// Transport's face: one ring, the bar phase (module-faces.md, Which phase
/// ring is which).
const TRANSPORT_FACE: loom_core::FaceSpec = crate::phase::ring_face(
    &[],
    loom_core::RingForm::One {
        output: "bar_phase",
        words: "Bar phase",
        from_transport: false,
        running: None,
    },
);

/// Parameter indices.
const TEMPO: usize = TRANSPORT.param_index("tempo").unwrap();
const NUMERATOR: usize = TRANSPORT.param_index("beats").unwrap();
const DENOMINATOR: usize = TRANSPORT.param_index("beat_unit").unwrap();
const RUN: usize = TRANSPORT.param_index("run").unwrap();
const RESET: usize = TRANSPORT.param_index("reset").unwrap();

/// Input indices.
const RUN_IN: usize = TRANSPORT.role.transport_run_input().unwrap();
const RESET_IN: usize = TRANSPORT.input_index("reset").unwrap();

/// State for `loom.clock.transport`.
///
/// Requests are made only for changes, so a cable removed from `run` leaves
/// the transport as it was, and the controller's own transport calls still
/// work in between.
#[derive(Clone)]
struct Transport {
    tempo: f32,
    numerator: f32,
    denominator: f32,
    run: f32,
    /// The last values sent to the engine. `None` until the first request,
    /// which sends everything, so a loaded patch sets the transport.
    sent_tempo: Option<f32>,
    sent_signature: Option<TimeSignature>,
    /// The running state last asked of the engine, by the parameter or by
    /// the `run` input.
    sent_run: Option<bool>,
    /// The Run parameter was set since the last request. An edit is sent
    /// only when the input does not drive run, and a cable that goes leaves
    /// the transport as it was until the next edit.
    run_edited: bool,
    /// The Reset button was pressed since the last request.
    reset_pressed: bool,
    /// Whether `run` had a cable in the last call. While it has, the input
    /// decides and the Run parameter is not sent.
    run_connected: bool,
    /// Whether the run input has been read since its cable was connected.
    /// Its first reading always decides; after that, only a change does.
    run_seen: bool,
    /// Reads the run input with the gate thresholds (ADR-0068).
    run_reader: GateReader,
    /// What the inputs found, waiting for the next grid step.
    pending_run: Option<bool>,
    pending_reset: bool,
    reset_in: EdgeDetector,
    bar: WrapDetector,
    beat: WrapDetector,
    running: bool,
    /// Whether a beat fired since the light last read it.
    beat_fired: TriggerFlag,
}

impl Transport {
    fn new() -> Self {
        Self {
            tempo: 120.0,
            numerator: 4.0,
            denominator: 2.0,
            run: 1.0,
            sent_tempo: None,
            sent_signature: None,
            sent_run: None,
            run_edited: true,
            reset_pressed: false,
            run_connected: false,
            run_seen: false,
            run_reader: GateReader::new(),
            pending_run: None,
            pending_reset: false,
            reset_in: EdgeDetector::new(),
            bar: WrapDetector::new(),
            beat: WrapDetector::new(),
            running: false,
            beat_fired: TriggerFlag::default(),
        }
    }

    /// The time signature the parameters set.
    fn time_signature(&self) -> TimeSignature {
        time_signature_of(self.numerator, self.denominator)
    }
}

/// The time signature a Transport's `beats` and `beat_unit` set: the
/// beats per bar rounded to 1 to 32, and the denominator's choice of 1, 2, 4,
/// 8, or 16.
pub fn time_signature_of(numerator: f32, denominator: f32) -> TimeSignature {
    let numerator = numerator.round().clamp(1.0, 32.0) as u32;
    let index = denominator.round().clamp(0.0, 4.0) as u32;
    TimeSignature::new(numerator, 1 << index)
}

/// The tempo, in quarter notes per minute, and the time signature that a
/// Transport module's parameters ask the engine for. The app reads them
/// here, since the Transport module, not the controller, sets the
/// transport a patch plays.
pub fn settings_of(params: &[f32]) -> (f64, TimeSignature) {
    let signature = time_signature_of(params[NUMERATOR], params[DENOMINATOR]);
    (f64::from(params[TEMPO]), signature)
}

impl Module for Transport {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let playing = transport.playing();
        self.running = playing;
        // As for the Clock: a jump or a stop starts the wrap rule afresh, so
        // a reset fires bar 1 once and no skipped bars fire (rule 8).
        if transport.jumped() || !playing {
            self.bar.reset();
            self.beat.reset();
        }
        let run_connected = io.is_connected(RUN_IN);
        let reset_connected = io.is_connected(RESET_IN);
        if !run_connected {
            // On the next connection the gate decides at once.
            self.run_seen = false;
            self.run_reader.reset();
        }
        self.run_connected = run_connected;
        let (
            [run_in, reset_in],
            [
                bar_phase,
                beat_phase,
                playing_out,
                bar_out,
                beat_out,
                jump_out,
                reset_out,
            ],
        ) = io.split::<2, 7>();
        for i in 0..bar_phase.len() {
            if run_connected {
                let was_high = self.run_reader.is_high();
                let high = self.run_reader.read(run_in[i]);
                if !self.run_seen || high != was_high {
                    self.run_seen = true;
                    self.pending_run = Some(high);
                }
            }
            if reset_connected && self.reset_in.rising(reset_in[i]) {
                self.pending_reset = true;
            }
            let bar = transport.bar_phase_at(i);
            let beat = transport.beat_phase_at(i);
            let bar_fired = playing && self.bar.wrapped(bar);
            let beat_fired = playing && self.beat.wrapped(beat);
            self.beat_fired.record(beat_fired);
            bar_phase[i] = bar;
            beat_phase[i] = beat;
            playing_out[i] = if playing { 1.0 } else { 0.0 };
            bar_out[i] = trigger(bar_fired);
            beat_out[i] = trigger(beat_fired);
            jump_out[i] = trigger(i == 0 && transport.jumped());
            reset_out[i] = trigger(i == 0 && transport.was_reset());
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            TEMPO => self.tempo = value,
            NUMERATOR => self.numerator = value,
            DENOMINATOR => self.denominator = value,
            RUN => {
                self.run = value;
                self.run_edited = true;
            }
            // A press, not a release, resets: the reset lands on time.
            RESET if value >= 0.5 => self.reset_pressed = true,
            _ => {}
        }
    }

    fn transport_request(&mut self, grid: bool, run_cable: bool) -> TransportRequest {
        let mut request = TransportRequest::default();
        // A fresh Transport with a cable on run has not read the gate yet.
        // It stops the transport and lets the gate start it on the grid, so
        // a low gate never lets the position move (#413 review).
        // The engine knows the cables of this block's schedule; `process`
        // has not run with them yet.
        self.run_connected = run_cable;
        if run_cable && self.sent_run.is_none() {
            self.sent_run = Some(false);
            request.running = Some(false);
        }
        if self.sent_tempo != Some(self.tempo) {
            self.sent_tempo = Some(self.tempo);
            request.tempo = Some(f64::from(self.tempo));
        }
        let signature = self.time_signature();
        if self.sent_signature != Some(signature) {
            self.sent_signature = Some(signature);
            request.time_signature = Some(signature);
        }
        let run = self.run >= 0.5;
        // While a cable drives run, it decides (Starting and stopping), so
        // an edit then is dropped. An edit after the cable goes is compared
        // with what the engine was last asked, so turning Run off and on
        // again within one buffer still starts it (#413 review).
        let run_edited = std::mem::take(&mut self.run_edited);
        if run_edited {
            request.local_running = Some(run);
        }
        if run_edited && !self.run_connected && self.sent_run != Some(run) {
            self.sent_run = Some(run);
            request.running = Some(run);
        }
        request.reset = std::mem::take(&mut self.reset_pressed);
        // Edges on the inputs wait for the grid (rule 11).
        if grid {
            if let Some(run) = self.pending_run.take() {
                self.sent_run = Some(run);
                request.running = Some(run);
            }
            request.reset |= std::mem::take(&mut self.pending_reset);
        }
        request
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = if self.running { 1.0 } else { 0.0 };
        values[1] = self.beat_fired.take();
    }

    fn reset(&mut self) {
        // A panic keeps the transport (panic.md). Only the edge detectors
        // and the light start fresh. The run input's reader is kept on
        // purpose: reset low, a held run gate between 0.1 and 0.2 would read
        // low on the next frame and stop the transport (ADR-0068).
        self.reset_in.reset();
        self.bar.reset();
        self.beat.reset();
        self.beat_fired.clear();
    }
}

#[cfg(test)]
mod tests;
