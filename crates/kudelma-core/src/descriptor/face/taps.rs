//! What a taps face reads from its module: its echoes, its tail, its sweep,
//! and where its handles and choices stand (module-faces.md, The taps face).

use super::Tempo;

/// A module's own picture of its echoes, from its parameters, the tempo,
/// and the sample rate: the time from its [`TapsTime`](super::TapsTime), the stems, and
/// each handle's place. It runs on the control thread when a parameter
/// changes, never on the audio thread (module-faces.md, The taps face).
pub type TapsStems = fn(&[f32], Tempo, f64) -> TapsPicture;

/// Where each choice of a choice handle sits: from the parameters, the
/// tempo, and the choice's index, its time in seconds, before any hold, as
/// the Delay's Note gives a note's own length (module-faces.md, A choice as
/// a handle's twin).
pub type ChoicePlace = fn(&[f32], Tempo, usize) -> f64;

/// A taps face's picture, from the module's own function.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TapsPicture {
    /// T, the time the module moves to, in seconds, from its [`TapsTime`](super::TapsTime).
    pub time: f64,
    /// True when a limit or a floor holds T.
    pub held: bool,
    /// The echoes, in time order, before any merge.
    pub stems: Vec<Stem>,
    /// A falling envelope after the stems, as the Reverb's tail; `None`
    /// for a module of echoes alone.
    pub tail: Option<Tail>,
    /// Each handle's place, (seconds, level), in the order of
    /// [`FaceSpec::handles`](super::FaceSpec::handles).
    pub handles: Vec<[f32; 2]>,
    /// The stem each handle sits on, by its index in `stems`, in the
    /// order of [`FaceSpec::handles`](super::FaceSpec::handles): `None` for a handle on no stem, as
    /// a held time's handle at its knob or the hollow mark. A stem that
    /// holds a handle never merges (module-faces.md, Close stems merge).
    pub handle_stems: Vec<Option<usize>>,
    /// The handle drawn as the hollow mark, by its place in
    /// [`FaceSpec::handles`](super::FaceSpec::handles): the Delay's Feedback in Reverse and Shimmer,
    /// the level the next pass comes back at. `None` on most faces.
    pub hollow: Option<usize>,
}

/// One echo on a taps face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stem {
    /// When it comes back, in seconds.
    pub time: f32,
    /// Its level, linear and signed: below 0 it hangs below the axis,
    /// hollow.
    pub level: f32,
    /// True for a later repeat, drawn in the face's dim token; false for
    /// the first repeat, in the audio role's colour.
    pub faded: bool,
    /// What the stem is, which its shape says.
    pub kind: StemKind,
}

/// What a stem is, told by its shape and not by its colour
/// (module-faces.md, The taps face, The stems).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum StemKind {
    /// A clean copy: a line.
    #[default]
    Echo,
    /// The sound before any delay, in the dim token.
    Dry,
    /// A copy whose time drifts: it stands early, below 0, or late, by this
    /// share, from -1 to 1, of the most the face draws, and a tick keeps its
    /// even place.
    Adrift(f32),
    /// A copy smeared in time: a bar, from a stem's width at 0 to the
    /// widest at 1.
    Smeared(f32),
    /// A copy that lost its high sounds: a thinner line, by this
    /// share of the way from the thinnest stem to a clean one's.
    Dulled(f32),
}

/// A sweep on a taps face: a delay that keeps moving through a band around
/// its rest time (module-faces.md, A sweep on the taps face).
#[derive(Debug, Clone, Copy)]
pub struct TapsSweep {
    /// The band's ends for the parameters, in seconds.
    pub band: fn(&[f32]) -> [f32; 2],
    /// The parameter that sets how wide the band is: its handle stands on
    /// the band's far end.
    pub depth: &'static str,
    /// The display values of where each copy is now, along the axis from 0
    /// to 1; 0 for a copy the mode does not make.
    pub copies: &'static [&'static str],
    /// What moves the sweep, in words, from a reading that knows the
    /// cables.
    pub words: crate::PanelText,
}

/// A falling envelope on a taps face, in seconds: from its level 1 point
/// to -60 dB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tail {
    /// Where it starts at full level.
    pub from: f32,
    /// Where it reaches -60 dB.
    pub to: f32,
    /// The share of it, from its start, drawn bright, from 0 to 1: after
    /// it the line fades to the dim colour by its end, as a module's
    /// damping makes the high frequencies die first. 1 for none.
    pub bright: f32,
}
