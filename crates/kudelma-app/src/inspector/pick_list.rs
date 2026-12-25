//! The inspector's list of a parameter's choice names. It leaves out the
//! choices held back (panels.md, Choices held back), so a row's place in the
//! list is not the choice it stands for: every step and every pick goes
//! through [`PickList::places`].

use crate::style;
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
    /// The icon before each row's name, or none (ADR-0110).
    #[serde(skip)]
    pub icons: Vec<kudelma_style::Icon>,
}

impl PickList {
    /// The list of the choices of `spec`, a parameter of the module with ID
    /// `module`, while it is at choice `now`.
    pub(super) fn of(module: &str, spec: &ParamSpec, now: usize) -> Self {
        let choices = spec.options.choices;
        let places = kudelma_canvas::listed_options(choices.len(), spec.left_out_choices(), now);
        let icons = crate::param::choice_icons(module, spec);
        Self {
            icons: places.iter().filter_map(|&place| icons.get(place).copied()).collect(),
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
        let select = Select::new(label, options, Some(self.selected), look).standing_for(&self.places);
        if self.icons.is_empty() {
            return select;
        }
        let looks = self
            .icons
            .iter()
            .map(|&icon| style::drawing_look(icon, style::TEXT_DIM));
        select.icons(looks.collect(), style::ICON_ROW, style::ICON_GAP)
    }
}

#[cfg(test)]
mod tests;
