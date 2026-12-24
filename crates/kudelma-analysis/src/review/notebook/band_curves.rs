//! Write each signed band difference in track order. Only one window
//! at a time is formatted. The report stores each track just once.

use super::{Fault, cell};
use serde_json::Value;
use std::io::{BufWriter, Write};
use std::path::Path;

/// Measured level, level from the peak, and share of the window, in dB.
fn values(point: &Value, peak: Option<f64>) -> [Option<f64>; 3] {
    let raw = point[0].as_f64();
    [raw, raw.zip(peak).map(|(v, p)| v - p), point[1].as_f64()]
}

/// A blank distinguishes a missing measurement from an exact match.
fn number(value: Option<f64>) -> String {
    value.map_or_else(String::new, |v| format!("{v:.3}"))
}

/// Write both tracks even after one ends. Each group has its own clock.
fn pair(out: &mut impl Write, case: &Value, first: usize, second: usize) -> std::io::Result<()> {
    let curves = &case["curves"];
    let tracks = &curves["tracks"];
    let prefix = format!(
        "{},{},{}",
        cell(&case["title"]),
        cell(&case["tracks"][first]["label"]),
        cell(&case["tracks"][second]["label"])
    );
    let peaks = [first, second].map(|i| tracks[i]["peak_dbfs"].as_f64());
    let groups = &curves["bands"];
    for (a, b) in groups[first]
        .as_array()
        .unwrap()
        .iter()
        .zip(groups[second].as_array().unwrap())
    {
        let width = a["width_ms"].as_f64().unwrap();
        let kind = if a["multiples"].is_null() { "fixed" } else { "note" };
        let tag = format!("{prefix},{kind},{},{}", a["low_hz"], a["high_hz"]);
        let x = &a["points"];
        let y = &b["points"];
        let length = |p: &Value| p.as_array().unwrap().len();
        for j in 0..length(x).max(length(y)) {
            let ms = j as f64 * width / 4.;
            write!(out, "{tag},{ms},{},{}", ms + width * 0.5, ms + width)?;
            let left = values(&x[j], peaks[0]);
            let right = values(&y[j], peaks[1]);
            for (p, q) in left.into_iter().zip(right) {
                let delta = p.zip(q).map(|(l, r)| l - r);
                write!(out, ",{},{},{}", number(p), number(q), number(delta))?;
            }
            writeln!(out, "\r")?;
        }
    }
    Ok(())
}

/// Only matched cases with two or more tracks supply band comparisons.
pub(super) fn write(path: &Path, cases: &[Value]) -> Result<(), Fault> {
    let mut out = BufWriter::new(std::fs::File::create(path)?);
    writeln!(
        out,
        "case,first,second,group,low_hz,high_hz,start_ms,centre_ms,end_ms,first_dbfs,second_dbfs,delta_db,first_shape_db,second_shape_db,shape_delta_db,first_share_db,second_share_db,share_delta_db\r"
    )?;
    for case in cases {
        if let Some(pairs) = case["curves"]["pairs"].as_array() {
            for p in pairs {
                pair(
                    &mut out,
                    case,
                    p["first"].as_u64().unwrap() as usize,
                    p["second"].as_u64().unwrap() as usize,
                )?;
            }
        }
    }
    out.flush()?;
    Ok(())
}
