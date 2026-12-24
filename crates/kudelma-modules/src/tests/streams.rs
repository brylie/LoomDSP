//! The modules' random streams never start alike at their default seeds
//! (rand.rs, [`crate::rand::Streams`]).

use super::lists::STREAMS;
use crate::osc;
use kudelma_core::shared_names::SEED;

/// The words every stream of every module starts from at the module's
/// default seed, on every channel (16 voices of two sides) and lane, are
/// all different, so a patch at default seeds never shares a stream between
/// modules, voices, sides, or lanes. Noise's generator also starts a second
/// stream from its word with [`kudelma_dsp::noise::AUX_SALT`], so that word is
/// in the check too. If this ever fails, change the key of one of the two
/// modules it names.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads each module's `seed`, a name many share (ADR-0080)"
)]
fn no_two_streams_start_alike_at_default_seeds() {
    let mut words: Vec<(u32, String)> = Vec::new();
    for streams in STREAMS {
        let d = streams.descriptor;
        let seed = d
            .param_index(SEED)
            .map(|i| crate::rand::seed_from(d.params[i].default))
            .unwrap_or_else(|| panic!("{} has streams but no seed parameter", d.id));
        for channel in 0..32 {
            for lane in 0..streams.lanes {
                let word = streams.word(seed, channel, lane);
                words.push((word, format!("{} channel {channel} lane {lane}", d.id)));
                if std::ptr::eq(d, &osc::NOISE) {
                    words.push((
                        word ^ kudelma_dsp::noise::AUX_SALT,
                        format!("{} channel {channel} pink rows", d.id),
                    ));
                }
            }
        }
    }
    words.sort();
    for pair in words.windows(2) {
        assert_ne!(pair[0].0, pair[1].0, "{} and {} start alike", pair[0].1, pair[1].1);
    }
}

/// Every built-in module with a seed parameter draws its random numbers
/// through declared streams, and is in [`STREAMS`], so the check above
/// covers it.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: finds every module with a `seed`, a name many share (ADR-0080)"
)]
fn every_seeded_module_declares_its_streams() {
    let missing: Vec<&str> = crate::ALL
        .iter()
        .filter(|d| d.param_index(SEED).is_some())
        .filter(|d| !STREAMS.iter().any(|s| std::ptr::eq(s.descriptor, **d)))
        .map(|d| d.id)
        .collect();
    assert!(missing.is_empty(), "seeded modules not in STREAMS: {missing:?}");
}
