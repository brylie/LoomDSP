use super::bits::{FROM_BITS, FromBits, TO_BITS, ToBits};
use kudelma_core::testing::run;
use kudelma_core::{Module, ModuleConfig, ModuleDescriptor, ModuleRole};

const RATE: f32 = 48_000.0;

/// A module of `descriptor` with `bits` bits.
fn module(descriptor: &ModuleDescriptor, index: usize, bits: f32) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = descriptor.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    m.set_param(index, bits);
    m.reset();
    m
}

/// The eight bit outputs of Number to Bits for one input value.
fn to_bits(m: &mut dyn Module, value: f32) -> [bool; 8] {
    let mut outs = [[0.0f32; 1]; 8];
    let [b1, b2, b3, b4, b5, b6, b7, b8] = &mut outs;
    run(
        m,
        RATE,
        &[&[value]],
        &[true],
        &mut [b1, b2, b3, b4, b5, b6, b7, b8],
        &[],
    );
    outs.map(|o| o[0] == 1.0)
}

/// The output of Bits to Number for eight bit gates.
fn from_bits(m: &mut dyn Module, bits: [bool; 8]) -> f32 {
    let levels = bits.map(|b| [if b { 1.0f32 } else { 0.0 }]);
    let inputs: Vec<&[f32]> = levels.iter().map(|l| l.as_slice()).collect();
    let mut out = [0.0];
    run(m, RATE, &inputs, &[true; 8], &mut [&mut out], &[]);
    out[0]
}

/// The code the bits spell, bit 1 lowest.
fn code(bits: [bool; 8]) -> u32 {
    bits.iter().enumerate().map(|(i, &b)| u32::from(b) << i).sum()
}

/// A Counter of 8 steps gives a phase of k / 8; with 3 bits that counts 0 to
/// 7 in binary (spec).
#[test]
fn a_counter_of_eight_counts_in_binary() {
    let mut m = module(&TO_BITS, ToBits::BITS, 3.0);
    for step in 0..8 {
        let bits = to_bits(m.as_mut(), step as f32 / 8.0);
        assert_eq!(code(bits), step, "step {step}");
    }
}

/// A round trip gives the input back, rounded down to `n` bits (spec).
#[test]
fn round_trip_quantises_to_n_bits() {
    for n in 1..=8 {
        let mut to = module(&TO_BITS, ToBits::BITS, n as f32);
        let mut from = module(&FROM_BITS, FromBits::BITS, n as f32);
        let steps = (1u32 << n) as f32;
        for k in 0..=200 {
            let x = k as f32 / 200.0;
            let back = from_bits(from.as_mut(), to_bits(to.as_mut(), x));
            let want = ((x * steps).floor().min(steps - 1.0)) / steps;
            assert_eq!(back, want, "{n} bits, {x}");
        }
    }
}

/// Outputs past `bits` stay low, and inputs past `bits` are ignored (spec).
#[test]
fn bits_past_count_are_zero() {
    let mut m = module(&TO_BITS, ToBits::BITS, 2.0);
    let bits = to_bits(m.as_mut(), 0.99);
    assert_eq!(bits, [true, true, false, false, false, false, false, false]);
    let mut m = module(&FROM_BITS, FromBits::BITS, 2.0);
    assert_eq!(
        from_bits(m.as_mut(), [false, false, true, true, true, true, true, true]),
        0.0
    );
}

/// The top code reads `1 − 2⁻ⁿ`, never 1, and an input of 1 or more gives the
/// top code (spec).
#[test]
fn top_code_reads_one_minus_lsb() {
    let mut to = module(&TO_BITS, ToBits::BITS, 8.0);
    assert_eq!(code(to_bits(to.as_mut(), 1.0)), 255);
    assert_eq!(code(to_bits(to.as_mut(), 7.0)), 255);
    assert_eq!(code(to_bits(to.as_mut(), -1.0)), 0);
    let mut from = module(&FROM_BITS, FromBits::BITS, 8.0);
    assert_eq!(from_bits(from.as_mut(), [true; 8]), 1.0 - 1.0 / 256.0);
}

/// An input that is not finite holds the code (spec).
#[test]
fn a_non_finite_input_holds_the_code() {
    let mut m = module(&TO_BITS, ToBits::BITS, 8.0);
    let before = to_bits(m.as_mut(), 0.5);
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(to_bits(m.as_mut(), value), before);
    }
}

/// A held value is quantised again at the bits in use now, so lowering
/// `bits` while the input is not finite gives the value's top bits, not the
/// low bits of the old code.
#[test]
fn a_held_value_is_quantised_at_the_current_bits() {
    let mut m = module(&TO_BITS, ToBits::BITS, 8.0);
    assert_eq!(code(to_bits(m.as_mut(), 0.75)), 192);
    m.set_param(ToBits::BITS, 2.0);
    assert_eq!(code(to_bits(m.as_mut(), f32::NAN)), 3);
}

/// The `code` display a module shows now.
fn code_shown(m: &dyn Module) -> f32 {
    let mut values = [f32::NAN];
    m.displays(&mut values);
    values[0]
}

/// Number to Bits shows the code it sends, which is the lamps' mask.
#[test]
fn number_to_bits_shows_the_code_it_sends() {
    let mut m = module(&TO_BITS, ToBits::BITS, 3.0);
    let bits = to_bits(m.as_mut(), 5.0 / 8.0);
    assert_eq!(code(bits), 5);
    assert_eq!(code_shown(m.as_ref()), 5.0);
    m.reset();
    assert_eq!(code_shown(m.as_ref()), 0.0);
}

/// Bits to Number shows the code it reads through the gate thresholds: a
/// bit above the high threshold counts, one below the low threshold does
/// not, and a bit past Bits never does (ADR-0068).
#[test]
fn bits_to_number_shows_the_code_it_reads() {
    let mut m = module(&FROM_BITS, FromBits::BITS, 3.0);
    let level = |l: f32| [l];
    let levels = [
        level(0.9),
        level(0.05),
        level(0.9),
        level(0.0),
        level(0.0),
        level(0.0),
        level(0.0),
        level(1.0),
    ];
    let inputs: Vec<&[f32]> = levels.iter().map(|l| l.as_slice()).collect();
    let mut out = [0.0];
    run(m.as_mut(), RATE, &inputs, &[true; 8], &mut [&mut out], &[]);
    assert_eq!(code_shown(m.as_ref()), 5.0);
    m.reset();
    assert_eq!(code_shown(m.as_ref()), 0.0);
}
