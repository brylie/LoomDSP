//! Names that many module types share by convention, so that code which
//! works on any module can find a port or parameter by its role.
//!
//! Code names one module's port or parameter with a typed key (ADR-0080).
//! Generic code cannot: it reads, for example, the copy count of whatever
//! module it is given. Such a name is an edge (ADR-0080). Each one lives
//! here, once, so a typo fails in one place. A registry test in
//! `kudelma-modules` checks that every module that uses one of these names
//! gives it the kind the generic code expects.

/// The parameter that sets how many voice copies a module makes: a whole
/// number that changes the graph's shape (polyphony.md).
pub const VOICES: &str = "voices";

/// The parameter that seeds a module's random streams: a whole number, so
/// the same seed always gives the same streams (rand.rs).
pub const SEED: &str = "seed";

/// The own-phase inputs and parameters an oscillator with its own phase
/// has, in the places the shared code expects (`kudelma_modules::own_phase`).
pub mod own_phase {
    /// The pitch input, input 0.
    pub const PITCH: &str = "pitch";
    /// The phase input, input 1.
    pub const PHASE: &str = "phase";
    /// The phase modulation input, input 2.
    pub const PHASE_MOD: &str = "phase_mod";
    /// The tune parameter.
    pub const TUNE: &str = "tune";
    /// The octave parameter.
    pub const OCTAVE: &str = "octave";
}

/// The displays a taps face reads from whatever module draws one
/// (module-faces.md, the taps face).
pub mod taps {
    /// The time the face's band runs to, in seconds. Every taps face reads it.
    pub const TIME_NOW: &str = "time_now";
    /// Whether that time is held: 1 while held, else 0.
    pub const HELD: &str = "held";
}

/// The Transport role's run input: a gate that starts and stops the
/// clock (clock.md).
pub const RUN: &str = "run";
