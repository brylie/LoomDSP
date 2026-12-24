//! Small simulated systems: things that fall, wander, and fall into step.
//! Each is a plain struct with a `tick`, as the other algorithms here are
//! (dsp-algorithms.md), and each module that wraps one is in the module
//! catalogue's Physics, Field, Pattern, or Phase groups
//! (docs/design/living-systems.md).

pub mod attractor;
pub mod bounce;
pub mod brownian;
pub mod chaotic_source;
pub mod escape_time;
pub mod flow;
pub mod grid;
pub mod henon;
pub mod iterated_map;
pub mod logistic;
pub mod lorenz;
pub mod pendulum;
pub mod pulse_coupled;
pub mod stochastic;
pub mod voronoi;
