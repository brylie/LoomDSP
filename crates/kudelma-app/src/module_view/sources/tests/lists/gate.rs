//! The gate set's entries in the module view's lists.

use kudelma_core::OutputKey;

/// The gate set's part of [`super::QUIET`]: none. Melody Chain plays its style
/// with nothing taught, so every gate-set output carries a signal.
pub(super) const QUIET: &[(OutputKey, &str)] = &[];
