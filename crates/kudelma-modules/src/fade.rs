//! The fade between two settings that a module cannot glide: the Wave Shaper's
//! curve and Drive's mode (`docs/design/shapers.md`, rules 11 and 37), and a
//! filter's choice parameters (`docs/design/filters.md`, rule 7).
//!
//! Two sides run during a fade, each with its own memories, and a linear
//! fade moves from one to the other. A change back turns the fade around,
//! and a change to a third setting waits until the fade ends, then fades
//! to the latest. [`MemberFade`] keeps the gains; this keeps the sides and
//! decides when the incoming side is loaded.

use kudelma_dsp::blend::{Blend, Law, MemberFade};

/// Two sides of a fade, and the fade between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fading<S> {
    /// The side playing, and the side fading in or out.
    sides: [S; 2],
    fade: MemberFade,
}

impl<S: Copy> Fading<S> {
    /// Playing `side` alone, with fades `frames` long.
    pub(crate) fn new(side: S, frames: u32) -> Self {
        Self {
            sides: [side; 2],
            fade: MemberFade::new(frames, 0),
        }
    }

    /// Back to playing `side` alone, with no fade.
    pub(crate) fn reset(&mut self, side: S) {
        self.sides = [side; 2];
        self.fade.reset(0);
    }

    /// The side to move toward. `is_wanted` says whether a side already
    /// plays the wanted setting. When a new fade starts, the other side
    /// becomes `load` of the side playing.
    #[inline]
    pub(crate) fn target(&mut self, is_wanted: impl Fn(&S) -> bool, load: impl FnOnce(&S) -> S) -> usize {
        let playing = self.fade.member();
        if is_wanted(&self.sides[playing]) {
            return playing;
        }
        let other = 1 - playing;
        if self.fade.is_fading() {
            // Back to the side fading out turns the fade around; a third
            // setting waits until this fade ends.
            return if is_wanted(&self.sides[other]) { other } else { playing };
        }
        self.sides[other] = load(&self.sides[playing]);
        other
    }

    /// One frame toward `target`, with linear gains: the sides and gains
    /// for this frame.
    #[inline]
    pub(crate) fn tick(&mut self, target: usize) -> Blend {
        self.fade.tick_with(target, Law::Linear)
    }

    /// Side `index`, 0 or 1.
    #[inline]
    pub(crate) fn side_mut(&mut self, index: usize) -> &mut S {
        &mut self.sides[index]
    }

    /// Side `index`, 0 or 1, to read.
    #[cfg(test)]
    pub(crate) fn side(&self, index: usize) -> &S {
        &self.sides[index]
    }

    /// The side playing, or fading in.
    #[cfg(test)]
    pub(crate) fn member(&self) -> usize {
        self.fade.member()
    }

    /// True while a fade runs.
    #[cfg(test)]
    pub(crate) fn is_fading(&self) -> bool {
        self.fade.is_fading()
    }
}

#[cfg(test)]
mod tests;
