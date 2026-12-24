//! The four button roles' colours and relief (visual-system.md, Role tokens).

crate::group! {
    /// Each button role's look in each state.
    pub struct Buttons {
        /// The one main action of a view.
        primary: (ButtonRole),
        /// A mode that is on: lit and pressed in, as a lit button on a
        /// hardware panel stays down.
        lit: (ButtonRole),
        /// Every other button.
        secondary: (ButtonRole),
        /// Panic.
        danger: (ButtonRole),
        /// Small inline actions.
        plain: (ButtonRole),
    }
}

crate::group! {
    /// A button role's look in each state.
    pub struct ButtonRole {
        /// Neither hovered nor pressed, and turned on.
        normal: (ButtonState),
        /// The pointer is over it.
        hovered: (ButtonState),
        /// A press on it is held.
        pressed: (ButtonState),
        /// Turned off.
        off: (ButtonState),
    }
}

crate::group! {
    /// A button's look in one state.
    pub struct ButtonState {
        /// The fill inside the button. Clear when the state has none.
        fill: Colour,
        /// The colour of its label.
        text: Colour,
        /// A raised body's shading: how much lighter its fill is at its
        /// top and darker at its foot, as a share. 0 when it is not raised.
        shade: Ratio,
        /// The opacity of a raised body's light top edge. 0 when it is not
        /// raised.
        light: Ratio,
        /// How far a sunk body's inner shade reaches from its top. 0 when
        /// it is not sunk.
        sink: Size,
    }
}
