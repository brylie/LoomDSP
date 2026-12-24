//! The mix set's entries in the lists of `scene/tests/`.

use kudelma_modules::mix;
/// The mix set's part of [`super::ROWS_OFF_CENTRE`].
pub(super) const ROWS_OFF_CENTRE: &[(&str, u8)] = &[
    // M, S, and the pan bars stand under and over their strips' faders,
    // and the output meter stands beside the faders alone, on the right
    // (module-faces.md, The Levels face).
    (mix::MIXER.id, 8),
    (mix::MIXER.id, 10),
    (mix::STEREO_MIXER.id, 0),
    (mix::STEREO_MIXER.id, 10),
    (mix::STEREO_MIXER.id, 12),
];
