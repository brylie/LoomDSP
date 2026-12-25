//! The Trigger jack of the phase modules: it fires on the first frame of
//! each cycle (`docs/design/clock.md`, The trigger of a phase module).

use kudelma_core::signal::{WrapDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, PortDefault, PortSpec, ProcessContext, SignalType,
    Widget,
};

/// The `trigger` output of a phase module. `description` says what starts
/// its cycle.
pub(super) const fn trigger_port(description: &'static str) -> PortSpec {
    PortSpec {
        name: "trigger",
        label: "Trigger",
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// The light beside the `trigger` output.
pub(super) const FIRED: DisplaySpec = DisplaySpec {
    name: "fired",
    label: "Fired",
    description: "Flashes each time the trigger fires.",
    kind: DisplayKind::Trigger,
    range: DisplayRange::UNIT,
    text: None,
};

/// The light of [`FIRED`], beside its jack.
pub(super) const fn fired_light() -> Widget {
    Widget::light(0, 0, "fired").beside("trigger")
}

/// Finds the frames where a phase coming in carries a module's output past
/// the start of its cycle.
///
/// It keeps the input of the frame before, never the output. The module works
/// out that input's output with this frame's settings, and [`WrapDetector`]'s
/// rule compares the two. So only the input fires the trigger: a turned
/// knob, a changed choice, or a modulated setting moves both outputs alike.
#[derive(Clone, Default)]
pub(super) struct CycleStart {
    /// The last finite input. `None` starts the wrap rule afresh.
    previous: Option<f32>,
    /// Whether the last call read the bar phase, with no cable.
    on_the_bar: bool,
    /// True while the module reads the bar phase of a stopped transport.
    /// That phase only means something while the transport runs.
    low: bool,
    /// Whether the trigger fired since the light last read it.
    fired: BlockFlag,
}

impl CycleStart {
    /// Starts one call. `on_the_bar` is true while the phase input has no
    /// cable and reads the bar phase. A stop or a jump then starts the rule
    /// afresh, as on the Clock, and so does a cable that goes in or out.
    pub(super) fn begin(&mut self, ctx: &ProcessContext<'_>, on_the_bar: bool) {
        let transport = ctx.transport();
        self.low = on_the_bar && !transport.playing();
        if self.low || on_the_bar != self.on_the_bar || (on_the_bar && transport.jumped()) {
            self.previous = None;
        }
        self.on_the_bar = on_the_bar;
    }

    /// The trigger for one frame. `phase` is the input and `now` the output
    /// for it. `before` gives the output for the input of the frame before,
    /// with this frame's settings. A phase that is not finite fires nothing
    /// and is not kept.
    #[inline]
    pub(super) fn tick(&mut self, phase: f32, now: f32, before: impl FnOnce(f32) -> f32) -> f32 {
        if self.low || !phase.is_finite() {
            return 0.0;
        }
        let mut rule = WrapDetector::new();
        if let Some(previous) = self.previous.replace(phase) {
            rule.wrapped(before(previous));
        }
        let fired = rule.wrapped(now);
        self.fire(fired)
    }

    /// The trigger for one frame of a module that finds the start of its
    /// cycle itself.
    #[inline]
    pub(super) fn fire(&mut self, fired: bool) -> f32 {
        self.fired.record(fired);
        trigger(fired)
    }

    /// The value of [`FIRED`].
    pub(super) fn shown(&self) -> f32 {
        self.fired.take()
    }

    /// Back to a new one, for `Module::reset`.
    pub(super) fn reset(&mut self) {
        self.previous = None;
        self.on_the_bar = false;
        self.fired.clear();
    }
}

#[cfg(test)]
mod tests;
