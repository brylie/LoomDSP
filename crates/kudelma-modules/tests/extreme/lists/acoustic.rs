//! The acoustic set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::{input, param};
use kudelma_modules::acoustic;

/// Why a huge gate leaves a struck bar ringing.
const STRIKE_RINGS: &str = "A huge gate is a real rising edge, so it really strikes, with the pitch and the velocity \
                            read at that moment, and the bar rings on for seconds, as a real one does.";

/// Why a huge pitch or velocity changes a struck bar past its own note.
const STRIKE_KEEPS: &str = "A strike reads the pitch and the velocity. A huge one is held to the highest note or a full \
                            blow, so that note really sounds, and the bar rings on into the notes after it.";

/// Why a huge gate leaves a plucked string ringing.
const PLUCK_RINGS: &str = "A huge gate is a real rising edge, so it really plucks, and the string rings on for seconds, \
                           as a real one does.";

/// Why a huge pitch changes a plucked string after it is gone.
const BEND_KEEPS: &str = "The string follows its pitch, so a huge one really bends it to its highest note, where the \
                          waves on it die away much sooner.";

/// Why a huge velocity changes a plucked string after it is gone.
const PLUCK_KEEPS: &str = "A pluck reads the velocity. A huge one is held to a full pull, and the string that was \
                           pulled that far rings on.";

/// Why a huge gate leaves a drum ringing.
const STROKE_RINGS: &str = "A huge gate is a real rising edge, so it really strikes, and the skin rings on for a \
                            second or more, as a real one does.";

/// Why a huge gate, velocity, or pedal leaves a cymbal ringing.
const PLATES_RING: &str = "A huge gate is a real rising edge and a huge velocity a full stroke, so the stick really \
                           strikes, and a huge pedal is held to closed, so the plates really clap. The plates ring \
                           on after it, as real ones do, with a hiss drawn from the next random numbers.";

/// Why a huge gate, velocity, or motion leaves a shaken instrument playing other hits.
const HITS_MOVE_ON: &str = "A huge gate is a real rising edge, a huge velocity a full stroke, and a huge motion a hard \
                            throw, so the beads or the stick really hit. Each hit draws the next random numbers, so \
                            the hits after it are others of the same kind.";

/// Why a huge gate leaves beads settling.
const BEADS_SETTLE: &str = "A huge gate and a huge motion really throw the beads, which take up to half a second to \
                            settle, and bells ring on after that. The peas of the maracas fall back and bounce \
                            again, the last of them 363 ms after the throw. The shaker also returns. Its output \
                            matches an ordinary throw sample for sample in \
                            `the_shaker_settles_like_an_ordinary_throw_after_huge_inputs`. All come to rest, as \
                            `a_hard_throw_ends_in_silence` checks in kudelma-dsp.";

/// Why a huge input leaves a bowed string in another part of its swing.
const BOW_MOVES_ON: &str = "A huge gate or arm really draws the bow, a huge velocity draws it at full speed, and a huge \
                            pitch bends the note to its highest. So the bow stands elsewhere after it, and the string \
                            is in another part of its swing, which a bow keeps going for as long as it is drawn.";

/// Why a huge gate leaves a bowed string sounding after it.
const BOWED_RINGS: &str = "A huge gate is a real rising edge, so it really starts a note. A short stroke is played to \
                           its end, a plucked string rings on, and the bow stays where it was drawn to.";

/// The acoustic set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(acoustic::BARS, "gate"), STRIKE_RINGS),
    (input!(acoustic::BARS, "pitch"), STRIKE_KEEPS),
    (input!(acoustic::BARS, "velocity"), STRIKE_KEEPS),
    (input!(acoustic::BELLS, "gate"), STRIKE_RINGS),
    (input!(acoustic::BELLS, "pitch"), STRIKE_KEEPS),
    (input!(acoustic::BELLS, "velocity"), STRIKE_KEEPS),
    (input!(acoustic::BOWED_STRING, "pitch"), BOW_MOVES_ON),
    (input!(acoustic::BOWED_STRING, "gate"), BOW_MOVES_ON),
    (input!(acoustic::BOWED_STRING, "velocity"), BOW_MOVES_ON),
    (input!(acoustic::BOWED_STRING, "arm"), BOW_MOVES_ON),
    (input!(acoustic::CYMBAL, "gate"), PLATES_RING),
    (input!(acoustic::CYMBAL, "velocity"), PLATES_RING),
    (input!(acoustic::DRUM, "gate"), STROKE_RINGS),
    (input!(acoustic::PLUCKED_STRING, "gate"), PLUCK_RINGS),
    (input!(acoustic::PLUCKED_STRING, "pitch"), BEND_KEEPS),
    (input!(acoustic::PLUCKED_STRING, "velocity"), PLUCK_KEEPS),
    (input!(acoustic::SHAKER, "gate"), HITS_MOVE_ON),
    (input!(acoustic::SHAKER, "velocity"), HITS_MOVE_ON),
    (input!(acoustic::SHAKER, "motion"), HITS_MOVE_ON),
    (input!(acoustic::STRING_SECTION, "pitch"), BOW_MOVES_ON),
    (input!(acoustic::STRING_SECTION, "gate"), BOW_MOVES_ON),
    (input!(acoustic::STRING_SECTION, "arm"), BOW_MOVES_ON),
    (input!(acoustic::STRING_SECTION, "velocity"), BOW_MOVES_ON),
];

/// The acoustic set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: acoustic::BARS.id,
        inputs: Inputs::Any,
        settings: &[(param!(acoustic::BARS, "let_ring"), 1.0)],
        reason: STRIKE_RINGS,
    },
    AllInputException {
        module: acoustic::BARS.id,
        inputs: Inputs::Busy,
        settings: &[(param!(acoustic::BARS, "let_ring"), 0.0)],
        reason: STRIKE_KEEPS,
    },
    AllInputException {
        module: acoustic::BELLS.id,
        inputs: Inputs::Any,
        settings: &[(param!(acoustic::BELLS, "let_ring"), 1.0)],
        reason: STRIKE_RINGS,
    },
    AllInputException {
        module: acoustic::BELLS.id,
        inputs: Inputs::Busy,
        settings: &[(param!(acoustic::BELLS, "let_ring"), 0.0)],
        reason: STRIKE_KEEPS,
    },
    AllInputException {
        module: acoustic::CYMBAL.id,
        inputs: Inputs::Busy,
        settings: &[],
        reason: PLATES_RING,
    },
    AllInputException {
        module: acoustic::DRUM.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::DRUM, "instrument"), 0.0)],
        reason: STROKE_RINGS,
    },
    AllInputException {
        module: acoustic::DRUM.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::DRUM, "instrument"), 1.0)],
        reason: STROKE_RINGS,
    },
    AllInputException {
        module: acoustic::DRUM.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::DRUM, "instrument"), 2.0)],
        reason: STROKE_RINGS,
    },
    AllInputException {
        module: acoustic::DRUM.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::DRUM, "instrument"), 4.0)],
        reason: STROKE_RINGS,
    },
    AllInputException {
        module: acoustic::DRUM.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::DRUM, "instrument"), 5.0)],
        reason: STROKE_RINGS,
    },
    AllInputException {
        module: acoustic::PLUCKED_STRING.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::PLUCKED_STRING, "let_ring"), 1.0)],
        reason: PLUCK_RINGS,
    },
    AllInputException {
        module: acoustic::PLUCKED_STRING.id,
        inputs: Inputs::Busy,
        settings: &[],
        reason: PLUCK_RINGS,
    },
    AllInputException {
        module: acoustic::SHAKER.id,
        inputs: Inputs::Busy,
        settings: &[],
        reason: HITS_MOVE_ON,
    },
    AllInputException {
        module: acoustic::SHAKER.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::SHAKER, "instrument"), 0.0)],
        reason: BEADS_SETTLE,
    },
    AllInputException {
        module: acoustic::SHAKER.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::SHAKER, "instrument"), 1.0)],
        reason: BEADS_SETTLE,
    },
    AllInputException {
        module: acoustic::SHAKER.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::SHAKER, "instrument"), 2.0)],
        reason: BEADS_SETTLE,
    },
    AllInputException {
        module: acoustic::SHAKER.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::SHAKER, "instrument"), 3.0)],
        reason: BEADS_SETTLE,
    },
    AllInputException {
        module: acoustic::BOWED_STRING.id,
        inputs: Inputs::Busy,
        settings: &[],
        reason: BOW_MOVES_ON,
    },
    AllInputException {
        module: acoustic::BOWED_STRING.id,
        inputs: Inputs::Default,
        settings: &[],
        reason: BOWED_RINGS,
    },
    AllInputException {
        module: acoustic::STRING_SECTION.id,
        inputs: Inputs::Busy,
        settings: &[],
        reason: BOW_MOVES_ON,
    },
    AllInputException {
        module: acoustic::STRING_SECTION.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::STRING_SECTION, "technique"), 1.0)],
        reason: BOWED_RINGS,
    },
    AllInputException {
        module: acoustic::STRING_SECTION.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::STRING_SECTION, "technique"), 2.0)],
        reason: BOWED_RINGS,
    },
    AllInputException {
        module: acoustic::STRING_SECTION.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::STRING_SECTION, "technique"), 3.0)],
        reason: BOWED_RINGS,
    },
    AllInputException {
        module: acoustic::STRING_SECTION.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::STRING_SECTION, "technique"), 4.0)],
        reason: BOWED_RINGS,
    },
    AllInputException {
        module: acoustic::STRING_SECTION.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::STRING_SECTION, "technique"), 5.0)],
        reason: BOWED_RINGS,
    },
    AllInputException {
        module: acoustic::STRING_SECTION.id,
        inputs: Inputs::Default,
        settings: &[(param!(acoustic::STRING_SECTION, "technique"), 8.0)],
        reason: BOWED_RINGS,
    },
];
