//! Helpers the filter and effect modules' unit tests share: running a module over whole
//! signals in blocks, test signals, and measures.

use core::f64::consts::TAU;
use kudelma_core::testing::run;
use kudelma_core::{Module, ModuleConfig, PanelRead};

/// The sample rate the tests use.
pub(crate) const RATE: f32 = 48_000.0;

/// The config the tests build modules with.
pub(crate) const CONFIG: ModuleConfig = ModuleConfig {
    sample_rate: RATE,
    max_block: 512,
};

/// Sets `params` on `module`, then resets it so smoothing starts at them.
pub(crate) fn with_params<M: Module>(mut module: M, params: &[(usize, f32)]) -> M {
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// Runs `module` over `inputs` (all one length, each connected) in blocks of
/// `block` frames, and returns `outputs` signals.
pub(crate) fn process(module: &mut dyn Module, inputs: &[&[f32]], outputs: usize, block: usize) -> Vec<Vec<f32>> {
    let frames = inputs[0].len();
    let mut out = vec![vec![0.0; frames]; outputs];
    let connected = vec![true; inputs.len()];
    let mut start = 0;
    while start < frames {
        let end = (start + block).min(frames);
        let ins: Vec<&[f32]> = inputs.iter().map(|x| &x[start..end]).collect();
        let mut outs: Vec<&mut [f32]> = out.iter_mut().map(|y| &mut y[start..end]).collect();
        run(module, RATE, &ins, &connected, &mut outs, &[]);
        start = end;
    }
    out
}

/// `seconds` of a sine at `hz` with amplitude `amplitude`.
pub(crate) fn sine(hz: f64, amplitude: f64, seconds: f64) -> Vec<f32> {
    let frames = (seconds * f64::from(RATE)).round() as usize;
    (0..frames)
        .map(|n| (amplitude * (TAU * hz * n as f64 / f64::from(RATE)).sin()) as f32)
        .collect()
}

/// The RMS level of `signal`.
pub(crate) fn rms(signal: &[f32]) -> f64 {
    (signal.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>() / signal.len() as f64).sqrt()
}

/// The amplitude of `signal`'s component at `hz`, over whole periods at its
/// end.
pub(crate) fn amplitude_at(signal: &[f32], hz: f64) -> f64 {
    let period = f64::from(RATE) / hz;
    let periods = (signal.len() as f64 / 2.0 / period).floor().max(1.0);
    let length = (periods * period).round() as usize;
    let start = signal.len() - length;
    let (mut a, mut b) = (0.0, 0.0);
    for (n, &y) in signal[start..].iter().enumerate() {
        let phase = TAU * hz * (start + n) as f64 / f64::from(RATE);
        a += f64::from(y) * phase.sin();
        b += f64::from(y) * phase.cos();
    }
    2.0 * f64::hypot(a, b) / length as f64
}

/// The spoken line `text` gives for `params`.
pub(crate) fn spoken(text: fn(&PanelRead<'_>) -> String, params: &[f32]) -> String {
    text(&PanelRead {
        data: &[],
        displays: &[],
        params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    })
}

/// A descriptor's defaults with `values` set over them.
pub(crate) fn params_with(defaults: &[kudelma_core::ParamSpec], values: &[(usize, f32)]) -> Vec<f32> {
    let mut params: Vec<f32> = defaults.iter().map(|spec| spec.default).collect();
    for &(index, value) in values {
        params[index] = value;
    }
    params
}
