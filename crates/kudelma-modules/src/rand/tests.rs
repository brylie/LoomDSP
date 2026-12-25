use super::*;
use kudelma_core::ModuleConfig;
use kudelma_core::testing::run;

/// Runs the module over the inputs in blocks of `block` frames.
fn process(mode: f32, input: &[f32], trigger: &[f32], block: usize) -> Vec<f32> {
    let ModuleRole::Dsp(create) = SAMPLE_HOLD.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: block,
    });
    m.set_param(0, mode);
    m.reset();
    let mut out = vec![0.0; input.len()];
    for start in (0..input.len()).step_by(block) {
        let end = (start + block).min(input.len());
        run(
            m.as_mut(),
            48_000.0,
            &[&input[start..end], &trigger[start..end]],
            &[true, true],
            &mut [&mut out[start..end]],
            &[],
        );
    }
    out
}

/// Sample takes the input on the frame of the rising edge, at any block
/// size; Track follows the input while the trigger is high.
#[test]
fn samples_on_the_edge_and_tracks_while_high() {
    let input: Vec<f32> = (0..12).map(|i| i as f32).collect();
    let mut trigger = vec![0.0; 12];
    trigger[3..6].fill(1.0);
    trigger[9] = 1.0;
    let sampled = [0.0, 0.0, 0.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 9.0, 9.0, 9.0];
    let tracked = [0.0, 0.0, 0.0, 3.0, 4.0, 5.0, 5.0, 5.0, 5.0, 9.0, 9.0, 9.0];
    for block in [1, 5, 12] {
        assert_eq!(process(0.0, &input, &trigger, block), sampled, "sample, block {block}");
        assert_eq!(process(1.0, &input, &trigger, block), tracked, "track, block {block}");
    }
}

/// A stream's word holds the seed, side, lane, and voice below the module's
/// key, and different voices, sides, and lanes give different streams.
#[test]
fn voice_streams_have_distinct_identity_bits() {
    // Random uses one lane; two are declared here to check the lane bits.
    let streams = Streams::of(&RANDOM, 2);
    let key = u64::from(key_of(RANDOM.id)) << 32;
    let fold = kudelma_dsp::random::fold_wide;
    assert_eq!(streams.word(42, 0, 0), fold(key | 42));
    assert_eq!(RANDOM_STREAMS.word(42, 0, 0), fold(key | 42));
    assert_eq!(streams.word(42, 1, 1), fold(key | 42 | 1 << 16 | 1 << 17));
    assert_eq!(streams.word(42, 2, 0), fold(key | 42 | 1 << 24));
    let mut words = Vec::new();
    for voice in 0..16 {
        for side in 0..2 {
            for lane in 0..2 {
                let next = streams.word(42, voice * 2 + side, lane);
                assert!(!words.contains(&next));
                words.push(next);
            }
        }
    }
}

/// The 32-bit FNV-1a hash of `text`, from the algorithm's published start
/// value.
fn fnv(text: &str) -> u32 {
    text.bytes().fold(0x811C_9DC5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// The hash these tests compare with is FNV-1a: its published results for no
/// bytes and for "a".
#[test]
fn the_reference_hash_is_fnv_1a() {
    assert_eq!(fnv(""), 0x811C_9DC5);
    assert_eq!(fnv("a"), 0xE40C_292C);
}

/// A built-in module's key is the hash its first ID had, with the prefix
/// `loom.`, so the change to `core.` changed no module's streams (ADR-0100).
#[test]
fn a_key_is_the_hash_of_the_first_prefix_and_the_rest_of_the_id() {
    assert_eq!(KEY_START, fnv("loom."));
    for streams in [RANDOM_STREAMS, CHANCE_STREAMS] {
        let id = streams.descriptor.id;
        let rest = id.strip_prefix("core.").unwrap();
        assert_eq!(streams.key, fnv(&format!("loom.{rest}")), "{id}");
    }
}

/// Only the built-in prefix is left out of a key. An ID with another prefix
/// counts in full.
#[test]
fn a_key_counts_every_other_prefix() {
    assert_eq!(key_of("test.random"), fnv("loom.test.random"));
    assert_eq!(key_of("cor"), fnv("loom.cor"));
}

/// Two modules at the same seed, side, and lane draw different numbers.
#[test]
fn modules_draw_apart_at_the_same_seed() {
    assert_ne!(RANDOM_STREAMS.rng(1, 0, 0), CHANCE_STREAMS.rng(1, 0, 0));
}

/// A module that got a new name draws the numbers it drew under its first
/// one, so no patch changes its sound (ADR-0104). The old names stand without
/// `core.`, so the rename script does not change them.
#[test]
fn a_renamed_module_keeps_its_random_numbers() {
    for (streams, was) in [
        (&crate::phys::BROWNIAN_STREAMS, "phys.brownian"),
        (&crate::field::VORONOI_STREAMS, "field.voronoi"),
        (&crate::gate::automaton::AUTOMATON_STREAMS, "seq.automaton"),
        (&crate::gate::markov::MARKOV_STREAMS, "seq.markov"),
    ] {
        assert_ne!(key_of(streams.descriptor.id), key_of(was), "the ID is new");
        assert_eq!(streams.key, key_of(was), "{}", streams.descriptor.id);
    }
}

/// Stating a first name changes the key and nothing else: the streams still
/// belong to the same module and use as many lanes.
#[test]
fn a_first_name_changes_only_the_key() {
    let now = Streams::of(&RANDOM, 3);
    let kept = Streams::of(&RANDOM, 3).first_named("rand.first");
    assert_eq!(kept.key, key_of("rand.first"));
    assert_ne!(kept.rng(1, 0, 0), now.rng(1, 0, 0));
    assert_eq!(kept.descriptor.id, now.descriptor.id);
    assert_eq!(kept.lanes, now.lanes);
}
