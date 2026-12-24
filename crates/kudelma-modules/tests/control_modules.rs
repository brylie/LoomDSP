//! End-to-end checks for the control modules (control-modules.md).

use kudelma_core::testing::run;
use kudelma_core::{Module, ModuleConfig, ModuleDescriptor, ParamKey, param};
use kudelma_modules::logic;

const RATE: f32 = 48_000.0;

/// A module of type `descriptor`, with these parameters.
fn module(descriptor: &'static ModuleDescriptor, params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let create = descriptor.role.factory().expect("a DSP module");
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    for &(key, value) in params {
        m.set_param(key.index(), value);
    }
    m.reset();
    m
}

/// A Counter of 8 steps into Number to Bits with 3 bits counts 0 to 7 in
/// binary, and back to 0 after the wrap (control-modules.md, Goal).
#[test]
fn a_counter_of_eight_counts_in_binary() {
    let mut counter = module(&logic::COUNTER, &[(param!(logic::COUNTER, "steps"), 8.0)]);
    let mut bits = module(&logic::TO_BITS, &[(param!(logic::TO_BITS, "bits"), 3.0)]);
    let frames = 10 * 20;
    // A trigger every 20 frames, ten in all.
    let clock: Vec<f32> = (0..frames).map(|i| if i % 20 < 5 { 1.0 } else { 0.0 }).collect();
    let reset = vec![0.0; frames];
    let (mut phase, mut wrap) = (vec![0.0; frames], vec![0.0; frames]);
    run(
        counter.as_mut(),
        RATE,
        &[&clock, &reset],
        &[true, false],
        &mut [&mut phase, &mut wrap],
        &[],
    );
    let mut outs = vec![vec![0.0; frames]; 8];
    {
        let mut refs: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
        run(bits.as_mut(), RATE, &[&phase], &[true], &mut refs, &[]);
    }
    let codes: Vec<u32> = (0..10)
        .map(|step| {
            let i = step * 20 + 10;
            (0..3).map(|bit| u32::from(outs[bit][i] == 1.0) << bit).sum()
        })
        .collect();
    assert_eq!(codes, [0, 1, 2, 3, 4, 5, 6, 7, 0, 1]);
    assert!(
        outs[3..].iter().all(|o| o.iter().all(|&v| v == 0.0)),
        "bits past 3 stay low"
    );
}
