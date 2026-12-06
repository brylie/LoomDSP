//! The writer of the match rows, and the tests that they are current.

use super::*;

/// Where the rows live, from the crate's root. Only the generator writes it.
const PATH: &str = "src/shaper/match_table/rows.rs";
/// How far a built value may be from the checked-in one, in dB: platforms
/// differ in the last bits of `tanh` and `powf`.
const CURRENT_WITHIN_DB: f64 = 1e-5;

/// Each Drive mode's `pre_gain_db` is the analogue gain at 1 kHz of Low
/// cut at its default and of the mode's filters before the curve, within
/// 1e-4 dB (rule 38).
#[test]
fn drive_pre_gains_match_their_filters() {
    let low_cut = Shape::LowCut {
        hz: LOW_CUT_DEFAULT_HZ,
        q: BUTTERWORTH_Q,
    };
    for mode in &DRIVE_MODES {
        let db: f32 = core::iter::once(&low_cut)
            .chain(mode.before)
            .map(|shape| shape.analogue_gain_db(FILTERS_AT_HZ))
            .sum();
        assert!(
            (f64::from(db) - mode.pre_gain_db).abs() <= 1e-4,
            "{}: the filters give {db} dB, the constant {} dB",
            mode.name,
            mode.pre_gain_db
        );
    }
}

/// Every Shaper row, in the order of [`shaper_index`].
fn shaper_rows() -> Vec<[f64; STEPS]> {
    let mut curves = vec![
        Curve::Saturate,
        Curve::SoftClip,
        Curve::HardClip,
        Curve::Fold,
        Curve::Rectify,
        Curve::HalfRectify,
    ];
    curves.extend((Order::LOWEST..=Order::HIGHEST).map(|n| Curve::Harmonic(Order::new(n))));
    for (index, &curve) in curves.iter().enumerate() {
        assert_eq!(shaper_index(curve), index);
    }
    curves
        .into_iter()
        .map(|curve| build_row(|x| curve.f(x), 0.0, f64::from(SHAPER_MOST_DB), 0.0))
        .collect()
}

/// Every Drive row, in the order of [`DRIVE_MODES`].
fn drive_rows() -> Vec<[f64; STEPS]> {
    DRIVE_MODES
        .iter()
        .map(|mode| {
            let curve = mode.curve;
            build_row(
                |x| curve.f(x),
                f64::from(mode.bias),
                f64::from(mode.most_db),
                mode.pre_gain_db,
            )
        })
        .collect()
}

/// The rows as the checked-in file: fixed text, eight values a line, each
/// rounded to 1e-6 dB, so every platform writes the same bytes.
fn rows_file(shaper: &[[f64; STEPS]], drive: &[[f64; STEPS]]) -> String {
    let mut out = String::from(
        "//! Generated data: the match rows, in dB (`docs/design/shapers.md`, rules\n\
         //! 12 and 38), from `match_table::build_row`.\n\
         //! Written by `LOOM_UPDATE_MATCH=1 cargo test -p loom-dsp match_table`;\n\
         //! do not edit it by hand.\n\
         #![allow(clippy::approx_constant, reason = \"generated levels, not constants\")]\n\n\
         use super::STEPS;\n",
    );
    let mut table = |name: &str, rows: &[[f64; STEPS]], what: &dyn Fn(usize) -> String| {
        out.push_str(&format!(
            "\n/// {}\n#[rustfmt::skip]\npub(super) static {name}: &[[f64; STEPS]] = &[\n",
            if name == "SHAPER" {
                "The Shaper's rows, at bias 0."
            } else {
                "Drive's rows, one per mode."
            }
        ));
        for (index, row) in rows.iter().enumerate() {
            out.push_str(&format!("    // {}\n    [\n", what(index)));
            for line in row.chunks(8) {
                let values: Vec<String> = line
                    .iter()
                    .map(|v| {
                        let text = format!("{v:.6}");
                        if text == "-0.000000" {
                            "0.000000".to_string()
                        } else {
                            text
                        }
                    })
                    .collect();
                out.push_str(&format!("        {},\n", values.join(", ")));
            }
            out.push_str("    ],\n");
        }
        out.push_str("];\n");
    };
    let names = ["Saturate", "Soft clip", "Hard clip", "Fold", "Rectify", "Half rectify"];
    table("SHAPER", shaper, &|i| {
        names
            .get(i)
            .map_or_else(|| format!("Harmonic {}", i - names.len() + 2), ToString::to_string)
    });
    table("DRIVE", drive, &|i| DRIVE_MODES[i].name.to_string());
    out
}

/// The checked-in rows are the ones the generator builds, within 1e-5 dB.
/// With `LOOM_UPDATE_MATCH=1` the test writes them instead.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the writer reads LOOM_UPDATE_MATCH and writes the checked-in rows, in test code only"
)]
fn the_match_table_is_current() {
    let (shaper, drive) = (shaper_rows(), drive_rows());
    if std::env::var_os("LOOM_UPDATE_MATCH").is_some_and(|v| v == "1") {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PATH);
        std::fs::write(path, rows_file(&shaper, &drive)).expect("the match rows written");
        return;
    }
    for (name, built, kept) in [
        ("Shaper", &shaper[..], rows::SHAPER),
        ("Drive", &drive[..], rows::DRIVE),
    ] {
        assert_eq!(built.len(), kept.len(), "{name}");
        for (index, (b, k)) in built.iter().zip(kept).enumerate() {
            for (step, (b, k)) in b.iter().zip(k).enumerate() {
                assert!(
                    (b - k).abs() <= CURRENT_WITHIN_DB,
                    "{name} row {index}, step {step}: built {b}, kept {k}. \
                     Run `LOOM_UPDATE_MATCH=1 cargo test -p loom-dsp match_table` and commit {PATH}."
                );
            }
        }
    }
}

/// `gain` reads a row by a straight line in dB: at a step it is that step's
/// gain, halfway between two steps it is their mean in dB, and at drive 1 it
/// is the last step. A drive outside 0 to 1, or not a number, is held.
#[test]
fn gain_reads_a_row_by_a_straight_line_in_db() {
    let as_gain = |db: f64| 10.0_f64.powf(db / 20.0) as f32;
    let close = |got: f32, want: f32| (got - want).abs() <= 4.0 * f32::EPSILON * want;
    for row in rows::SHAPER.iter().chain(rows::DRIVE) {
        for k in [0, 1, 17, 128, 200, STEPS - 2] {
            let at = k as f32 / (STEPS - 1) as f32;
            let half = (k as f32 + 0.5) / (STEPS - 1) as f32;
            assert!(close(gain(row, at), as_gain(row[k])), "step {k}");
            let mean = as_gain(0.5 * (row[k] + row[k + 1]));
            assert!(close(gain(row, half), mean), "between {k} and {}", k + 1);
        }
        assert!(close(gain(row, 1.0), as_gain(row[STEPS - 1])));
        assert_eq!(gain(row, 2.0), gain(row, 1.0));
        assert_eq!(gain(row, -1.0), gain(row, 0.0));
        assert_eq!(gain(row, f32::NAN), gain(row, 0.0));
    }
}
