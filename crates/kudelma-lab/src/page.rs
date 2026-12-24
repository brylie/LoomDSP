//! What the page calls, built for WebAssembly.
//!
//! The page loads the file twice: on the audio thread to play, and on the main
//! thread to measure. Text and samples pass through one buffer each, which the
//! page asks for and then reads or writes in the WebAssembly memory. The
//! functions are built on every target, so tests and lints see them.

use crate::player::{LIMIT, LIVE_VOICES, Player};
use crate::scene::{Lfo, Scene};
use crate::sound::{STEP, Sound};
use crate::{instrument, picture};
use kudelma_analysis::tone::{self, Spectrum};
use serde::Serialize;
use std::cell::RefCell;

/// Samples in one block of the browser's audio thread.
pub const BLOCK: usize = 128;

/// The most samples or bytes the page may hand over at once: a minute of sound.
const MOST: usize = 48_000 * 60;

/// Everything the page's calls keep between them.
struct State {
    player: Option<Player>,
    /// Text in or out, as UTF-8.
    text: Vec<u8>,
    /// Samples from the page.
    samples: Vec<f32>,
    /// Numbers for the page.
    numbers: Vec<f32>,
    spectrum: Option<Spectrum>,
}

thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            player: None,
            text: Vec::new(),
            samples: Vec::new(),
            numbers: Vec::new(),
            spectrum: None,
        })
    };
}

/// Runs `act` on the state.
fn with<T>(act: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(act)
}

/// Runs `act` on the player, if there is one.
fn playing(act: impl FnOnce(&mut Player)) {
    with(|state| {
        if let Some(player) = &mut state.player {
            act(player);
        }
    });
}

/// Puts `value` into the text buffer as JSON, and returns its length in bytes.
fn answer(state: &mut State, value: &impl Serialize) -> usize {
    state.text = serde_json::to_vec(value).unwrap_or_default();
    state.text.len()
}

/// The first `len` bytes of the text buffer, or what there is of them.
fn text(state: &State, len: usize) -> String {
    String::from_utf8_lossy(&state.text[..len.min(state.text.len())]).into_owned()
}

/// The text buffer, at least `len` bytes long.
#[unsafe(no_mangle)]
pub extern "C" fn lab_text(len: usize) -> *mut u8 {
    with(|state| {
        let len = len.min(MOST).max(state.text.len());
        state.text.resize(len, 0);
        state.text.as_mut_ptr()
    })
}

/// The sample buffer, `len` samples long.
#[unsafe(no_mangle)]
pub extern "C" fn lab_samples(len: usize) -> *mut f32 {
    with(|state| {
        state.samples.resize(len.min(MOST), 0.0);
        state.samples.as_mut_ptr()
    })
}

/// The numbers the last call left.
#[unsafe(no_mangle)]
pub extern "C" fn lab_numbers() -> *const f32 {
    with(|state| state.numbers.as_ptr())
}

/// Writes the catalogue into the text buffer as JSON, and returns its length.
#[unsafe(no_mangle)]
pub extern "C" fn lab_catalogue() -> usize {
    with(|state| answer(state, &instrument::catalogue()))
}

/// What reading a scene gave.
#[derive(Serialize)]
struct Read {
    scene: Option<Scene>,
    error: Option<String>,
}

/// Reads the scene in the first `len` bytes of the text buffer, and writes it,
/// or what is wrong with it, into the buffer as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lab_read_scene(len: usize) -> usize {
    with(|state| {
        let read = match Scene::parse(&text(state, len)) {
            Ok(scene) => Read {
                scene: Some(scene),
                error: None,
            },
            Err(error) => Read {
                scene: None,
                error: Some(error.to_string()),
            },
        };
        answer(state, &read)
    })
}

/// Plays instrument `index` live from now on, at its default settings.
#[unsafe(no_mangle)]
pub extern "C" fn lab_choose(index: usize, rate: f32) {
    with(|state| {
        let mut player = Player::new(index, rate);
        player.set_voices(LIVE_VOICES);
        state.player = Some(player);
        state.numbers.resize(BLOCK, 0.0);
    });
}

/// Plays the scene in the first `len` bytes of the text buffer from its start.
/// A scene that cannot be read changes nothing.
#[unsafe(no_mangle)]
pub extern "C" fn lab_play_scene(len: usize, rate: f32) {
    with(|state| {
        if let Ok(scene) = Scene::parse(&text(state, len)) {
            state.player = Some(Player::of_scene(scene, rate));
            state.numbers.resize(BLOCK, 0.0);
        }
    });
}

/// Sets control `index`, in its own unit.
#[unsafe(no_mangle)]
pub extern "C" fn lab_set(index: usize, value: f32) {
    playing(|player| player.set(index, value));
}

/// Moves control `index` by an LFO. An index past the last control turns the
/// LFO off.
#[unsafe(no_mangle)]
pub extern "C" fn lab_lfo(control: usize, hz: f32, depth: f32) {
    playing(|player| {
        let known = control < player.entry().controls.len() && hz.is_finite() && depth.is_finite();
        player.set_lfo(known.then_some(Lfo { control, hz, depth }));
    });
}

/// Presses key number `key`, which plays `hz`, at `velocity` from 0 to 1.
#[unsafe(no_mangle)]
pub extern "C" fn lab_press(key: u32, hz: f32, velocity: f32) {
    playing(|player| player.press(key, hz, velocity));
}

/// Lets go of key number `key`.
#[unsafe(no_mangle)]
pub extern "C" fn lab_lift(key: u32) {
    playing(|player| player.lift(key));
}

/// Lets go of every key.
#[unsafe(no_mangle)]
pub extern "C" fn lab_let_go() {
    playing(Player::let_go);
}

/// Plays one note at a time when `on` is not 0, and chords when it is.
#[unsafe(no_mangle)]
pub extern "C" fn lab_one_note(on: u32) {
    playing(|player| player.set_one_note(on != 0));
}

/// Bends every note by `semitones`.
#[unsafe(no_mangle)]
pub extern "C" fn lab_bend(semitones: f32) {
    playing(|player| player.bend_all(semitones));
}

/// Plays the next [`BLOCK`] samples and returns where they are.
#[unsafe(no_mangle)]
pub extern "C" fn lab_run() -> *const f32 {
    with(|state| {
        state.numbers.resize(BLOCK, 0.0);
        match &mut state.player {
            Some(player) => player.fill(&mut state.numbers),
            None => state.numbers.fill(0.0),
        }
        state.numbers.as_ptr()
    })
}

/// Samples held at the limit so far.
#[unsafe(no_mangle)]
pub extern "C" fn lab_limited() -> u32 {
    with(|state| state.player.as_ref().map_or(0, |player| player.faults().limited))
}

/// The largest sample the lab lets out.
#[unsafe(no_mangle)]
pub extern "C" fn lab_limit() -> f32 {
    LIMIT
}

/// Reads the spectrum of the sample buffer. Returns how many levels there are,
/// in decibels, at [`lab_numbers`].
#[unsafe(no_mangle)]
pub extern "C" fn lab_spectrum() -> usize {
    with(|state| {
        let len = state.samples.len().max(2).next_power_of_two();
        if state.spectrum.as_ref().is_none_or(|spectrum| spectrum.samples() != len) {
            state.spectrum = Some(Spectrum::new(len));
        }
        if let Some(spectrum) = &mut state.spectrum {
            state.numbers.resize(spectrum.bins(), 0.0);
            spectrum.read(&state.samples, &mut state.numbers);
        }
        state.numbers.len()
    })
}

/// How many samples [`lab_levels`] reads for a note at `hz`.
#[unsafe(no_mangle)]
pub extern "C" fn lab_window(hz: f32, rate: f32) -> usize {
    tone::harmonic_window(f64::from(rate), f64::from(hz)).min(MOST)
}

/// The level of the whole sample buffer and of the first `count` harmonics of
/// `hz`, in decibels, at [`lab_numbers`].
#[unsafe(no_mangle)]
pub extern "C" fn lab_levels(hz: f32, rate: f32, count: usize) {
    with(|state| {
        let (hz, rate) = (f64::from(hz), f64::from(rate));
        // One step as long as the buffer gives one value of each envelope.
        let step = state.samples.len().max(1) as f64 / rate;
        let read = tone::envelopes(&state.samples, rate, hz, count.min(64), step);
        let first = |levels: &Vec<f64>| levels.first().copied().unwrap_or(tone::SILENCE_DB) as f32;
        state.numbers = std::iter::once(&read.whole).chain(&read.harmonics).map(first).collect();
    });
}

/// The pitch of the sample buffer, looked for from `lowest` to `highest`
/// hertz, or 0 when it has none.
#[unsafe(no_mangle)]
pub extern "C" fn lab_pitch(rate: f32, lowest: f32, highest: f32) -> f32 {
    with(|state| {
        tone::pitch(&state.samples, f64::from(rate), f64::from(lowest), f64::from(highest))
            .map_or(0.0, |pitch| pitch.hz as f32)
    })
}

/// What the page may save of the sample buffer.
const PICTURE: u32 = 0;
const TABLE: u32 = 1;

/// Measures the whole sample buffer and writes a file of it into the text
/// buffer: a PNG picture for `what` 0, a CSV table for 1, and JSON for any
/// other. `hz` is its pitch, or 0 to look for one. Returns the file's length.
#[unsafe(no_mangle)]
pub extern "C" fn lab_file(what: u32, hz: f32, rate: f32) -> usize {
    with(|state| {
        let hz = (hz > 0.0).then(|| f64::from(hz));
        let sound = Sound::measure(&state.samples, f64::from(rate), hz, STEP);
        state.text = match what {
            PICTURE => picture::png(&state.samples, &sound),
            TABLE => sound.table().into_bytes(),
            _ => sound.json().into_bytes(),
        };
        state.text.len()
    })
}

/// How loud the sample buffer sounds, in decibels.
#[unsafe(no_mangle)]
pub extern "C" fn lab_loudness(rate: f32) -> f32 {
    with(|state| tone::loudness(&state.samples, f64::from(rate)) as f32)
}

/// The seconds in which a level falls by 60 dB, from levels in the sample
/// buffer, one every `step` seconds. 0 when it does not fall.
#[unsafe(no_mangle)]
pub extern "C" fn lab_decay(step: f32) -> f32 {
    with(|state| {
        let levels: Vec<f64> = state.samples.iter().map(|&level| f64::from(level)).collect();
        tone::decay_seconds(&levels, f64::from(step)).map_or(0.0, |seconds| seconds as f32)
    })
}

#[cfg(test)]
mod tests;
