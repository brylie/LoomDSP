//! A second performance, with the wheel set by the actual notes in the
//! two sounds. Keep the unbent performance and the recording as they are.

use super::{Case, HEARD, Path, Play, Recording, Result, Tour, Track, Value, bounds, csv_rows, json};
use kudelma_analysis::review::intonation::{Reading, measure};
use kudelma_analysis::tone::cents;

/// A gap of a semitone or more calls for checking the take and key.
const SEMITONE: f64 = 100.0;
/// The same five cents as the pitch target for a keyboard note.
const CLOSE: f64 = 5.0;
/// The MIDI note module has a two-semitone wheel unless told otherwise.
const WHEEL: f64 = 2.0 * SEMITONE;

/// One row per sound measured, including any that could not be matched.
pub(super) struct Table(Vec<Vec<Value>>);

/// One key and the pitch that was actually played, if known.
struct Target<'a> {
    item: &'a Recording,
    key_hz: f64,
    heard: Option<f64>,
    held: u16,
    ms: usize,
}

/// Which sound gave a reading.
#[derive(Clone, Copy)]
enum Take {
    Recording,
    Key(u16),
    Bent(u16, i16),
}

impl Table {
    /// Start a table beside the regular comparison of all six velocities.
    pub(super) fn new() -> Self {
        let header = [
            "recording",
            "instrument",
            "key",
            "source",
            "velocity",
            "bend",
            "key_hz",
            "windows",
            "agreed",
            "spacing_hz",
            "period_hz",
            "spread_cents",
            "pitch_hz",
            "from_key_cents",
            "from_recording_cents",
            "matched",
        ];
        Self(vec![header.into_iter().map(Value::from).collect()])
    }

    /// Omit the file when no pitched string was compared.
    pub(super) fn save(self, out: &Path) -> Result<()> {
        if self.0.len() > 1 {
            csv_rows(&out.join("pitch.csv"), &self.0)?;
        }
        Ok(())
    }

    /// Keep a doubtful estimate and its evidence separate from a usable pitch.
    fn push(&mut self, target: &Target<'_>, take: Take, reading: Reading, matched: bool) {
        let (source, velocity, bend) = match take {
            Take::Recording => ("recording", None, None),
            Take::Key(v) => ("key", Some(v), Some(0)),
            Take::Bent(v, b) => ("bend", Some(v), Some(b)),
        };
        let pitch = reading.pitch();
        self.0.push(vec![
            json!(target.item.id),
            json!(target.item.voice),
            json!(target.item.key),
            json!(source),
            json!(velocity),
            json!(bend),
            json!(target.key_hz),
            json!(reading.windows),
            json!(reading.agreed),
            json!(reading.spacing_hz),
            json!(reading.period_hz),
            json!(reading.spread_cents),
            json!(pitch),
            json!(pitch.map(|hz| cents(hz, target.key_hz))),
            json!(pitch.zip(target.heard).map(|(hz, r)| cents(hz, r))),
            json!(matched),
        ]);
    }

    /// One velocity, either already in tune or played again with a bend.
    /// Record every measurement even if no alternative reaches the target.
    fn performance(
        &mut self,
        tour: &mut Tour<'_>,
        target: &Target<'_>,
        voice: &mut Track,
        velocity: u16,
    ) -> Result<Option<(Track, String)>> {
        let original = measure(&tour.report.spectra, &voice.sound.left);
        voice.meta["intonation"] = json!(original);
        let bend = target.wheel(original);
        self.push(target, Take::Key(velocity), original, bend == Some(0));
        let Some(bend) = bend else { return Ok(None) };
        let (mut track, pitch) = if bend == 0 {
            (voice.clone(), original)
        } else {
            let (track, pitch) = target.render(tour, velocity, bend)?;
            let close = target.close(pitch);
            self.push(target, Take::Bent(velocity, bend), pitch, close);
            if !close {
                return Ok(None);
            }
            (track, pitch)
        };
        let Some((hz, goal)) = pitch.pitch().zip(target.heard) else {
            return Ok(None);
        };
        track.label = format!("Voice at {velocity}");
        track.meta["intonation"] = json!(pitch);
        let gap = format!("velocity {velocity} at {hz:.2} Hz ({:+.1} cents)", cents(hz, goal));
        Ok(Some((track, gap)))
    }

    /// Inspect the unbent sounds first. The original cases and their
    /// listening gains stay available even when no pitch is found.
    pub(super) fn compare(
        &mut self,
        tour: &mut Tour<'_>,
        item: &Recording,
        case: &mut Case,
        held: u16,
        ms: usize,
    ) -> Result<Option<Case>> {
        if !matches!(item.module.as_str(), "bowed-string" | "plucked-string") {
            return Ok(None);
        }
        let Some(key_hz) = case.hz else { return Ok(None) };
        let reference = &mut case.tracks[0];
        let reading = measure(&tour.report.spectra, &reference.sound.left);
        let heard = reading.pitch();
        let target = Target {
            item,
            key_hz,
            heard,
            held,
            ms,
        };
        reference.meta["intonation"] = json!(reading);
        let mut tracks = vec![reference.clone()];
        let mut gaps = Vec::new();
        for (voice, velocity) in case.tracks[1..].iter_mut().zip(HEARD) {
            if let Some((track, gap)) = self.performance(tour, &target, voice, velocity)? {
                gaps.push(gap);
                tracks.push(track);
            }
        }
        let matched = !gaps.is_empty();
        self.push(&target, Take::Recording, reading, matched);
        let Some(hz) = heard else {
            case.note.push_str(" No reliable recording pitch. See pitch.csv.");
            return Ok(None);
        };
        let note = format!(
            "The recording measures {hz:.2} Hz ({:+.1} cents from the named key).",
            cents(hz, key_hz)
        );
        case.note.push_str(&format!(" {note}"));
        if !matched {
            case.note.push_str(" No verified pitch match. See pitch.csv.");
            return Ok(None);
        }
        case.note
            .push_str(" See At the recorded pitch for the listening comparison.");
        Ok(Some(Case {
            // The CSV tables use the title without the group.
            title: format!("{} · at {hz:.2} Hz", case.title),
            group: "At the recorded pitch".into(),
            tracks,
            hz: Some(hz),
            matched: case.matched,
            note: format!(
                "{}. {} {note} The model follows that pitch with the MIDI wheel where needed. The measured notes are {}. See pitch.csv for every attempt.",
                item.file,
                item.credit,
                gaps.join(", ")
            ),
            ..Case::default()
        }))
    }
}

impl Target<'_> {
    /// Request the difference between the two measured pitches. No
    /// change is needed when the original note is within one cent.
    fn wheel(&self, original: Reading) -> Option<i16> {
        let target = self.heard?;
        let actual = original.pitch()?;
        if [target, actual]
            .iter()
            .any(|&hz| cents(hz, self.key_hz).abs() >= SEMITONE)
        {
            return None;
        }
        let gap = cents(target, actual);
        if gap.abs() <= 1.0 {
            return Some(0);
        }
        let wheel = (gap * 8192.0 / WHEEL).round();
        (-8192.0..=8191.0).contains(&wheel).then_some(wheel as i16)
    }

    /// The rendered note must actually reach the pitch of the take.
    fn close(&self, reading: Reading) -> bool {
        reading
            .pitch()
            .zip(self.heard)
            .is_some_and(|(x, y)| cents(x, y).abs() <= CLOSE)
    }

    /// Play a fresh note through the real MIDI patch. Trim the same
    /// leading silence as the unbent comparison.
    fn render(&self, tour: &mut Tour<'_>, velocity: u16, bend: i16) -> Result<(Track, Reading)> {
        let play = Play {
            bend,
            ..Play::default()
        };
        let events = [vec![100, u16::from(self.item.key), velocity, self.held]];
        let (x, meta) = tour.play(&self.item.module, &self.item.voice, &events, self.ms, &play)?;
        let note = &x[bounds(&x).0..];
        let pitch = measure(&tour.report.spectra, note);
        Ok((Track::mono("", note.to_vec(), meta), pitch))
    }
}

#[cfg(test)]
mod tests;
