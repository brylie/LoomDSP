//! Built-in abstractions: patch files bundled with the app, listed first in
//! the module browser and inserted as a copy (`docs/design/sub-patches.md`,
//! Built-in abstractions). They are embedded at build time, so they are
//! trusted text, not files read from the player's library folder.

use kudelma_patch::Patch;
use std::sync::OnceLock;

/// One built-in abstraction.
#[derive(Debug)]
pub struct Builtin {
    /// The file's stem, which keys its browser row (`browser/list/builtin/<stem>`).
    pub stem: &'static str,
    /// The name the browser shows: the patch's own name.
    pub name: &'static str,
    /// The patch file's text.
    pub text: &'static str,
    /// The description, read from the text the first time it is asked for,
    /// so the browser does not parse the file each time it builds a row.
    description: OnceLock<String>,
}

impl Builtin {
    /// The patch. The text is fixed at build time and a test proves every
    /// built-in reads, so a failure here is a bug in the bundled file.
    pub fn patch(&self) -> Patch {
        Patch::from_ron(self.text).unwrap_or_else(|e| panic!("the built-in {} reads: {e}", self.stem))
    }

    /// The one-sentence description the browser shows and a screen reader
    /// reads: the patch's own.
    pub fn description(&self) -> &str {
        self.description.get_or_init(|| self.patch().metadata.description)
    }
}

/// Every built-in abstraction, in the order the browser lists them.
pub static ALL: [Builtin; 17] = [
    Builtin {
        stem: "synth-voice",
        name: "Synth voice",
        text: include_str!("../library/Synth voice.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "effect-chain",
        name: "Effect chain",
        text: include_str!("../library/Effect chain.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "chord-sequencer",
        name: "Chord sequencer",
        text: include_str!("../library/Chord sequencer.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "euclidean-rings",
        name: "Euclidean rings",
        text: include_str!("../library/Euclidean rings.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "vibrato",
        name: "Vibrato",
        text: include_str!("../library/Vibrato.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "scale-melody",
        name: "Scale melody",
        text: include_str!("../library/Scale melody.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "changing-melody",
        name: "Changing melody",
        text: include_str!("../library/Changing melody.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "fade",
        name: "Fade",
        text: include_str!("../library/Fade.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "string-model",
        name: "String model",
        text: include_str!("../library/String model.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "cross-modulated-pair",
        name: "Cross-modulated pair",
        text: include_str!("../library/Cross-modulated pair.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "endless-glissando",
        name: "Endless glissando",
        text: include_str!("../library/Endless glissando.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "fm-operator",
        name: "FM operator",
        text: include_str!("../library/FM operator.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "drum-voice",
        name: "Drum voice",
        text: include_str!("../library/Drum voice.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "envelope-filter",
        name: "Envelope filter",
        text: include_str!("../library/Envelope filter.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "tremolo",
        name: "Tremolo",
        text: include_str!("../library/Tremolo.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "harmonic-tremolo",
        name: "Harmonic tremolo",
        text: include_str!("../library/Harmonic tremolo.ron"),
        description: OnceLock::new(),
    },
    Builtin {
        stem: "auto-pan",
        name: "Auto-pan",
        text: include_str!("../library/Auto-pan.ron"),
        description: OnceLock::new(),
    },
];

#[cfg(test)]
mod tests;
