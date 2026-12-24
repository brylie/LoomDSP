//! The struck and plucked solids of `kudelma-dsp`, in the lab: marimba, xylophone,
//! vibraphone, glockenspiel, tubular bells, singing bowl, kalimba, and celesta.

use crate::instrument::{Control, Entry, Instrument, Play, Tuned};
use kudelma_dsp::solids::{self, Instrument as Solid, Settings};

/// The method behind every bar.
const SOURCE: &str = "Modal synthesis (J. M. Adrien, 1991) of a tuned bar: modes and losses from T. D. Rossing, Acoust. Sci. & Tech. 22(3), 2001, and 25(6), 2004; contact from H. Hertz, 1882";

/// The first three controls, which every solid has.
const fn controls() -> [Control; 3] {
    [
        Control::new("hardness", "Mallet hardness", "%", [0.0, 100.0], 50.0),
        Control::new("ring", "Ring", "x", [0.2, 3.0], 1.0).ratio(),
        Control::new("mute", "Mallet left on it", "%", [0.0, 100.0], 0.0),
    ]
}

/// Where a bar is struck.
const PLACE: Control = Control::new("place", "Distance from the end", "%", [2.0, 50.0], 42.0);
/// How far the tube under a bar is open.
const TUBE: Control = Control::new("tube", "Tube", "%", [0.0, 100.0], 100.0);

/// A bar's controls: place and tube come after the first three.
const fn bar() -> [Control; 5] {
    let [a, b, c] = controls();
    [a, b, c, PLACE, TUBE]
}

/// A bell's or a bowl's: how fast its pairs beat comes after the first three.
const fn bell(beats: f32) -> [Control; 4] {
    let [a, b, c] = controls();
    [a, b, c, Control::new("beats", "Beats", "Hz", [0.0, 4.0], beats)]
}

const MARIMBA_CONTROLS: [Control; 5] = bar();
const XYLOPHONE_CONTROLS: [Control; 5] = bar();
const VIBRAPHONE_CONTROLS: [Control; 5] = bar();
const GLOCKENSPIEL_CONTROLS: [Control; 4] = {
    let [a, b, c] = controls();
    [a, b, c, PLACE]
};
const TUBULAR_BELLS_CONTROLS: [Control; 4] = bell(1.0);
const SINGING_BOWL_CONTROLS: [Control; 4] = bell(1.2);
const KALIMBA_CONTROLS: [Control; 3] = {
    let [a, b, c] = controls();
    let a = Control {
        name: "Thumb (0 % is flesh, 100 % is nail)",
        ..a
    };
    let c = Control {
        name: "Thumb left on it",
        ..c
    };
    [a, b, c]
};
const CELESTA_CONTROLS: [Control; 3] = controls();

/// One line of the catalogue.
macro_rules! entry {
    ($id:literal, $name:literal, $pitches:expr, $controls:ident, $kind:expr) => {
        entry!($id, $name, $pitches, $controls, $kind, 1.0, SOURCE)
    };
    ($id:literal, $name:literal, $pitches:expr, $controls:ident, $kind:expr, $tuned:expr, $source:expr) => {
        Entry {
            id: $id,
            name: $name,
            sketch: false,
            source: $source,
            struck: true,
            pitches: &$pitches,
            tuned: Tuned::Partial($tuned),
            controls: &$controls,
            make: |rate| Box::new(Played::new($kind, rate)),
        }
    };
}

/// The marimba's line in the catalogue. Its notes go from C2 to C7.
pub const MARIMBA_ENTRY: Entry = entry!(
    "marimba",
    "Marimba",
    [65.41, 130.81, 261.63, 523.25, 1046.5, 2093.0],
    MARIMBA_CONTROLS,
    Solid::Marimba
);
/// The xylophone's: F4 to C8.
pub const XYLOPHONE_ENTRY: Entry = entry!(
    "xylophone",
    "Xylophone",
    [349.23, 698.46, 1396.9, 2793.8, 4186.0],
    XYLOPHONE_CONTROLS,
    Solid::Xylophone
);
/// The vibraphone's: F3 to F6.
pub const VIBRAPHONE_ENTRY: Entry = entry!(
    "vibraphone",
    "Vibraphone",
    [174.61, 349.23, 698.46, 1396.9],
    VIBRAPHONE_CONTROLS,
    Solid::Vibraphone
);
/// The glockenspiel's: G5 to C8.
pub const GLOCKENSPIEL_ENTRY: Entry = entry!(
    "glockenspiel",
    "Glockenspiel",
    [783.99, 1567.98, 3135.96, 4186.0],
    GLOCKENSPIEL_CONTROLS,
    Solid::Glockenspiel
);

/// The tubular bells': C4 to F5. The pitch that is heard is an octave below the
/// fourth mode, and no mode is there.
pub const TUBULAR_BELLS_ENTRY: Entry = entry!(
    "tubular-bells",
    "Tubular bells",
    [261.63, 392.0, 523.25, 698.46],
    TUBULAR_BELLS_CONTROLS,
    Solid::TubularBells,
    2.0,
    "Modal synthesis (J. M. Adrien, 1991) with the mean partials of 233 measured tubes: W. A. Hibbert, Tubular bells, 2022"
);
/// The singing bowl's, over the sizes that were measured.
pub const SINGING_BOWL_ENTRY: Entry = entry!(
    "singing-bowl",
    "Singing bowl",
    [82.41, 130.81, 196.0, 293.66, 440.0],
    SINGING_BOWL_CONTROLS,
    Solid::SingingBowl,
    1.0,
    "Modal synthesis (J. M. Adrien, 1991) with the partials of a measured bowl: A. Golas and R. Filipek, Archives of Acoustics 41(1), 2016; beating pairs: D. Terwagne and J. W. M. Bush, Nonlinearity 24, 2011"
);
/// The kalimba's: G3 to C6.
pub const KALIMBA_ENTRY: Entry = entry!(
    "kalimba",
    "Kalimba",
    [196.0, 392.0, 587.33, 1046.5],
    KALIMBA_CONTROLS,
    Solid::Kalimba,
    1.0,
    "Modal synthesis (J. M. Adrien, 1991) with measured tines: D. Chapman, Canadian Acoustics 34(3), 2006"
);
/// The celesta's: C4 to C8.
pub const CELESTA_ENTRY: Entry = entry!(
    "celesta",
    "Celesta",
    [261.63, 523.25, 1046.5, 2093.0, 4186.0],
    CELESTA_CONTROLS,
    Solid::Celesta,
    1.0,
    "Modal synthesis (J. M. Adrien, 1991) with the partials of a measured steel bar: C. Gough, Springer Handbook of Acoustics, 2007, ch. 15"
);

/// One solid, played by the lab.
struct Played {
    solid: solids::Solid,
    /// What it is told, kept from one sample to the next.
    settings: Settings,
}

impl Played {
    /// A solid at rest.
    fn new(instrument: Solid, rate: f32) -> Self {
        Self {
            solid: solids::Solid::new(rate),
            settings: Settings::usual(instrument, 440.0),
        }
    }
}

impl Instrument for Played {
    #[inline]
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        let instrument = self.settings.instrument;
        let [hardness, ring, mute] = play.settings();
        self.settings = Settings {
            hz: play.hz,
            hardness: hardness / 100.0,
            ring,
            damp: mute / 100.0,
            ..self.settings
        };
        // What comes after the first three, as each has it.
        let rest = play.controls.get(3..).unwrap_or(&[]);
        match rest {
            [beats] if instrument.beats() => self.settings.beats = *beats,
            [place, tube @ ..] => {
                self.settings.place = place / 50.0;
                self.settings.resonator = tube.first().map_or(1.0, |tube| tube / 100.0);
            }
            [] => {}
        }
        // Only an instrument with dampers stops when the key is let go.
        let free = play.gate || !instrument.has_damper();
        self.solid
            .tick(&self.settings, play.strike.then_some(play.velocity), free)
    }

    fn bytes(&self) -> usize {
        size_of::<Self>()
    }
}

#[cfg(test)]
mod tests;
