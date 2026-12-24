//! Golden bits of the exact functions and the decibel conversions: taken from
//! this code's own output, and the same on every target, WebAssembly included.
//! `mise run same-bits` runs these tests under WebAssembly too, and CI runs it on
//! Linux, so a value that differs anywhere fails (dsp-algorithms.md, What a caller
//! must do).

use kudelma_dsp::additive::tilt;
use kudelma_dsp::decibels::gain_to_db;
use kudelma_dsp::exact::{atan2, exp, exp_m1, exp2, ln, log2, sin_cos};

/// The same bits on every machine: these were taken from this code's own
/// output, and CI checks them on another platform.
#[test]
fn sin_cos_golden_bits() {
    let cases: [(f64, u64, u64); 7] = [
        (0.5, 0x3fde_aee8_744b_05f0, 0x3fec_1528_065b_7d50),
        (1.0, 0x3fea_ed54_8f09_0cee, 0x3fe1_4a28_0fb5_068c),
        (-2.5, 0xbfe3_26af_0dcf_cab0, 0xbfe9_a2f7_ef85_8b7d),
        (3.0, 0x3fc2_1038_6db6_d55b, 0xbfef_ae04_be85_e5d2),
        (10.0, 0xbfe1_689e_f5f3_4f53, 0xbfea_d9ac_890c_6b1f),
        (100.25, 0xbfd1_bf00_980d_c35d, 0x3fee_bec7_2ba6_b0ec),
        (-1_234.567_8, 0xbfb3_fa00_084e_e3dd, 0xbfef_e705_3dc3_1387),
    ];
    for (x, s, c) in cases {
        let (got_s, got_c) = sin_cos(x);
        assert_eq!((got_s.to_bits(), got_c.to_bits()), (s, c), "{x}");
    }
}

/// The same bits on every machine: taken from this code's own output, and
/// CI checks them on another platform.
#[test]
fn exp2_golden_bits() {
    let cases: [(f32, u32); 8] = [
        (0.1, 0x3f89_2fdf),
        (0.3, 0x3f9d_9624),
        (1.7, 0x404f_efc6),
        (-2.25, 0x3e57_44fd),
        (9.9, 0x446e_db3c),
        (-13.37, 0x38c6_169d),
        (0.123_456_7, 0x3f8b_6f8d),
        (19.5, 0x4935_04f3),
    ];
    for (x, bits) in cases {
        assert_eq!(exp2(x).to_bits(), bits, "{x}");
    }
}

/// The same bits on every machine: taken from this code's own output, and CI checks
/// them on another platform.
#[test]
fn ln_and_atan2_golden_bits() {
    let cases: [(f64, f64, u64, u64); 4] = [
        (0.3, 0.7, 0xbff3_4378_fcbd_a720, 0x3fd9_e9bf_3d20_dc73),
        (2.5, -1.1, 0x3fed_5240_f0e0_e077, 0x3fff_c3cd_4a29_1e0f),
        (1234.5, 6.0, 0x401c_7943_6f81_8745, 0x3ff9_0e13_0277_5fd7),
        (1e-5, 1.0, 0xc027_069e_2aa2_aa5b, 0x3ee4_f8b5_88e0_6854),
    ];
    for (x, along, log, angle) in cases {
        let got = (ln(x).to_bits(), atan2(x, along).to_bits());
        assert_eq!(got, (log, angle), "{x} {along}: {:#x} {:#x}", got.0, got.1);
    }
}

/// Golden bits of `e^x` and `e^x - 1`, on both sides of where the second changes its way
/// of working. CI checks them on another platform.
#[test]
fn exp_golden_bits() {
    let cases: [(f32, u32, u32); 9] = [
        (-20.5, 0x30ab_d1d8, 0xbf80_0000),
        (-1.7, 0x3e3b_1163, 0xbf51_3ba7),
        (-0.350_1, 0x3f34_61d2, 0xbe97_3c5c),
        (-0.349_9, 0x3f34_6b0f, 0xbe97_29e3),
        (1e-4, 0x3f80_0347, 0x38d1_b9c6),
        (0.349_9, 0x3fb5_9f5b, 0x3ed6_7d6d),
        (0.350_1, 0x3fb5_a8a8, 0x3ed6_a2a0),
        (3.3, 0x41d8_e6af, 0x41d0_e6af),
        (42.42, 0x5e12_f19f, 0x5e12_f19f),
    ];
    for (x, power, less) in cases {
        assert_eq!((exp(x).to_bits(), exp_m1(x).to_bits()), (power, less), "{x}");
    }
}

/// The same bits on every machine: taken from this code's own output, and CI checks
/// them on another platform.
#[test]
fn log2_golden_bits() {
    let cases: [(f64, u64); 5] = [
        (0.3, 0xbffb_ca9c_6f53_897b),
        (3.0, 0x3ff9_5c01_a39f_bd69),
        (1000.0, 0x4023_ee7b_471b_3a95),
        (1e-5, 0xc030_9c11_65ec_0627),
        (1.414, 0x3fdf_fc6e_254a_20b8),
    ];
    for (x, bits) in cases {
        assert_eq!(log2(x).to_bits(), bits, "{x}: {:#x}", log2(x).to_bits());
    }
}

/// The same bits on every machine: taken from this code's own output, and CI
/// checks them on another platform.
#[test]
fn gain_to_db_golden_bits() {
    let cases: [(f32, u32); 4] = [
        (0.5, 0xc0c0_a8c1),
        (0.1, 0xc1a0_0000),
        (1.7, 0x4093_7cc1),
        (3.98, 0x413f_f66c),
    ];
    for (gain, bits) in cases {
        let got = gain_to_db(gain).to_bits();
        assert_eq!(got, bits, "{gain}: {got:#x}");
    }
}

/// The Additive's Slope gives the same bits on every machine: a separate
/// Python calculation of the same steps gives these too.
#[test]
fn slope_golden_bits() {
    let cases: [(usize, f64, u64); 4] = [
        (3, 0.7, 0x4001_42e8_1c88_9914),
        (64, -1.3, 0x3f72_6111_86ba_e673),
        (10, 2.0, 0x4058_ffff_ffff_ffff),
        (47, -0.25, 0x3fd8_716c_2494_95a9),
    ];
    for (k, slope, bits) in cases {
        let got = tilt(k, slope, 0.0).to_bits();
        assert_eq!(got, bits, "partial {k} at {slope}: {got:#x}");
    }
}
