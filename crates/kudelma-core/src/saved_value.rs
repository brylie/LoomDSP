//! A parameter's value as a patch file holds it: a number, or the name of a
//! choice (ADR-0092). The engine itself plays numbers only.

use crate::{ModuleDescriptor, ModuleNames, Node, ParamSpec};
use std::fmt;

/// A parameter's value in a patch file.
///
/// A list can be put in another order, or grow in the middle, and a patch that
/// names its choice still means the same one.
#[derive(Debug, Clone, PartialEq)]
pub enum SavedValue {
    /// The value of a parameter that names no choices.
    Number(f32),
    /// The name of a choice, as the player sees it.
    Choice(String),
}

impl From<f32> for SavedValue {
    fn from(value: f32) -> Self {
        Self::Number(value)
    }
}

impl From<&str> for SavedValue {
    fn from(name: &str) -> Self {
        Self::Choice(name.to_string())
    }
}

impl SavedValue {
    /// The number, or `None` for the name of a choice.
    pub fn number(&self) -> Option<f32> {
        match self {
            Self::Number(value) => Some(*value),
            Self::Choice(_) => None,
        }
    }
}

impl fmt::Display for SavedValue {
    /// The value as the file writes it: a number, or a name in quotes.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(value) => write!(f, "{value}"),
            Self::Choice(name) => write!(f, "{name:?}"),
        }
    }
}

impl ParamSpec {
    /// `value` as a patch file holds it: by name on a parameter with choices.
    pub fn saved(&self, value: f32) -> SavedValue {
        self.choice_name(value)
            .map_or(SavedValue::Number(value), SavedValue::from)
    }

    /// The number the engine plays for a saved value.
    ///
    /// # Errors
    ///
    /// What is wrong with it, in words for a person: a name the list does not
    /// have, a number where a name belongs, or a name where a number does.
    pub fn read_saved(&self, saved: &SavedValue) -> Result<f32, String> {
        let choices = self.options.choices;
        match saved {
            SavedValue::Number(value) if choices.is_empty() => Ok(*value),
            SavedValue::Choice(name) if choices.is_empty() => {
                Err(format!("`{}` takes a number, not {name:?}", self.name))
            }
            SavedValue::Choice(name) => {
                let index = choices.iter().position(|choice| choice == name);
                index
                    .map(|index| self.min + index as f32)
                    .ok_or_else(|| format!("`{}` has no choice {name:?}: {}", self.name, offered(choices)))
            }
            SavedValue::Number(value) => Err(format!(
                "`{}` takes the name of a choice, not {value}: {}",
                self.name,
                offered(choices)
            )),
        }
    }
}

/// The choices, for a message: the first few of a long list.
fn offered(choices: &[&str]) -> String {
    const MOST: usize = 12;
    let names: Vec<String> = choices.iter().take(MOST).map(|choice| format!("{choice:?}")).collect();
    let more = match choices.len().saturating_sub(MOST) {
        0 => String::new(),
        rest => format!(", and {rest} more"),
    };
    format!("it is one of {}{more}", names.join(", "))
}

impl ModuleDescriptor {
    /// `value` of the parameter `name` as a patch file holds it. A name the
    /// module does not have gives the number, which loading then refuses.
    pub fn saved(&self, name: &str, value: f32) -> SavedValue {
        self.params
            .iter()
            .find(|spec| spec.name == name)
            .map_or(SavedValue::Number(value), |spec| spec.saved(value))
    }
}

impl Node {
    /// Parameter `name` as a patch file holds it, or `None` when the module
    /// has no such parameter. A transient parameter gives its default.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the name is data from a patch file (ADR-0080)"
    )]
    pub fn saved_param(&self, name: &str) -> Option<SavedValue> {
        if let Some(unknown) = &self.unknown {
            return unknown.params.get(name).cloned();
        }
        let index = self.parameter_index(name)?;
        let value = self.descriptor.saved_values(&self.params)[index];
        Some(self.descriptor.params[index].saved(value))
    }
}

#[cfg(test)]
mod tests;
