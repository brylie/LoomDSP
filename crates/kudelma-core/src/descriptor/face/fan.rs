//! What a voice fan is worked out from (module-faces.md, The voice fan): a
//! dot for each voice, at the offset its module adds to it.

/// How a voice fan is drawn, on the module's own functions, so the picture
/// and the sound cannot disagree.
#[derive(Debug, Clone, Copy)]
pub struct FanDraw {
    /// The parameter that every offset is multiplied by: the handle's.
    pub amount: &'static str,
    /// The fan at the module's parameter values, for a cable of this many
    /// voices.
    pub fan: fn(&[f32], usize) -> VoiceFan,
}

/// Where each voice stands, before the amount.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoiceFan {
    /// Each voice's offset, first to last.
    pub offsets: Vec<f32>,
    /// How far each voice may wander from its offset, to each side. 0 for a
    /// module whose voices keep their places.
    pub wander: f32,
    /// The lowest and the highest offset a voice can have, without its
    /// wander.
    pub reach: [f32; 2],
    /// The seed that picked the offsets, where one did.
    pub seed: Option<u32>,
}
