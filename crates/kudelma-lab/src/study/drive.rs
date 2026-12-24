//! One violin E5 heard with the body filter at three settings, and with a
//! stroke that leans in. The measurements are made before the preview's
//! high-pass filter.

use super::Failure;
use kudelma_analysis::review::Fault;
use kudelma_analysis::review::notebook::{Case, Report, Track, csv_rows};
use kudelma_analysis::review::read::{digest, digest_samples, write_float};
use kudelma_analysis::review::signals::{RATE, Spectra, band, db, highpass, level, peak};
use kudelma_dsp::bowed::{Bowed, Instrument, Play, Settings};
use serde_json::{Value, json};

/// The body settings that are compared, with the names the page shows.
const STAGES: [(&str, f32); 3] = [("Body 0%", 0.0), ("Stock 80%", 0.8), ("Body 100%", 1.0)];

/// The sample where the stock note starts.
const ONSET: usize = 5040;

/// The pitch of E5, in hertz.
const E5: f64 = 659.255_114;

/// The length of the note that `drive` plays, in seconds.
pub const GATE: f64 = 1.125;

/// The sample where the note starts: after 100 ms of rest.
const START: usize = 4800;

/// The sample where a note held for `gate` seconds is let go.
fn release(gate: f64) -> usize {
    START + (gate * RATE as f64).round() as usize
}

/// The samples of the gesture: the rest, the note, and 1.4 s for the
/// release, as the lab's own scene of the note has them.
fn frames(gate: f64) -> usize {
    (((gate + 1.5) * 1e3).round() / 1e3 * RATE as f64).round() as usize
}

/// The seed of the bow's noise, the lab's own.
const SEED: u32 = 0x7669_6f6c;

/// Plays the gesture with the body filter mixed in by `body`, the note held
/// for `gate` seconds. With `shaped` the speed and the weight rise over
/// 800 ms as the bow moves to the bridge.
fn stroke(body: f32, shaped: bool, gate: f64) -> Vec<f64> {
    let end = release(gate);
    let mut engine = Bowed::new(RATE as f32, SEED);
    let mut settings = Settings::usual(Instrument::Violin);
    settings.body = body;
    (0..frames(gate))
        .map(|i| {
            if shaped {
                let t = ((i as f32 - START as f32) / RATE as f32).max(0.0);
                let k = (t / 0.8).min(1.0);
                let u = k * k * (3.0 - 2.0 * k);
                settings.speed = 0.105 + 0.20 * u;
                settings.weight = 0.32 + 0.13 * u;
                settings.place = 0.115 - 0.03 * u;
            }
            let play = Play {
                hz: if i < START { 220.0 } else { 659.255_1 },
                gate: (START..end).contains(&i),
                strike: (i == START).then_some(1.0),
                arm: 0.0,
            };
            f64::from(engine.tick(&settings, play))
        })
        .collect()
}

/// The gesture at the usual body setting, with the note held for `gate`
/// seconds, checked to be the lab's own render of that note, sample for
/// sample.
///
/// # Errors
///
/// When the two differ: the lab's defaults or the gesture have moved.
fn stock_checked(stock: &[f64], gate: f64) -> Result<(), Fault> {
    if stroke(0.8, false, gate) != stock {
        return Err(Fault::new(
            "E5 stock mismatch against the lab. Check the build, defaults and gesture.",
        ));
    }
    Ok(())
}

/// Measures five windows of `x`, at fixed times from the stock onset.
fn measure(spectra: &Spectra, x: &[f64]) -> Result<Vec<Vec<(&'static str, Value)>>, Fault> {
    let mut rows = Vec::new();
    for (label, a, b) in [
        ("attack", 0, 80),
        ("body", 180, 550),
        ("early", 120, 185),
        ("late", 870, 935),
        ("tail", 1185, 1285),
    ] {
        let w = &x[ONSET + 48 * a..ONSET + 48 * b];
        let p = spectra.power(w);
        let mean = w.iter().sum::<f64>() / w.len() as f64;
        let centred: Vec<f64> = w.iter().map(|v| v - mean).collect();
        let partial = |k: f64| Ok::<f64, Fault>(db(peak(&p, k * E5, 25.0)?.1));
        rows.push(vec![
            ("window", json!(label)),
            ("start_ms", json!(a)),
            ("end_ms", json!(b)),
            ("mean", json!(mean)),
            ("ac_db", json!(level(&centred))),
            (
                "upper_db",
                json!(db(band(&p, 3600.0, 12_000.0)) - db(band(&p, 80.0, 12_000.0))),
            ),
            ("h2_db", json!(partial(2.0)? - partial(1.0)?)),
            ("h3_db", json!(partial(3.0)? - partial(1.0)?)),
            ("h6_db", json!(partial(6.0)? - partial(1.0)?)),
        ]);
    }
    Ok(rows)
}

/// The track of the stroke that leans in, the note held for `gate` seconds
/// as in `stock`. Its sound is kept as `shaped.wav`.
///
/// # Errors
///
/// When `stock` is not this gesture at the usual settings, or the file
/// cannot be written.
pub fn shaped(report: &mut Report, stock: &[f64], gate: f64) -> Result<Track, Failure> {
    stock_checked(stock, gate)?;
    report.info.insert(
        "e5".into(),
        json!({ "stock_exact": true, "seed": "0x76696f6c", "gate_frames": [START, release(gate)], "origin_frame": ONSET }),
    );
    let lean = stroke(0.8, true, gate);
    let path = report.out.join("shaped.wav");
    write_float(&path, &lean)?;
    let meta = json!({
        "sha256": digest(&path)?,
        "file": "shaped.wav",
        "stroke": "800 ms smoothstep",
        "speed": [0.105, 0.305],
        "weight": [32, 45],
        "place": [11.5, 8.5],
    });
    Ok(Track::mono("Shaped", lean, meta))
}

/// Adds the two cases: the body filter at three settings, and the stock
/// stroke against the one that leans in. Writes `drive.csv`, the
/// measurements before any preview filter.
///
/// # Errors
///
/// As [`shaped`].
pub fn add(report: &mut Report, stock: &[f64]) -> Result<(), Failure> {
    let gesture = shaped(report, stock, GATE)?;
    let (mut tracks, mut table) = (Vec::new(), Vec::<Vec<Value>>::new());
    for (name, body) in STAGES {
        let x = stroke(body, false, GATE);
        let rows = measure(&report.spectra, &x)?;
        if table.is_empty() {
            table.push(
                std::iter::once(json!("stage"))
                    .chain(rows[0].iter().map(|(k, _)| json!(k)))
                    .collect(),
            );
        }
        for row in &rows {
            table.push(
                std::iter::once(json!(name))
                    .chain(row.iter().map(|(_, v)| v.clone()))
                    .collect(),
            );
        }
        let windows: Vec<Value> = rows
            .into_iter()
            .map(|row| Value::Object(row.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()))
            .collect();
        tracks.push(Track::mono(
            name,
            highpass(&x, 65.0),
            json!({ "unfiltered_windows": windows, "sha256": digest_samples(&x) }),
        ));
    }
    csv_rows(&report.out.join("drive.csv"), &table)?;
    report.case(&Case {
        title: "E5 · the body filter".into(),
        group: "Signal path".into(),
        tracks,
        hz: Some(E5),
        matched: Some(1.125),
        origin: Some(ONSET),
        note: "All previews and plots use a 65 Hz high-pass. Body 0% retains a low cut. See drive.csv for unfiltered measurements.".into(),
        ..Case::default()
    })?;
    report.case(&Case {
        title: "E5 · lean into the stroke".into(),
        group: "Gesture".into(),
        tracks: vec![
            Track::mono("Stock", stock.to_vec(), json!({ "sha256": digest_samples(stock) })),
            gesture,
        ],
        hz: Some(E5),
        matched: Some(1.125),
        note: "Same gate and seed. Speed and weight rise as the bow moves closer to the bridge.".into(),
        ..Case::default()
    })?;
    Ok(())
}

#[cfg(test)]
mod tests;
