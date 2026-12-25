//! A module's reference, as its help shows it: the text of each port and
//! parameter, from the descriptor alone (help-pages.md, #451). The CLI's
//! generated pages and the app's help view both build from it, each with
//! its own layout, so the two never show different details.
//!
//! It also finds the example patch in a page's hand-written notes: the one
//! fenced block whose info string is `ron example` (help-pages.md, rule 8).

use super::format::list_text;
use super::{Channels, ModuleDescriptor, Polarity, PortSpec};

/// What help shows of a module's ports and parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    /// The inputs, in the descriptor's order.
    pub inputs: Vec<PortRef>,
    /// The outputs, in the descriptor's order.
    pub outputs: Vec<PortRef>,
    /// The parameters, in the descriptor's order, read at the module's
    /// defaults.
    pub params: Vec<ParamRef>,
}

/// One port, as help shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct PortRef {
    /// The port's name, as a patch file writes it.
    pub name: &'static str,
    /// The port's label. For an input that has a label for each mode, all
    /// of them: "Set, Toggle, or Data".
    pub label: String,
    /// What the port carries, in one sentence.
    pub description: &'static str,
    /// The signal type's name, such as `audio`.
    pub signal: &'static str,
    /// True when the port handles both sides of a stereo pair itself.
    pub stereo: bool,
    /// What an input reads with no cable, in words, such as `0`; also
    /// given for an output, which has no use for it.
    pub unconnected: String,
    /// Whether the port's values go below zero.
    pub polarity: Polarity,
    /// For a range that follows a choice (ADR-0095): the choice's label,
    /// and each choice's name with its polarity. Empty for a fixed range.
    pub polarity_by: Option<(&'static str, Vec<(&'static str, Polarity)>)>,
}

/// One parameter, as help shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamRef {
    /// The parameter's name, as a patch file writes it.
    pub name: &'static str,
    /// The parameter's label.
    pub label: &'static str,
    /// What the parameter does, in one sentence.
    pub description: &'static str,
    /// Its range in words, with its unit, whole-number and logarithmic
    /// marks, and choice names (`ParamSpec::range_text`), at the module's
    /// defaults.
    pub range: String,
    /// Its default in words, with its unit.
    pub default: String,
}

impl PortRef {
    /// The reference of port `p`.
    fn of(p: &PortSpec, d: &ModuleDescriptor) -> Self {
        let polarity_by = match p.range {
            crate::PortRange::PerChoice { param, spans } => d.param_index(param).map(|choice| {
                let spec = &d.params[choice];
                let each = spec
                    .options
                    .choices
                    .iter()
                    .zip(spans)
                    .map(|(&name, &(min, _))| {
                        (
                            name,
                            if min >= 0.0 {
                                Polarity::Unipolar
                            } else {
                                Polarity::Bipolar
                            },
                        )
                    })
                    .collect();
                (spec.label, each)
            }),
            _ => None,
        };
        Self {
            name: p.name,
            label: p.label.to_string(),
            description: p.description,
            signal: p.signal.name(),
            stereo: p.channels == Channels::Stereo,
            unconnected: p.default.text(),
            polarity: p.polarity(),
            polarity_by,
        }
    }

    /// The signal type, with `, stereo` when the port handles both sides.
    pub fn signal_text(&self) -> String {
        if self.stereo {
            format!("{}, stereo", self.signal)
        } else {
            self.signal.to_string()
        }
    }

    /// The polarity in words: `unipolar` or `bipolar`.
    /// For a range that follows a choice, each choice's polarity:
    /// `by Range: unipolar on "0 to 1", bipolar on "-1 to 1"`.
    pub fn polarity_text(&self) -> String {
        match &self.polarity_by {
            Some((label, each)) => {
                let each: Vec<String> = each
                    .iter()
                    .map(|(name, polarity)| format!("{} on \"{name}\"", polarity.text()))
                    .collect();
                format!("by {label}: {}", each.join(", "))
            }
            None => self.polarity.text().to_string(),
        }
    }
}

impl ModuleDescriptor {
    /// What help shows of this module's ports and parameters. A parameter's
    /// range is read at the module's defaults, so a value that reads in
    /// decibels by a choice reads with the default choice's span.
    pub fn reference(&self) -> Reference {
        Reference {
            inputs: self
                .inputs
                .iter()
                .enumerate()
                .map(|(input, p)| PortRef {
                    label: list_text(&self.input_labels(input)),
                    ..PortRef::of(p, self)
                })
                .collect(),
            outputs: self.outputs.iter().map(|p| PortRef::of(p, self)).collect(),
            params: (0..self.params.len())
                .filter_map(|index| {
                    let spec = self.spec_at(index, &[])?;
                    Some(ParamRef {
                        name: spec.name,
                        label: spec.label,
                        description: spec.description,
                        range: self.range_text_at_defaults(index).unwrap_or_default(),
                        default: spec.default_text(),
                    })
                })
                .collect(),
        }
    }
}

/// Why a page's notes have no example to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExampleError {
    /// A `ron` block with no `ron example` block: an example written
    /// without its marker.
    Unmarked,
    /// More than one `ron example` block.
    Two,
    /// A fenced block that never closes.
    Unclosed,
}

impl std::fmt::Display for ExampleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unmarked => "a ```ron block with no ```ron example block: mark the example (help-pages.md, rule 8)",
            Self::Two => "two ```ron example blocks: a page has at most one example (help-pages.md, rule 8)",
            Self::Unclosed => "a fenced code block that never closes",
        })
    }
}

impl std::error::Error for ExampleError {}

/// The example patch in a page's hand-written `notes`: the body of the one
/// fenced block whose info string is `ron example` (help-pages.md, rule 8).
/// `Ok(None)` when the notes have no RON block at all.
///
/// # Errors
///
/// [`ExampleError`] when a `ron` block has no marked example beside it,
/// when two blocks are marked, or when a fence never closes.
pub fn example_in(notes: &str) -> Result<Option<&str>, ExampleError> {
    let mut example = None;
    let mut plain_ron = false;
    // The open fence: its backtick count, whether it is the example, and
    // where its body starts.
    let mut open: Option<(usize, bool, bool, usize)> = None;
    let mut at = 0;
    for line in notes.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let text = line.trim_end_matches(['\n', '\r']);
        let ticks = text.chars().take_while(|&c| c == '`').count();
        match open {
            None if ticks >= 3 => {
                let mut words = text[ticks..].split_whitespace();
                let ron = words.next() == Some("ron");
                let marked = ron && words.next() == Some("example") && words.next().is_none();
                open = Some((ticks, ron, marked, at));
            }
            Some((fence, ron, marked, body)) if ticks >= fence && text.trim_end().len() == ticks => {
                if marked {
                    if example.is_some() {
                        return Err(ExampleError::Two);
                    }
                    example = Some(&notes[body..start]);
                } else if ron {
                    plain_ron = true;
                }
                open = None;
            }
            _ => {}
        }
    }
    if open.is_some() {
        return Err(ExampleError::Unclosed);
    }
    match example {
        None if plain_ron => Err(ExampleError::Unmarked),
        example => Ok(example),
    }
}

#[cfg(test)]
mod tests;
