//! What the page's audio worklet calls, built for WebAssembly.
//!
//! Text passes through one buffer, which the page asks for and then reads or
//! writes in the WebAssembly memory. The functions are built on every target,
//! so tests and lints see them.

use crate::player::{BLOCK, Player};
use std::cell::RefCell;

/// The most bytes of text the page may hand over: far above any patch of the
/// library.
const MOST: usize = 4 << 20;

/// What a call that looks for a control gives when there is none.
pub const NONE: usize = usize::MAX;

/// Everything the page's calls keep between them.
struct State {
    player: Option<Player>,
    /// Text in or out, as UTF-8.
    text: Vec<u8>,
}

/// A block with no sound, for when no patch is open.
static SILENCE: [f32; 2 * BLOCK] = [0.0; 2 * BLOCK];

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State { player: None, text: Vec::new() }) };
}

/// Runs `act` on the state.
fn with<T>(act: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(act)
}

/// The first `len` bytes of the text buffer, or what there is of them.
fn text(state: &State, len: usize) -> String {
    String::from_utf8_lossy(&state.text[..len.min(state.text.len())]).into_owned()
}

/// Puts `value` into the text buffer, and returns its length in bytes.
fn answer(state: &mut State, value: String) -> usize {
    state.text = value.into_bytes();
    state.text.len()
}

/// The text buffer, at least `len` bytes long.
#[unsafe(no_mangle)]
pub extern "C" fn web_text(len: usize) -> *mut u8 {
    with(|state| {
        let len = len.min(MOST).max(state.text.len());
        state.text.resize(len, 0);
        state.text.as_mut_ptr()
    })
}

/// Opens the patch in the first `len` bytes of the text buffer, to play at
/// `rate`. Returns 0 when it is ready. Otherwise returns the length of the
/// reason, in the text buffer, and what played before goes on.
#[unsafe(no_mangle)]
pub extern "C" fn web_open(len: usize, rate: f32) -> usize {
    open(len, rate, false)
}

/// Opens a guide example with automatic input, using the same result as `web_open`.
#[unsafe(no_mangle)]
pub extern "C" fn web_open_example(len: usize, rate: f32) -> usize {
    open(len, rate, true)
}

/// Installs only a patch that opened successfully.
fn open(len: usize, rate: f32, example: bool) -> usize {
    with(|state| match Player::prepare(&text(state, len), rate, example) {
        Ok(player) => {
            state.player = Some(player);
            0
        }
        Err(reason) => answer(state, reason),
    })
}

/// Finds a control: module `module` of the patch file, and the parameter named
/// in the first `len` bytes of the text buffer. Returns its number, or
/// [`NONE`].
#[unsafe(no_mangle)]
pub extern "C" fn web_control(module: u32, len: usize) -> usize {
    with(|state| {
        let param = text(state, len);
        let player = state.player.as_mut();
        player.and_then(|player| player.control(module, &param)).unwrap_or(NONE)
    })
}

/// Where control `index` stands, from 0 to 1.
#[unsafe(no_mangle)]
pub extern "C" fn web_position(index: usize) -> f32 {
    with(|state| {
        state
            .player
            .as_ref()
            .and_then(|player| player.position(index))
            .unwrap_or(0.0)
    })
}

/// Writes the value of control `index` into the text buffer, in words, and
/// returns its length.
#[unsafe(no_mangle)]
pub extern "C" fn web_value(index: usize) -> usize {
    with(|state| {
        let words = state.player.as_ref().and_then(|player| player.value_text(index));
        answer(state, words.unwrap_or_default())
    })
}

/// Turns control `index` to `position`, from 0 to 1.
#[unsafe(no_mangle)]
pub extern "C" fn web_turn(index: usize, position: f32) {
    with(|state| {
        if let Some(player) = &mut state.player {
            player.turn(index, position);
        }
    });
}

/// Plays the next block and returns where it is: the left channel's samples,
/// then the right channel's.
#[unsafe(no_mangle)]
pub extern "C" fn web_run() -> *const f32 {
    with(|state| match &mut state.player {
        Some(player) => player.run().as_ptr(),
        None => SILENCE.as_ptr(),
    })
}

#[cfg(test)]
mod tests;
