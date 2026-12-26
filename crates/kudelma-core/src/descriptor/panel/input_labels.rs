//! The check of an input's labels that follow a choice
//! (port-and-parameter-text.md).

use super::{ModuleDescriptor, ParamSpec};

impl ModuleDescriptor {
    /// Checks the labels that parameter `param` gives its inputs: each names
    /// an input that has no other such labels, with one label that is not
    /// empty for each choice, and the default choice's is the input's own.
    pub(super) fn check_input_labels(&self, param: &ParamSpec) -> Result<(), String> {
        for of in param.options.input_labels {
            let problem = |text: &str| {
                Err(format!(
                    "parameter `{}`: labels of input `{}`: {text}",
                    param.name, of.input
                ))
            };
            let Some(input) = self.input_index(of.input) else {
                return problem("no such input");
            };
            if param.options.choices.is_empty() {
                return problem("needs a parameter with choice names");
            }
            if param.options.choices.len() != of.labels.len() {
                return problem("needs one label for each choice name");
            }
            if of.labels.iter().any(|label| label.trim().is_empty()) {
                return problem("a label is empty");
            }
            if self.input_label(input, &[]) != self.inputs[input].label {
                return problem("the default choice's label is not the input's own");
            }
            let given = self.params.iter().flat_map(|p| p.options.input_labels);
            if given.filter(|other| other.input == of.input).count() > 1 {
                return problem("the input has its labels already");
            }
        }
        Ok(())
    }
}
