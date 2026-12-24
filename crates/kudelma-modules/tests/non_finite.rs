//! Every built-in DSP module recovers from a NaN or infinite input (#127).
//!
//! Cables carry any `f32` (ADR-0007). A module that keeps a bad value in its
//! state would stay broken after its input is sane again, until the patch is
//! reloaded. See `Harness::check_non_finite_recovery`.

use crate::common;

use common::transport_readers::follows_transport;
use common::{
    WRAP_FRAME, assert_parts_hold_each_case_once, choice_options, dsp_modules, in_part, in_parts, playing_short_bar,
    setting_failure, settings,
};
use kudelma_core::{ModuleDescriptor, ParamKey, input, output, param};
use kudelma_modules::{time, voice};
use kudelma_test::{Harness, Signal};

/// Long enough for the default delay time (0.2 s) to pass after the bad
/// frames, so a bad value kept in a delay line would come out again.
const SECONDS: f64 = 0.25;

/// Frames in a playing render, long enough to pass the bar wrap, so a module has
/// run through it after the bad frames.
const PLAYING_FRAMES: usize = WRAP_FRAME + 1_846;

/// A harness for `descriptor` on the playing transport.
fn playing(descriptor: &'static ModuleDescriptor) -> Harness {
    Harness::new(descriptor)
        .frames(PLAYING_FRAMES)
        .transport(playing_short_bar())
}

/// The check's busy signal on every input. All inputs move together, so each
/// rising edge falls inside the bad frames.
fn on_busy_inputs(harness: Harness, descriptor: &'static ModuleDescriptor) -> Harness {
    descriptor
        .input_keys()
        .fold(harness, |harness, port| harness.input(port, Signal::non_finite_busy()))
}

/// Every run of a sweep: each DSP module in each of its settings
/// ([`settings`]). With `playing`, only the modules that follow the
/// transport: any other renders as it does stopped, which the stopped sweeps
/// check (module-test-harness.md, "Playing runs").
fn cases(playing: bool) -> impl Iterator<Item = (&'static ModuleDescriptor, Option<(ParamKey, f32)>)> {
    dsp_modules()
        .filter(move |descriptor| !playing || follows_transport(descriptor))
        .flat_map(|descriptor| settings(descriptor, |spec| spec.default).map(move |option| (descriptor, option)))
}

/// Runs the check on a harness for every case ([`cases`]) of part `part`
/// ([`in_part`]) and panics with one message per failing one, naming the
/// setting and module. *Why split by setting and not only by module:* Note
/// Hold and Note Repeat have about 30 settings each, and took two thirds of
/// a playing sweep's time between them.
///
/// Unit delays and audio outputs are left out: the engine runs them, not
/// `process`. A unit delay holds one sample, and the engine turns NaN into
/// silence at the final output.
fn check_all(part: usize, playing: bool, build: impl Fn(&'static ModuleDescriptor) -> Harness) {
    let failed: Vec<String> = in_part(cases(playing), part)
        .filter_map(|(descriptor, option)| {
            setting_failure(
                descriptor,
                option,
                || build(descriptor),
                Harness::check_non_finite_recovery,
            )
        })
        .collect();
    assert!(
        failed.is_empty(),
        "these modules keep a non-finite input:\n{}",
        failed.join("\n")
    );
}

/// The sweeps' parts together run every DSP module, and playing every one
/// that follows the transport, at its defaults and in each option of each
/// choice parameter, each once.
#[test]
fn the_parts_hold_every_module_and_setting() {
    for playing in [false, true] {
        assert_parts_hold_each_case_once(|| {
            cases(playing).map(|(descriptor, option)| {
                let setting = option.map(|(key, value)| format!("{} = {value}", key.name()));
                format!("{} {setting:?}", descriptor.id)
            })
        });
        for descriptor in dsp_modules() {
            let runs = cases(playing).filter(|(case, _)| case.id == descriptor.id).count();
            let wanted = if playing && !follows_transport(descriptor) {
                0
            } else {
                1 + choice_options(descriptor, |spec| spec.default).len()
            };
            assert_eq!(runs, wanted, "{}, playing {playing}", descriptor.id);
        }
    }
}

/// Port defaults keep the bar phase moving while a different input is bad.
/// Do not use the busy signal here: its edges align only with the default start.
fn on_wrap(descriptor: &'static ModuleDescriptor) -> Harness {
    playing(descriptor).non_finite_start(WRAP_FRAME - 4)
}

in_parts!(
    /// Every choice on port defaults, with bad values spanning the bar wrap.
    every_module_recovers_on_the_bar_wrap,
    |part| check_all(part, true, on_wrap)
);

mod wrap;

in_parts!(
    /// Every DSP module, with each input on its port default.
    every_module_recovers_with_default_inputs,
    |part| check_all(part, false, |descriptor| Harness::new(descriptor).seconds(SECONDS))
);

in_parts!(
    /// Every DSP module, with each input on a busy signal.
    every_module_recovers_with_busy_inputs,
    |part| check_all(part, false, |descriptor| {
        on_busy_inputs(Harness::new(descriptor).seconds(SECONDS), descriptor)
    })
);

in_parts!(
    /// Every DSP module, with each input on its port default, on a playing
    /// transport. Only here do modules that follow the bar through a port
    /// default see it move.
    every_module_recovers_with_default_inputs_when_playing,
    |part| check_all(part, true, playing)
);

in_parts!(
    /// Every DSP module, with each input on a busy signal, on a playing
    /// transport.
    every_module_recovers_with_busy_inputs_when_playing,
    |part| check_all(part, true, |descriptor| on_busy_inputs(playing(descriptor), descriptor))
);

/// The delay lines with short times, so a bad value kept in the line would
/// come round many times within the render.
#[test]
fn delay_lines_do_not_keep_bad_values() {
    Harness::new(&time::DELAY)
        .seconds(SECONDS)
        .param(param!(time::DELAY, "time"), 0.01)
        .input(input!(time::DELAY, "in"), Signal::non_finite_busy())
        .check_non_finite_recovery();
    Harness::new(&time::ALLPASS)
        .seconds(SECONDS)
        .param(param!(time::ALLPASS, "time"), 0.001)
        .param(param!(time::ALLPASS, "feedback"), 0.9)
        .input(input!(time::ALLPASS, "in"), Signal::non_finite_busy())
        .check_non_finite_recovery();
}

/// Voice assigner's `unison` at its extremes, end to end: the harness clamps
/// a parameter first, so NaN and minus infinity arrive as 1 and plus infinity
/// as 4, and the module plays that many voices per note with finite output.
/// The conversion of a raw non-finite value is unit-tested in
/// `src/voice/tests.rs`.
#[test]
fn voice_assigner_unison_survives_non_finite_values() {
    for (value, voices) in [(f32::NAN, 1), (f32::NEG_INFINITY, 1), (f32::INFINITY, 4)] {
        let render = Harness::new(&voice::ASSIGN)
            .frames(1024)
            .param(param!(voice::ASSIGN, "voices"), 8.0)
            .param(param!(voice::ASSIGN, "mode"), 0.0)
            .param_clamped(param!(voice::ASSIGN, "unison"), value)
            .input(
                input!(voice::ASSIGN, "gate"),
                Signal::from_fn(|f| if (100..400).contains(&f) { 1.0 } else { 0.0 }),
            )
            .check_block_sizes();
        let sounding = (0..8)
            .filter(|&v| render.voice_output(output!(voice::ASSIGN, "gate"), v, 0)[200] > 0.5)
            .count();
        assert_eq!(sounding, voices, "unison {value}");
    }
}
