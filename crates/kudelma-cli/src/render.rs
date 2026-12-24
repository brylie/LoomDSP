//! `kudelma render`: plays a patch into a WAV file, with notes one after another.
//! Spec: `docs/design/audio-qa.md`, Offline render.

use super::{PatchArgs, Result, load_engine};
use kudelma_core::{EngineConfig, MidiEvent, offline};
use std::collections::HashMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

/// Renders `source` to the WAV file `output`. Fails before it creates the file
/// when notes would be lost, so an older file stays as it was.
pub(super) fn run(
    source: &PatchArgs,
    output: &Path,
    seconds: f32,
    config: EngineConfig,
    block: usize,
    notes: &[u8],
    note_length: f32,
) -> Result<ExitCode> {
    let started = Instant::now();
    let peak = render_to(source, output, seconds, config, block, notes, note_length)?;
    let elapsed = started.elapsed().as_secs_f32();
    println!(
        "wrote {} ({seconds} s, peak {:.2}, rendered {:.0}x faster than real time)",
        output.display(),
        peak,
        seconds / elapsed.max(1e-6)
    );
    if notes.is_empty() {
        println!("hint: most example patches need a note to make sound, for example `--note 60`");
    }
    Ok(ExitCode::SUCCESS)
}

/// Renders `source` to the WAV file `output`, prints nothing, and gives the
/// largest sample. Fails before it creates the file when notes would be lost.
pub(super) fn render_to(
    source: &PatchArgs,
    output: &Path,
    seconds: f32,
    config: EngineConfig,
    block: usize,
    notes: &[u8],
    note_length: f32,
) -> Result<f32> {
    let mut parts = load_engine(source, config)?.parts;
    let sample_rate = config.sample_rate;
    let frames = (seconds * sample_rate) as usize;
    let note_frames = ((note_length * sample_rate) as usize).max(2);
    // Each note plays for 90% of its slot, so notes retrigger cleanly.
    let events: Vec<(usize, MidiEvent)> = notes
        .iter()
        .enumerate()
        .flat_map(|(i, &note)| {
            let on = i * note_frames;
            let off = on + note_frames * 9 / 10;
            [
                (on, MidiEvent::note_on(0, 0, note, 100)),
                (off, MidiEvent::note_off(0, 0, note)),
            ]
        })
        .collect();
    check_queue(&events, frames, block, config.midi_capacity)?;

    let mut writer = kudelma_analysis::WavFile::create(output, sample_rate as u32, 2)?;
    let mut left = vec![0.0; block.max(1)];
    let mut right = vec![0.0; block.max(1)];
    let mut peak = 0.0f32;
    for (start, n) in offline::blocks(frames, block) {
        let (left, right) = (&mut left[..n], &mut right[..n]);
        // `check_queue` found room for every event, so none is refused.
        let refused = offline::play_block(&mut parts, &events, start, left, right);
        if refused > 0 {
            return Err(format!(
                "{refused} MIDI events were lost, so {} is not complete",
                output.display()
            )
            .into());
        }
        for (l, r) in left.iter().zip(&*right) {
            writer.write([*l, *r])?;
            peak = peak.max(l.abs()).max(r.abs());
        }
    }
    writer.finalize()?;
    Ok(peak)
}

/// Fails when more than `capacity` events fall in one buffer of `block` frames.
/// The MIDI queue would then drop a note on, or keep a note off and play it
/// late. The queue does not report that note off as refused, so the events are
/// counted here.
fn check_queue(
    events: &[(usize, MidiEvent)],
    frames: usize,
    block: usize,
    capacity: usize,
) -> std::result::Result<(), String> {
    let block = block.max(1);
    let most = most_in_a_buffer(events, frames, block);
    if most <= capacity {
        return Ok(());
    }
    let advice = if most_in_a_buffer(events, frames, 1) > capacity {
        "Use fewer notes at once. A smaller --block does not help"
    } else {
        "Use a smaller --block"
    };
    Err(format!(
        "{most} MIDI events fall in one buffer of {block} frames, but the MIDI queue holds {capacity}, \
         so notes would be lost. {advice}."
    ))
}

/// The most events of a render of `frames` frames that fall in one buffer of
/// `block` frames.
fn most_in_a_buffer(events: &[(usize, MidiEvent)], frames: usize, block: usize) -> usize {
    let mut counts: HashMap<usize, usize> = HashMap::new();
    for (at, _) in events.iter().filter(|(at, _)| *at < frames) {
        *counts.entry(at / block).or_default() += 1;
    }
    counts.into_values().max().unwrap_or(0)
}

#[cfg(test)]
mod tests;
