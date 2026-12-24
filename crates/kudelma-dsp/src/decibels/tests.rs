use super::*;

/// Unity, half gain, and a tenth of full scale agree in both directions.
#[test]
fn decibels_match_known_gains() {
    for (db, gain) in [(0.0, 1.0), (-6.0206, 0.5), (-20.0, 0.1)] {
        assert!((db_to_gain(db) - gain).abs() < 1e-6);
        assert!((gain_to_db(gain) - db).abs() < 1e-5);
        assert!((gain_to_db_f64(f64::from(gain)) - f64::from(db)).abs() < 1e-6);
    }
    assert_eq!(gain_to_db(0.0), f32::NEG_INFINITY);
    assert_eq!(gain_to_db_f64(0.0), f64::NEG_INFINITY);
}

/// `db_to_gain` goes through the exact power of 2: within one `f32` ulp of
/// `10^(db / 20)` worked out in `f64`, over -120 to 24 dB. (The old
/// `10f32.powf(db / 20)` rounded `db / 20` to `f32` first and missed by up
/// to several ulps at -120 dB.)
#[test]
fn db_to_gain_is_close_to_powf_and_pinned() {
    for i in -12_000..=2_400 {
        let db = i as f32 * 0.01;
        let ours = db_to_gain(db);
        let theirs = 10.0_f64.powf(f64::from(db) / 20.0) as f32;
        let ulps = (ours.to_bits() as i64 - theirs.to_bits() as i64).abs();
        assert!(ulps <= 1, "{db} dB: {ours} against {theirs}");
    }
    assert_eq!(db_to_gain(0.0), 1.0);
    assert_eq!(db_to_gain(20.0), 10.0);
    assert_eq!(db_to_gain(f32::NEG_INFINITY), 0.0);
}

/// `gain_to_db` is within one `f32` ulp of `20 log10(g)` worked out in `f64`,
/// from -140 dB to +40 dB, and `power_to_db` of a squared gain is the same
/// level. Powers of 2 give whole multiples of `20 log10(2)`.
#[test]
fn gain_to_db_is_close_to_log10_and_exact_on_powers_of_two() {
    for i in -14_000..=4_000 {
        let gain = db_to_gain(i as f32 * 0.01);
        let ours = gain_to_db(gain);
        let theirs = (20.0 * f64::from(gain).log10()) as f32;
        let ulps = (ours.to_bits() as i64 - theirs.to_bits() as i64).abs();
        assert!(ulps <= 1, "{gain}: {ours} against {theirs}");
        let squared = f64::from(gain) * f64::from(gain);
        assert!((f64::from(power_to_db(squared as f32)) - f64::from(ours)).abs() < 1e-4);
    }
    for octaves in -20..=20 {
        let gain = 2f32.powi(octaves);
        assert_eq!(gain_to_db(gain), (f64::from(octaves) * DB_PER_OCTAVE) as f32);
    }
    assert_eq!(gain_to_db(1.0), 0.0);
    assert_eq!(power_to_db(0.0), f32::NEG_INFINITY);
    assert!(gain_to_db(-1.0).is_nan());
}
