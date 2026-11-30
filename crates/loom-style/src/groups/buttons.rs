//! The four button roles' colours (visual-system.md, Role tokens).

crate::group! {
    /// Each button role's look in each state.
    pub struct Buttons {
        /// The one main action of a view, or a mode that is on.
        primary: (ButtonRole),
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
    }
}
