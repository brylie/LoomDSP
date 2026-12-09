//! Small simulated systems: things that fall, wander, and fall into step.
//! Each is a plain struct with a `tick`, as the other algorithms here are
//! (dsp-algorithms.md), and each module that wraps one is in the module
//! catalogue's Physics or Phase groups (docs/design/living-systems.md).

pub mod bounce;
pub mod brownian;
pub mod pulse_coupled;
