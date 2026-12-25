//! What the tests of the phase modules share.

use kudelma_core::signal::WrapDetector;
use kudelma_core::testing::{output_high, run_with_context};
use kudelma_core::{ModuleConfig, ModuleDescriptor, ModuleRole, PortDefault, ProcessContext, TransportInfo};

/// The sample rate of these tests.
pub(crate) const RATE: f32 = 48_000.0;

/// A module and every output it gave so far, played block by block.
pub(crate) struct Player {
    descriptor: &'static ModuleDescriptor,
    module: Box<dyn kudelma_core::Module>,
    block: usize,
    pub(crate) outputs: Vec<Vec<f32>>,
}

impl Player {
    /// A module of `descriptor` with `(parameter, value)`s set and settled,
    /// that plays in blocks of `block` frames.
    pub(crate) fn new(descriptor: &'static ModuleDescriptor, params: &[(usize, f32)], block: usize) -> Self {
        let mut module = Self::made(descriptor, block);
        for &(index, value) in params {
            module.set_param(index, value);
        }
        module.reset();
        Self {
            descriptor,
            module,
            block,
            outputs: vec![Vec::new(); descriptor.outputs.len()],
        }
    }

    fn made(descriptor: &ModuleDescriptor, block: usize) -> Box<dyn kudelma_core::Module> {
        let ModuleRole::Dsp(create) = descriptor.role else {
            unreachable!()
        };
        create(&ModuleConfig {
            sample_rate: RATE,
            max_block: block,
        })
    }

    /// Sets a parameter between two calls of [`Player::play`].
    pub(crate) fn set(&mut self, index: usize, value: f32) {
        self.module.set_param(index, value);
    }

    /// Goes on in a new instance that takes this one's state, as a graph
    /// swap does (ADR-0022).
    pub(crate) fn swap(&mut self, params: &[(usize, f32)]) {
        let mut next = Self::new(self.descriptor, params, self.block).module;
        assert!(next.copy_state_from(self.module.as_ref()));
        self.module = next;
    }

    /// Plays `cables`, each an `(input, signal)`, on a stopped transport.
    pub(crate) fn play(&mut self, cables: &[(usize, &[f32])]) {
        self.play_on(cables[0].1.len(), cables, None);
    }

    /// Plays `frames` frames with `cables`, and `transport` as it is on the
    /// first of them. An input with no cable reads its default.
    pub(crate) fn play_on(&mut self, frames: usize, cables: &[(usize, &[f32])], transport: Option<TransportInfo>) {
        let inputs = self.descriptor.inputs;
        let mut feeds: Vec<Vec<f32>> = inputs
            .iter()
            .map(|port| match (port.default, &transport) {
                (PortDefault::BarPhase, Some(transport)) => (0..frames).map(|i| transport.bar_phase_at(i)).collect(),
                (PortDefault::Value(value), _) => vec![value; frames],
                _ => vec![0.0; frames],
            })
            .collect();
        let mut connected = vec![false; inputs.len()];
        for &(input, signal) in cables {
            feeds[input] = signal.to_vec();
            connected[input] = true;
        }
        let block = if transport.is_some() { frames } else { self.block };
        for start in (0..frames).step_by(block) {
            let end = (start + block).min(frames);
            let inputs: Vec<&[f32]> = feeds.iter().map(|feed| &feed[start..end]).collect();
            let mut outs = vec![vec![0.0; end - start]; self.outputs.len()];
            let mut refs: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
            let ctx = ProcessContext::new(RATE, end - start, &[]);
            let ctx = match transport {
                Some(transport) => ctx.with_transport(transport),
                None => ctx,
            };
            run_with_context(self.module.as_mut(), &ctx, &inputs, &connected, &mut refs);
            for (all, out) in self.outputs.iter_mut().zip(outs) {
                all.extend(out);
            }
        }
    }
}

/// Every output of a new module of `descriptor` over `cables`, in one block.
pub(crate) fn outputs(
    descriptor: &'static ModuleDescriptor,
    params: &[(usize, f32)],
    cables: &[(usize, &[f32])],
) -> Vec<Vec<f32>> {
    let mut player = Player::new(descriptor, params, cables[0].1.len());
    player.play(cables);
    player.outputs
}

/// The frames where a gate is high.
pub(crate) fn fires(gate: &[f32]) -> Vec<usize> {
    (0..gate.len()).filter(|&i| output_high(gate[i])).collect()
}

/// The frames where `phase` itself wraps, by the one rule the modules share.
pub(crate) fn wraps(phase: &[f32]) -> Vec<usize> {
    let mut rule = WrapDetector::new();
    (0..phase.len()).filter(|&i| rule.wrapped(phase[i])).collect()
}

/// `cycles` cycles of a rising phase, `frames` each.
pub(crate) fn ramp(frames: usize, cycles: usize) -> Vec<f32> {
    (0..frames * cycles)
        .map(|i| (i % frames) as f32 / frames as f32)
        .collect()
}

/// The same phase backward: 0 stays 0.
pub(crate) fn backward(phase: &[f32]) -> Vec<f32> {
    phase
        .iter()
        .map(|&p| {
            let back = 1.0 - (p - p.floor());
            back - back.floor()
        })
        .collect()
}

/// Phases that a trigger must read right: forward, backward, one that jumps,
/// and one that starts in the middle of a cycle.
pub(crate) fn sources() -> Vec<(&'static str, Vec<f32>)> {
    let forward = ramp(97, 9);
    let mut jumps = ramp(200, 1)[..130].to_vec();
    jumps.extend(ramp(200, 2));
    jumps.extend_from_slice(&ramp(200, 1)[150..]);
    jumps.extend_from_slice(&ramp(200, 1)[20..]);
    vec![
        ("backward", backward(&forward)),
        ("from the middle", forward[40..].to_vec()),
        ("forward", forward),
        ("jumping", jumps),
    ]
}
