//! Melody styles: how likely each next note of a line is, from published
//! corpus statistics, over any scale and tuning.
//!
//! A style weighs a move from one pitch to the next as the product of three
//! things (D. Temperley, "A probabilistic model of melody perception",
//! ISMIR 2006, and *Music and Probability*, MIT Press, 2007, chapter 4):
//!
//! - **Key profile:** how well the next pitch fits the key. The values are
//!   the probe-tone ratings of C. L. Krumhansl and E. J. Kessler, "Tracing
//!   the dynamic changes in perceived tonal organization in a spatial
//!   representation of musical keys", *Psychological Review* 89(4), 1982,
//!   one profile for major and one for minor.
//! - **Proximity:** small moves are likely and large leaps rare, a normal
//!   curve over the size of the move.
//! - **Range:** a line stays near the middle of its register, a normal curve
//!   over the distance from the centre. This also turns a line back after a
//!   leap to the edge (P. von Hippel and D. Huron, "Why do skips precede
//!   reversals?", *Music Perception* 18(1), 2000).
//!
//! The variances of the two curves are those Temperley fitted to four corpora
//! of melodies ("Probabilistic models of melodic interval", *Music
//! Perception* 32(1), 2014, table 2). The same paper finds that a profile of
//! scale degrees times the size of the move predicts a melody nearly as well
//! as models with thousands of parameters, and that counting which degree
//! follows which adds nothing to it.
//!
//! A scale gives the pitches; a style only weighs them. A mode is a scale, so
//! there is no style per mode. A degree is looked up by its nearest semitone
//! above the root, and moves are measured in cents, so a style works over any
//! tuning.

/// A style of melody: which corpus its step sizes and range come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    /// Folk songs: mostly steps, in a narrow range (the Essen collection).
    Folk,
    /// Hymn tunes: the smallest steps and the narrowest range (Bach chorale
    /// melodies).
    Hymn,
    /// Song melodies: steps with more room (rock melodies).
    Song,
    /// Instrumental themes: larger leaps over a wide range (classical
    /// themes).
    Wide,
    /// Every pitch of the register equally likely: no key, no step, no range.
    /// For comparison, and for teaching what the others add.
    Even,
}

/// Major-key probe-tone ratings, from the tonic up by semitones
/// (Krumhansl and Kessler 1982).
pub const MAJOR_PROFILE: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];

/// Minor-key probe-tone ratings, from the tonic up by semitones
/// (Krumhansl and Kessler 1982).
pub const MINOR_PROFILE: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

/// Cents in a semitone.
const SEMITONE: f64 = 100.0;

/// A major third above the root, in cents.
const MAJOR_THIRD: f64 = 400.0;

impl Style {
    /// Every style, in the order a player picks from.
    pub const ALL: [Style; 5] = [Style::Folk, Style::Hymn, Style::Song, Style::Wide, Style::Even];

    /// The style at a select list's index; past the end is Even.
    #[inline]
    pub fn from_index(index: usize) -> Style {
        Style::ALL.get(index).copied().unwrap_or(Style::Even)
    }

    /// The style's name, as a player reads it.
    #[inline]
    pub const fn name(self) -> &'static str {
        match self {
            Style::Folk => "Folk",
            Style::Hymn => "Hymn",
            Style::Song => "Song",
            Style::Wide => "Wide",
            Style::Even => "Even",
        }
    }

    /// The range and proximity variances in semitones squared (Temperley
    /// 2014, table 2: folk songs, chorales, rock, and classical themes).
    /// `None` for Even, which weighs every pitch alike.
    #[inline]
    pub const fn variances(self) -> Option<(f64, f64)> {
        match self {
            Style::Folk => Some((23.0, 11.0)),
            Style::Hymn => Some((19.0, 7.0)),
            Style::Song => Some((34.0, 11.0)),
            Style::Wide => Some((50.0, 15.0)),
            Style::Even => None,
        }
    }
}

/// Whether a scale reads as major: it has a pitch within half a semitone of
/// a major third above its root. `above_root` lists each pitch of the scale in
/// cents above the root, within one period.
#[inline]
pub fn is_major(above_root: impl IntoIterator<Item = f64>) -> bool {
    above_root
        .into_iter()
        .any(|cents| (cents - MAJOR_THIRD).abs() < SEMITONE / 2.0)
}

/// How well a pitch `above_root` cents above the root fits the key: the
/// profile's value at its nearest semitone, going round at the octave.
#[inline]
pub fn fit(above_root: f64, major: bool) -> f64 {
    let profile = if major { &MAJOR_PROFILE } else { &MINOR_PROFILE };
    let semitone = (above_root / SEMITONE).round().rem_euclid(12.0) as usize;
    profile[semitone.min(11)]
}

/// A move's weight: from a pitch at `from` cents to one at `to` cents, in a
/// register whose centre is at `centre` cents, when the pitch moved to is
/// `above_root` cents above the root. Not normalised: a row of weights is
/// divided by its sum to give chances. Even gives 1 to every move.
#[inline]
pub fn weight(style: Style, major: bool, from: f64, to: f64, centre: f64, above_root: f64) -> f64 {
    let Some((range, proximity)) = style.variances() else {
        return 1.0;
    };
    let step = (to - from) / SEMITONE;
    let away = (to - centre) / SEMITONE;
    fit(above_root, major) * (-(step * step) / (2.0 * proximity)).exp() * (-(away * away) / (2.0 * range)).exp()
}

#[cfg(test)]
mod tests;
