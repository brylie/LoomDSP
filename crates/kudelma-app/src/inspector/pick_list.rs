//! The inspector's list of a parameter's choice names. It leaves out the
//! choices held back (panels.md, Choices held back), so a row's place in the
//! list is not the choice it stands for: every step and every pick goes
//! through [`PickList::places`].

use kudelma_core::ParamSpec;
use kudelma_ui::{Select, SelectStyle};
use serde::Serialize;

/// The choice names a parameter offers, and its current one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickList {
    pub choices: Vec<&'static str>,
    /// The row of the current value's name.
    pub selected: usize,
    /// The choice each row stands for, counted in the parameter's full list.
    #[serde(skip)]
    pub places: Vec<usize>,
}

impl PickList {
    /// The list of `spec`'s choices while it is at choice `now`.
    pub(super) fn of(spec: &ParamSpec, now: usize) -> Self {
        let choices = spec.options.choices;
        let places = kudelma_canvas::listed_options(choices.len(), spec.left_out_choices(), now);
        Self {
            choices: places.iter().map(|&place| choices[place]).collect(),
            selected: places.iter().position(|&place| place == now).unwrap_or(0),
            places,
        }
    }

    /// The choices one row down and one row up from the current one, or
    /// `None` at an end of the list.
    pub(super) fn beside(&self) -> (Option<usize>, Option<usize>) {
        let up = self.selected.checked_sub(1).and_then(|row| self.places.get(row));
        (self.places.get(self.selected + 1).copied(), up.copied())
    }

    /// The toolkit's select, which tells the app the choice a row stands for.
    pub(super) fn select(&self, label: &str, look: SelectStyle) -> Select {
        let options = self.choices.iter().map(|name| crate::param::shown_name(name)).collect();
        Select::new(label, options, Some(self.selected), look).standing_for(&self.places)
    }
}
