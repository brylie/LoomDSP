//! What a choice parameter changes on the tile: when a control shows
//! (ADR-0030), and the labels of its inputs (ADR-0104).

use super::{InputLabels, ParamSpec};

/// A condition on one choice parameter of the same module, or on either of
/// two (ADR-0030; `docs/design/panels.md`, Hidden controls).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownWhen {
    /// The choice parameter's name.
    pub param: &'static str,
    /// The choices, by index from 0, under which the widget shows.
    pub choices: &'static [u32],
    /// A second choice parameter with its choices. The widget shows when
    /// either condition holds. Set with [`ParamSpec::or_when`].
    pub or: Option<(&'static str, &'static [u32])>,
}

impl ShownWhen {
    /// A condition on one choice parameter.
    pub(crate) const fn new(param: &'static str, choices: &'static [u32]) -> Self {
        Self {
            param,
            choices,
            or: None,
        }
    }

    /// Each choice parameter it reads, with the choices that show the
    /// widget. Any one of them is enough.
    pub fn conditions(self) -> impl Iterator<Item = (&'static str, &'static [u32])> {
        std::iter::once((self.param, self.choices)).chain(self.or)
    }
}

impl ParamSpec {
    /// Shows the parameter's widget only while the choice parameter `param`
    /// holds one of `choices`, counted from 0 (ADR-0030). The inspector
    /// still lists it. The registry refuses a `param` that is missing or
    /// has no choice names, and a choice it does not have.
    pub const fn shown_when(mut self, param: &'static str, choices: &'static [u32]) -> Self {
        self.options.shown_when = Some(ShownWhen::new(param, choices));
        self
    }

    /// Shows the parameter's widget under a second condition too: while the
    /// choice parameter `param` holds one of `choices`, whatever the
    /// condition of [`ParamSpec::shown_when`] says. It comes after that
    /// call, and the registry checks it the same way.
    ///
    /// # Panics
    ///
    /// At compile time, with no [`ParamSpec::shown_when`] before it: a
    /// widget with no condition always shows.
    pub const fn or_when(mut self, param: &'static str, choices: &'static [u32]) -> Self {
        let Some(when) = &mut self.options.shown_when else {
            panic!("`or_when` comes after `shown_when`");
        };
        when.or = Some((param, choices));
        self
    }

    /// Gives inputs a label for each choice of this parameter, for a jack
    /// whose job changes with the mode (ADR-0104). The label follows the
    /// stored choice, never a modulated one. The registry refuses a
    /// parameter without choice names, an input the module does not have or
    /// that has its labels already, a count that does not match the
    /// choices, an empty label, and an input whose own label is not the
    /// one of the default choice.
    pub const fn input_labels(mut self, labels: &'static [InputLabels]) -> Self {
        self.options.input_labels = labels;
        self
    }
}
