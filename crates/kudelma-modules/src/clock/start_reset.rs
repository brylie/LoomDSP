//! Start and Reset Hub (MT-CLOCK-05): one start, stop, and reset for many
//! modules, and one reset for all a set time after it starts
//! (`docs/design/clock.md`, Start and Reset Hub details).

use kudelma_core::signal::{EdgeDetector, GateReader, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, param_index,
};

/// A gate output of the hub.
const fn gate_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// A trigger light of the hub.
const fn light(name: &'static str, label: &'static str, description: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label,
        description,
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// `core.clock.start-reset`: turns one run gate and one reset into start,
/// stop, and reset triggers for many modules.
pub static START_RESET: ModuleDescriptor = ModuleDescriptor {
    id: "core.clock.start-reset",
    version: 1,
    name: "Start and Reset Hub",
    category: "Clock",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Turns a run gate and a reset into start, stop, and reset triggers for many modules, and resets them all once, a set time after the patch opens. With no cables it follows the transport.",
    inputs: &[
        PortSpec {
            name: "run",
            label: "Run",
            signal: SignalType::Gate,
            description: "High runs, low stops. With no cable it follows the transport's play gate.",
            default: PortDefault::Playing,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "Each rising edge fires the reset output. With no cable it follows the transport's reset.",
            default: PortDefault::TransportReset,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        gate_output(
            "run",
            "Run",
            "The run input, held low until the delay after the patch opens has passed.",
        ),
        gate_output("start", "Start", "Fires when Run rises."),
        gate_output("stop", "Stop", "Fires when Run falls."),
        gate_output(
            "reset",
            "Reset",
            "Fires on each reset, and once when the delay after the patch opens has passed, before Start.",
        ),
    ],
    params: &[ParamSpec {
        name: "delay",
        label: "Delay",
        description: "How long after the patch opens it waits before it fires Reset, which resets what is patched to it, and lets Run through.",
        min: 0.0,
        max: 10.0,
        default: 0.0,
        unit: "s",
        options: ParamOptions::DEFAULT,
    }
    .time()],
    role: ModuleRole::Dsp(|config| Box::new(Hub::new(config.sample_rate))),
    panel: Panel::new(5, 3, &[
            Widget::number(0, 0, "delay"),
            Widget::light(0, 0, "run").beside("run"),
            Widget::light(0, 0, "started").beside("start"),
            Widget::light(0, 0, "stopped").beside("stop"),
            Widget::light(0, 0, "reset").beside("reset"),
        ]),
    displays: &[
        light("started", "Start", "Flashes on each start."),
        light("stopped", "Stop", "Flashes on each stop."),
        light("reset", "Reset", "Flashes on each reset."),
        DisplaySpec {
            name: "run",
            label: "Run",
            description: "Lit while the run output is high.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// State for `core.clock.start-reset`.
#[derive(Clone)]
struct Hub {
    sample_rate: f32,
    delay: f32,
    /// The wait in frames, rounded once on the first frame. `None` before it.
    wait: Option<u64>,
    /// Frames since the module started, up to the wait.
    age: u64,
    /// The wait has passed.
    open: bool,
    /// The run output's level.
    run: bool,
    run_in: GateReader,
    reset_in: EdgeDetector,
    started: BlockFlag,
    stopped: BlockFlag,
    reset: BlockFlag,
}

impl Hub {
    const DELAY: usize = param_index!(START_RESET, "delay");

    /// A hub that has not started its wait.
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            delay: 0.0,
            wait: None,
            age: 0,
            open: false,
            run: false,
            run_in: GateReader::new(),
            reset_in: EdgeDetector::new(),
            started: BlockFlag::default(),
            stopped: BlockFlag::default(),
            reset: BlockFlag::default(),
        }
    }
}

impl Module for Hub {
    /// Takes the running state of another instance (ADR-0022), so a live
    /// edit neither waits nor resets again.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let delay = io.param(Self::DELAY);
        let ([run, reset], [run_out, start_out, stop_out, reset_out]) = io.split::<2, 4>();
        for i in 0..run.len() {
            // The inputs are read on every frame, so their state is right
            // when the wait ends.
            let high = self.run_in.read(run[i]);
            let reset_rose = self.reset_in.rising(reset[i]);
            let wait = match self.wait {
                Some(wait) => wait,
                None => {
                    // Rounded to whole frames once, so the wait is the same
                    // at every block size.
                    let seconds = delay.at_or(i, self.delay).max(0.0);
                    let wait = (f64::from(seconds) * f64::from(self.sample_rate)).round() as u64;
                    self.wait = Some(wait);
                    wait
                }
            };
            let mut fired_reset = false;
            if !self.open {
                if self.age < wait {
                    self.age += 1;
                    run_out[i] = 0.0;
                    start_out[i] = 0.0;
                    stop_out[i] = 0.0;
                    reset_out[i] = 0.0;
                    continue;
                }
                // The wait is over: reset everything, then let Run through.
                self.open = true;
                fired_reset = true;
            }
            fired_reset |= reset_rose;
            let started = high && !self.run;
            let stopped = !high && self.run;
            self.run = high;
            self.started.record(started);
            self.stopped.record(stopped);
            self.reset.record(fired_reset);
            run_out[i] = trigger(high);
            start_out[i] = trigger(started);
            stop_out[i] = trigger(stopped);
            reset_out[i] = trigger(fired_reset);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.started.take();
        values[1] = self.stopped.take();
        values[2] = self.reset.take();
        values[3] = trigger(self.run);
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::DELAY {
            self.delay = value;
        }
    }

    /// Back to a fresh start: the wait runs again.
    fn reset(&mut self) {
        self.wait = None;
        self.age = 0;
        self.open = false;
        self.run = false;
        self.run_in.reset();
        self.reset_in.reset();
    }
}

#[cfg(test)]
mod tests;
