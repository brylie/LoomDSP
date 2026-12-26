//! What the engine sends to the control side after each block: meter
//! readings, scope and pair chunks, and state points
//! (`docs/design/telemetry.md`).
//!
//! This is audio-thread code, so the real-time rules of the engine hold here
//! too: a full queue drops and counts, and never waits.

use super::{Engine, output_level};
use crate::state_probe::StateSink;
use crate::telemetry::{Level, MeterReading, PAIR_CHUNK, PairChunk, PairKind, SCOPE_CHUNK, ScopeChunk, measure};
use std::sync::atomic::Ordering;

impl Engine {
    /// Reads the probed buffers after a block of `frames` frames and queues
    /// meter readings and scope chunks. Drops what does not fit.
    pub(super) fn send_telemetry(&mut self, frames: usize) {
        for probe in &self.schedule.probes {
            // SAFETY: a probe buffer is one of the schedule's buffers: an
            // output port's, or the default buffer that holds the
            // transport's bar or beat phase. Every one is `max_block`
            // floats long, and `frames <= max_block`. `run_block` has
            // returned: it writes the phases at its start, modules only read
            // them, and no module is running, so nothing writes to them now.
            let samples = unsafe { std::slice::from_raw_parts(probe.buffer, frames) };
            // SAFETY: the optional right buffer, only ever an output port's,
            // has the same length and lifetime as the buffer above.
            let right = probe
                .right
                .map(|ptr| unsafe { std::slice::from_raw_parts(ptr, frames) });
            // Skip the work for a queue that is already full. The push below
            // still counts a drop if the queue fills in between.
            if probe.kind.meter() && self.telemetry.meters.is_full() {
                self.stats.dropped_meters.fetch_add(1, Ordering::Relaxed);
            } else if probe.kind.meter() {
                let (peak, rms) = measure(samples);
                let reading = MeterReading {
                    probe: probe.id,
                    frame: self.frame,
                    frames: frames as u32,
                    peak,
                    rms,
                    right: right.map(measure),
                    // One sample copied from the buffer: no allocation.
                    last: samples.last().copied().unwrap_or(0.0),
                };
                if self.telemetry.meters.push(reading).is_err() {
                    self.stats.dropped_meters.fetch_add(1, Ordering::Relaxed);
                }
            }
            if probe.kind.scope() {
                for (i, part) in samples.chunks(SCOPE_CHUNK).enumerate() {
                    if self.telemetry.scope.is_full() {
                        self.stats.dropped_scope.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    let mut chunk = ScopeChunk {
                        probe: probe.id,
                        frame: self.frame + (i * SCOPE_CHUNK) as u64,
                        len: part.len() as u32,
                        samples: [0.0; SCOPE_CHUNK],
                    };
                    if let Some(right) = right {
                        let start = i * SCOPE_CHUNK;
                        for (out, (&left, &right)) in chunk.samples.iter_mut().zip(part.iter().zip(&right[start..])) {
                            *out = (left + right) * 0.5;
                        }
                    } else {
                        chunk.samples[..part.len()].copy_from_slice(part);
                    }
                    if self.telemetry.scope.push(chunk).is_err() {
                        self.stats.dropped_scope.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }
        self.send_played(frames);
        for pair in &self.schedule.pairs {
            // SAFETY: as for the probes above: these are output buffers of
            // the schedule, `max_block` floats long, `frames <= max_block`, and
            // no module is running, so nothing writes to them now.
            let read = |ptr: *const f32| unsafe { std::slice::from_raw_parts(ptr, frames) };
            let (x, y) = (read(pair.x), read(pair.y));
            let (x_right, y_right) = (pair.x_right.map(read), pair.y_right.map(read));
            for start in (0..frames).step_by(PAIR_CHUNK) {
                if self.telemetry.pairs.is_full() {
                    self.stats.dropped_pairs.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let len = PAIR_CHUNK.min(frames - start);
                let mut chunk = PairChunk {
                    probe: pair.id,
                    frame: self.frame + start as u64,
                    kind: PairKind::Ports,
                    len: len as u32,
                    values: [0.0; PAIR_CHUNK * 2],
                };
                let side = |left: &[f32], right: Option<&[f32]>, i: usize| match right {
                    Some(right) => (left[i] + right[i]) * 0.5,
                    None => left[i],
                };
                for (i, out) in chunk.values[..len * 2].as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    out[0] = side(x, x_right, start + i);
                    out[1] = side(y, y_right, start + i);
                }
                if self.telemetry.pairs.push(chunk).is_err() {
                    self.stats.dropped_pairs.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        self.send_states();
    }

    /// Measures what each probed audio output module played in a block of
    /// `frames` frames, and queues the readings. It adds the voices frame by
    /// frame, from 0 and in the order `run_block` adds them, so with one
    /// output module the sum is bit for bit what the output safety stage got.
    /// It keeps nothing, so a longer block needs no more memory.
    fn send_played(&mut self, frames: usize) {
        for probe in &self.schedule.played {
            if self.telemetry.meters.is_full() {
                self.stats.dropped_meters.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let outputs = &self.schedule.outputs[probe.outputs.0 as usize..probe.outputs.1 as usize];
            let (mut left, mut right) = (Level::default(), Level::default());
            let mut last = 0.0;
            for i in 0..frames {
                let (mut l, mut r) = (0.0f32, 0.0f32);
                for output in outputs {
                    let level = output_level(&self.slots, output).get(i).copied().unwrap_or(1.0);
                    // SAFETY: output pointers reference schedule buffers of
                    // `max_block` floats, and `i < frames <= max_block`.
                    // `run_block` has returned, so nothing writes to them
                    // now. They still hold the block it summed, because it
                    // adds the outputs up after its last module has run
                    // (`the_played_level_holds_where_buffers_are_shared`).
                    unsafe {
                        l += *output.left.add(i) * level;
                        r += *output.right.add(i) * level;
                    }
                }
                left.add(l);
                right.add(r);
                last = l;
            }
            let (peak, rms) = left.peak_and_rms();
            let reading = MeterReading {
                probe: probe.id,
                frame: self.frame,
                frames: frames as u32,
                peak,
                rms,
                right: Some(right.peak_and_rms()),
                last,
            };
            if self.telemetry.meters.push(reading).is_err() {
                self.stats.dropped_meters.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Asks each module a state probe watches for its new points, and sends
    /// them in pair chunks of kind [`PairKind::State`]. A chunk the queue
    /// has no room for is dropped and counted, and its points are still
    /// numbered, so the reader sees the gap (`docs/design/telemetry.md`, State
    /// probes).
    fn send_states(&mut self) {
        let frame = self.frame;
        for state in &mut self.schedule.states {
            let Some(module) = self.slots[state.slot as usize].as_mut() else {
                continue;
            };
            let id = state.id;
            let mut chunk = PairChunk {
                probe: id,
                frame,
                kind: PairKind::State { first: state.next },
                len: 0,
                values: [0.0; PAIR_CHUNK * 2],
            };
            let telemetry = &mut self.telemetry;
            let stats = &self.stats;
            let next = &mut state.next;
            let mut send = |chunk: &mut PairChunk| {
                if chunk.len == 0 {
                    return;
                }
                if telemetry.pairs.push(*chunk).is_err() {
                    stats.dropped_pairs.fetch_add(1, Ordering::Relaxed);
                }
                chunk.len = 0;
            };
            let (trailing, lost) = {
                let mut point = |p: [f32; 2], skipped: u64| {
                    if skipped > 0 {
                        // A gap: what came before it goes in its own chunk.
                        send(&mut chunk);
                        *next += skipped;
                        chunk.kind = PairKind::State { first: *next };
                    }
                    let len = chunk.len as usize;
                    chunk.values[len * 2] = p[0];
                    chunk.values[len * 2 + 1] = p[1];
                    chunk.len += 1;
                    *next += 1;
                    if chunk.len as usize == PAIR_CHUNK {
                        send(&mut chunk);
                        chunk.kind = PairKind::State { first: *next };
                    }
                };
                let mut sink = StateSink::new(&mut point);
                module.state_points(&mut sink);
                (sink.trailing_lost(), sink.lost_count())
            };
            *next += trailing;
            send(&mut chunk);
            if lost > 0 {
                stats.dropped_pairs.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}
