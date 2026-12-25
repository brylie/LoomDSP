//! What a note effect's picture shows (module-faces.md, The note picture): the
//! example notes that go in, and the notes that come out of them.
//!
//! Each effect works out its own picture from the functions its `process`
//! runs, so the picture is the sound. The functions run on the control
//! thread and may allocate. They count time in frames, as the modules do.
//! They draw every note the module asks for: a note that a full set of
//! voices steals is not cut short.

pub use super::arpeggiator::picture::arpeggiator_picture;
pub use super::hold::picture::hold_picture;
pub use super::repeat::picture::repeat_picture;
pub use super::strum::picture::strum_picture;
pub use super::variation::picture::variation_picture;

/// How long the example key of a single note is held, in seconds.
pub const EXAMPLE_KEY: f64 = 0.1;

/// The pitch of the example of a single note: middle C.
pub const EXAMPLE_PITCH: f32 = 0.0;

/// The pitches of Strum's example chord: C4, E4, G4, and C5 of 12 equal. The
/// Arpeggiator's is the first three.
pub const EXAMPLE_CHORD: [f32; 4] = [0.0, 4.0 / 120.0, 7.0 / 120.0, 0.1];

/// The Arpeggiator's example keys in the order they go down: C4, G4, E4. Low,
/// high, middle, so As played does not look the same as Up.
pub const EXAMPLE_PLAYED: [f32; 3] = [EXAMPLE_CHORD[0], EXAMPLE_CHORD[2], EXAMPLE_CHORD[1]];

/// The velocity of every example note.
pub const EXAMPLE_VELOCITY: f32 = 1.0;

/// `words` after "Example", as a picture's readout starts.
pub(super) fn example(words: &str) -> String {
    format!("Example: {words}")
}
