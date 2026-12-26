//! The motion limits the token export reports (visual-system.md, Token
//! export and gallery): how often a moving face draws, and how reduced
//! motion steps. They are behaviour, not style, so they are plain
//! constants outside the token walk, and a restyle cannot change them. The
//! canvas and the app read them from here, so the export and the code hold
//! one value ([module faces](../../docs/design/module-faces.md), rule 5 and
//! Reduced motion).

use std::time::Duration;

/// The moving faces' shared tick: at most 30 frames a second
/// (module-faces.md, rule 5; ui-layer.md, section 3, rule 9).
pub const FACE_TICK: Duration = Duration::from_micros(33_333);

/// With reduced motion, a moving mark steps at most this often: a number
/// line's dots, a ring the transport does not drive, a trigger light's hold
/// (module-faces.md, Reduced motion).
pub const REDUCED_STEP: Duration = Duration::from_millis(250);

/// With reduced motion, a still picture (a scope, a spectrum, a level
/// history, a face's curve) is a snapshot refreshed this often, labelled
/// with its age (module-faces.md, Reduced motion).
pub const SNAPSHOT: Duration = Duration::from_secs(1);

/// How long the outline of a tile that grew takes to slide to its new place
/// (free-places.md, A tile that grows). With reduced motion it does not
/// slide.
pub const TILE_SLIDE: Duration = Duration::from_millis(200);
