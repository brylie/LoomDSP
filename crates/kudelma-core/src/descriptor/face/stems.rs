//! What a response curve in its stems form draws: a body's tones, how loud
//! and how long each rings (module-faces.md, The response curve's stems
//! form). The module publishes a [`StemsState`] as its read-out
//! (telemetry.md, Module read-outs).

/// The most tones a stems face draws.
pub const MAX_TONES: usize = 32;

/// One tone a struck body would ring with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    /// Its frequency in hertz.
    pub hz: f32,
    /// How loud a strike makes it, where 1 is the loudest tone.
    pub level: f32,
    /// How long it takes to fall 60 dB, in seconds.
    pub seconds: f32,
}

/// The tones a module would ring with, the first one first, and none for a
/// tone that cannot ring: from its parameter values, the pitch at its pitch
/// input, and the sample rate. It runs on the control thread, never on the
/// audio thread, and takes its numbers from the code `process` uses, so the
/// picture is the sound.
pub type StemTones = fn(&[f32], f32, f32) -> Vec<Tone>;

/// What a response curve in its stems form needs from its module.
#[derive(Debug, Clone, Copy)]
pub struct StemsDraw {
    /// The tones it would ring with.
    pub tones: StemTones,
    /// The level at the foot of the stems, in dB under the loudest tone of
    /// a strike, which reaches the top.
    pub floor_db: f32,
    /// The parameters written beside the readout, as "Tune 0  Octave 0".
    pub beside: &'static [&'static str],
    /// The display value of the pitch the tones stand at.
    pub pitch: &'static str,
    /// The display value that is 1 while a tone rings, so the app draws on
    /// every frame.
    pub moving: &'static str,
}

impl PartialEq for StemsDraw {
    /// The function is part of the description, compared by address as
    /// every face's are.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::fn_addr_eq(self.tones, other.tones)
            && (self.floor_db, self.beside, self.pitch, self.moving)
                == (other.floor_db, other.beside, other.pitch, other.moving)
    }
}

/// What rings now, as the module publishes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemsState {
    /// The pitch at voice 1's pitch input, 0 at middle C.
    pub pitch: f32,
    /// How loud each tone rings now, the first one first, where 1 is the
    /// loudest tone of a strike.
    pub levels: [f32; MAX_TONES],
}

impl Default for StemsState {
    /// Middle C, at rest.
    fn default() -> Self {
        Self {
            pitch: 0.0,
            levels: [0.0; MAX_TONES],
        }
    }
}

impl StemsState {
    /// How many words its read-out has.
    pub const WORDS: usize = 1 + MAX_TONES;

    /// Writes the state into a read-out's words. It allocates nothing, so a
    /// module calls it on the audio thread.
    pub fn write(&self, words: &mut [u32]) {
        let numbers = core::iter::once(self.pitch).chain(self.levels);
        for (word, number) in words.iter_mut().zip(numbers) {
            *word = number.to_bits();
        }
    }

    /// Reads the state back from a read-out's words. A read-out the module
    /// has not written yet is all 0, and gives the default.
    pub fn read(words: &[u32]) -> Self {
        let number = |at: usize| {
            let number = words.get(at).map_or(0.0, |&word| f32::from_bits(word));
            if number.is_finite() { number } else { 0.0 }
        };
        Self {
            pitch: number(0),
            levels: core::array::from_fn(|tone| number(1 + tone)),
        }
    }
}

#[cfg(test)]
mod tests;
