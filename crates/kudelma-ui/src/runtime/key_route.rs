//! The input route, as one ordered table (ADR-0073, rule 4; ui-layer.md,
//! section 6, rule 6).
//!
//! Every input event the driver gives goes through [`KEY_ROUTE`], one step
//! at a time, until a step takes it. The steps are the spec's, in its
//! order, with the runtime's own steps between them where the spec puts
//! them: a select's keys before Tab (section 6, rule 12), Escape on hover
//! text before the keys an element around the focus takes first (section
//! 5, rule 11), and so on. Each step says which rule it keeps, and whether
//! it runs while an input method composes text in a focused field: then
//! every key is the input method's, Tab and Space too, so only the steps
//! that must outrank it, and the field itself, run.
//!
//! The table is the order; `Runtime::key_step` is what each step does, in
//! one exhaustive `match`. A new step is one entry here and one arm there,
//! and `tests.rs` checks the order against the spec.

/// One step of the input route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyStep {
    /// The app's always-heard keys, such as Panic (step 1).
    Always,
    /// Escape cancels a drag from a drag source (section 5, rule 20).
    EscapeDrag,
    /// The focused widget's early keys: a select's (section 6, rule 12),
    /// so Tab from an open list chooses before it moves the focus.
    WidgetFirst,
    /// Escape hides hover text shown for the pointer, before the keys an
    /// element around the focus takes first (section 5, rule 11).
    EscapeHint,
    /// A focused custom element: the keys an element around it takes
    /// first (step 2b), then the element itself (step 3), before Tab, so
    /// Tab moves inside it until it lets Tab go (section 9, rule 2).
    FocusedCustom,
    /// Tab and Shift+Tab move the focus (section 6, rule 1).
    Tab,
    /// The keys an element around the focus takes first (step 2b), when
    /// the focus is on none of the runtime's custom elements.
    TakenFirst,
    /// Enter and Space on a focused button, switch, or link (section 3,
    /// rule 4; step 3).
    Activate,
    /// The focused widget's later keys: a slider's and a number box's (step 3).
    Widget,
    /// A focused scroll container's scroll keys (section 5, rule 12;
    /// step 3).
    Scroll,
    /// A focused text field takes its keys, while composing too (step 3).
    Field,
    /// A scroll key the focused element left moves the nearest scroll
    /// container around it (step 3).
    ScrollAround,
    /// An open question has every key left (step 2).
    Question,
    /// What nothing took: a pointer event to the panels, a key to the
    /// window's home element, then the app's overlay, canvas, and
    /// shortcuts (steps 5 and 6).
    Elsewhere,
}

/// The input route: every step, in the order the runtime asks them.
pub(crate) const KEY_ROUTE: [KeyStep; 14] = [
    KeyStep::Always,
    KeyStep::EscapeDrag,
    KeyStep::WidgetFirst,
    KeyStep::EscapeHint,
    KeyStep::FocusedCustom,
    KeyStep::Tab,
    KeyStep::TakenFirst,
    KeyStep::Activate,
    KeyStep::Widget,
    KeyStep::Scroll,
    KeyStep::Field,
    KeyStep::ScrollAround,
    KeyStep::Question,
    KeyStep::Elsewhere,
];

impl KeyStep {
    /// True when the step runs while an input method composes text in the
    /// focused field. Panic outranks the composition, Escape still ends a
    /// drag, and the field takes the keys; what the field leaves goes on
    /// as any key does.
    pub(crate) fn while_composing(self) -> bool {
        match self {
            Self::Always | Self::EscapeDrag | Self::Field | Self::ScrollAround | Self::Question | Self::Elsewhere => {
                true
            }
            Self::WidgetFirst
            | Self::EscapeHint
            | Self::FocusedCustom
            | Self::Tab
            | Self::TakenFirst
            | Self::Activate
            | Self::Widget
            | Self::Scroll => false,
        }
    }

    /// The step of ui-layer.md, section 6, rule 6, it belongs to: `None`
    /// for one of the runtime's own steps that the rule does not number.
    /// The test of the route's order reads it.
    #[cfg(test)]
    pub(crate) fn spec_step(self) -> Option<&'static str> {
        match self {
            Self::Always => Some("1"),
            Self::Question => Some("2"),
            Self::TakenFirst => Some("2b"),
            Self::FocusedCustom | Self::Activate | Self::Widget | Self::Scroll | Self::Field | Self::ScrollAround => {
                Some("3")
            }
            Self::Elsewhere => Some("5"),
            Self::EscapeDrag | Self::WidgetFirst | Self::EscapeHint | Self::Tab => None,
        }
    }
}

/// What the steps of one event share: whether it composes, whether the
/// focus is on a custom element, and what the turn learned.
pub(crate) struct KeyTurn {
    /// An input method composes text in the focused field.
    pub(crate) composing: bool,
    /// The focus is on one of the runtime's custom elements, as the
    /// `FocusedCustom` step found.
    pub(crate) custom: bool,
    /// Something that shows changed.
    pub(crate) redraw: bool,
    /// What the screen reader tree reports changed.
    pub(crate) reported: bool,
}

#[cfg(test)]
mod tests;
