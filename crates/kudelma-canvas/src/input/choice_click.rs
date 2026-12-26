//! What a press on a button-like part of a tile does when it is let go.

/// What a stationary click on a choice control does.
#[derive(Debug, Clone)]
pub(super) enum ChoiceClick {
    Set(u32, usize, f32),
    Open(u32, usize),
    /// A press on a meter's clip light, which clears it on release.
    ClearClip(u32, usize),
    /// A press on a curve's empty space, at `x` across the curve, which
    /// adds a point there on release (panel-widgets.md, Curve, Pointer).
    CurveAdd(u32, usize, f32),
    /// A press on a curve's expand mark, which opens its larger view on
    /// release (panel-widgets.md, Larger view).
    OpenLarger(u32, usize),
    /// A press on a step grid's "+" cell, which adds a step on release
    /// (panel-widgets.md, Step grid, The + cell).
    AddStep(u32, usize),
}
