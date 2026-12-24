//! What each part of a panel does when it is acted on, by its UI ID: plain
//! data built from the same model the panel's view draws from. The
//! inspector and the matrix build their parts this way, so a click the
//! runtime reports, a screen reader's SetValue on a slider, and the
//! Outline's way into the inspector all send the messages a pointer or the
//! keys would (`docs/design/ui-layer.md`, section 7, rules 6 and 30).
//!
//! A part says nothing of what it is or shows: the panel's elements give
//! that to the runtime, which builds the accessibility tree. A part's UI
//! ID is the one its element has.

use crate::Message;
use kudelma_core::ParamSpec;
use kudelma_ui_core::UiId;

/// What a screen reader's SetValue with a number sets.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SetNumber {
    /// A module's parameter, in its own range.
    Param {
        /// The module.
        module: u32,
        /// The parameter's index on it.
        index: usize,
        /// The parameter as its control maps it, boxed because it is far
        /// larger than the other variants.
        spec: Box<ParamSpec>,
    },
    /// A modulation assignment's depth, in percent from -100 to 100, as
    /// the panel says it.
    Depth(kudelma_core::AssignmentId),
    /// The spread of one exposed item of a stack, in percent from 0 to 100.
    Spread {
        /// The sub-patch tile.
        tile: u32,
        /// The exposed item's name.
        name: String,
    },
}

impl SetNumber {
    /// The messages that set the number to `value`, kept within range. A
    /// value that is not a number sets nothing.
    pub(crate) fn messages(&self, value: f64) -> Vec<Message> {
        if value.is_nan() {
            return Vec::new();
        }
        let value = value as f32;
        vec![match self {
            // The value itself, not its place on the slider, which rounds.
            Self::Param { module, index, spec } => Message::Inspector(crate::inspector::Message::ParamValue {
                module: *module,
                index: *index,
                value: spec.clamp(value),
            }),
            Self::Depth(id) => Message::Modulation(crate::modulation::Message::Depth {
                id: *id,
                depth: (value / 100.0).clamp(-1.0, 1.0),
            }),
            // The slider says the spread in percent, as the panel does.
            Self::Spread { tile, name } => Message::Mode(crate::modes::Message::SetSpread {
                tile: *tile,
                name: name.clone(),
                amount: (value / 100.0).clamp(0.0, 1.0),
            }),
        }]
    }
}

/// What a screen reader's SetValue with text sets: what typing the text
/// and pressing Enter would.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SetText {
    /// A parameter's value field.
    Value {
        /// The module.
        module: u32,
        /// The parameter's index on it.
        index: usize,
    },
    /// A modulation card's depth, in percent.
    Depth(kudelma_core::AssignmentId),
    /// The low end of a MIDI mapping's range, beside its high end.
    MidiLow {
        /// The module.
        module: u32,
        /// The parameter's index on it.
        index: usize,
        /// The high end, as the field shows it.
        high: String,
    },
    /// The high end of a MIDI mapping's range, beside its low end.
    MidiHigh {
        /// The module.
        module: u32,
        /// The parameter's index on it.
        index: usize,
        /// The low end, as the field shows it.
        low: String,
    },
    /// A sub-patch's name.
    SubPatchName(u32),
    /// The label of a module this version does not have.
    UnknownLabel(u32),
    /// The text of a text slot (module-data.md, Text).
    Text {
        /// The module.
        module: u32,
        /// The slot's index on it.
        index: usize,
    },
    /// A new tag for the patch.
    Tag,
    /// A field of one of the patch's credits, by the credit's key.
    Credit(u32, crate::patch_info::credits::Field),
    /// The text of a row of the panel's item that is selected in Edit.
    PanelText(kudelma_patch::arrange::PanelPart, crate::pane::edit::inspect::Row),
}

impl SetText {
    /// The messages that type `text` and press Enter.
    pub(crate) fn messages(&self, text: &str) -> Vec<Message> {
        use crate::inspector::Message as Inspector;
        use crate::learn::Message as Learn;
        let text = text.to_string();
        match self {
            Self::Value { module, index } => vec![
                Message::Inspector(Inspector::ValueText {
                    module: *module,
                    index: *index,
                    text,
                }),
                Message::Inspector(Inspector::ValueSubmit {
                    module: *module,
                    index: *index,
                }),
            ],
            Self::Depth(id) => vec![
                Message::Inspector(Inspector::DepthText { id: *id, text }),
                Message::Inspector(Inspector::DepthSubmit { id: *id }),
            ],
            Self::MidiLow { module, index, high } => vec![
                Message::Learn(Learn::MidiRangeText {
                    module: *module,
                    index: *index,
                    low: text,
                    high: high.clone(),
                }),
                Message::Learn(Learn::MidiRangeSubmit {
                    module: *module,
                    index: *index,
                }),
            ],
            Self::MidiHigh { module, index, low } => vec![
                Message::Learn(Learn::MidiRangeText {
                    module: *module,
                    index: *index,
                    low: low.clone(),
                    high: text,
                }),
                Message::Learn(Learn::MidiRangeSubmit {
                    module: *module,
                    index: *index,
                }),
            ],
            Self::SubPatchName(module) => vec![
                Message::Inspector(Inspector::SubPatchNameDraft {
                    module: *module,
                    value: text,
                }),
                Message::Inspector(Inspector::SubPatchNameApply { module: *module }),
            ],
            Self::UnknownLabel(module) => vec![
                Message::Inspector(Inspector::UnknownLabelDraft {
                    module: *module,
                    value: text,
                }),
                Message::Inspector(Inspector::UnknownLabelApply { module: *module }),
            ],
            Self::Text { module, index } => vec![
                Message::Inspector(Inspector::TextDraft {
                    module: *module,
                    index: *index,
                    value: text,
                }),
                Message::Inspector(Inspector::TextApply {
                    module: *module,
                    index: *index,
                }),
            ],
            Self::PanelText(part, row) => {
                use crate::pane::edit::{Message as Edit, inspect::Field};
                let part = part.clone();
                vec![Message::PanelEdit(Edit::Field(*row, Field::Set { part, text }))]
            }
            Self::Credit(key, field) => vec![
                Message::PatchInfo(crate::patch_info::Message::CreditText(*key, *field, text)),
                Message::PatchInfo(crate::patch_info::Message::CreditSubmit(*key)),
            ],
            Self::Tag => vec![
                Message::PatchInfo(crate::patch_info::Message::TagDraft(text)),
                Message::PatchInfo(crate::patch_info::Message::TagSubmit),
            ],
        }
    }
}

/// One part of a panel, and what each action on it sends.
#[derive(Debug, Clone)]
pub(crate) struct Item {
    /// Its UI ID: the same one its element in the window has.
    pub id: UiId,
    /// What ShowContextMenu sends: the part's menu, opened as a key would.
    pub menu: Option<Message>,
    /// False while it can do nothing.
    pub enabled: bool,
    /// What a Click sends.
    pub click: Option<Message>,
    /// What Increment sends, and what Decrement sends. `None` where the
    /// part is already at that end.
    pub step: (Option<Message>, Option<Message>),
    /// What a SetValue with a number sets.
    pub set_number: Option<SetNumber>,
    /// What a SetValue with text sets.
    pub set_text: Option<SetText>,
    /// For a field, the part that takes keyboard focus: a focus effect
    /// names it (section 7, rule 22).
    pub focus: Option<UiId>,
    /// True when its SetValue, Increment, and Decrement join the screen
    /// reader's undo group, as a slider's do (section 7, rule 6).
    pub groups: bool,
    /// What it holds.
    pub children: Vec<Item>,
}

impl Item {
    /// A part that does nothing yet.
    pub(crate) fn new(id: UiId) -> Self {
        Self {
            id,
            menu: None,
            enabled: true,
            click: None,
            step: (None, None),
            set_number: None,
            set_text: None,
            focus: None,
            groups: false,
            children: Vec::new(),
        }
    }

    /// A group holding `children`.
    pub(crate) fn group(id: UiId, children: Vec<Item>) -> Self {
        Self {
            children,
            ..Self::new(id)
        }
    }

    /// A button that sends `click` when it is enabled.
    pub(crate) fn button(id: UiId, click: Option<Message>) -> Self {
        Self {
            enabled: click.is_some(),
            click,
            ..Self::new(id)
        }
    }

    /// Every part in this one and below it, this one first.
    pub(crate) fn walk(&self) -> Vec<&Item> {
        let mut all = vec![self];
        for child in &self.children {
            all.extend(child.walk());
        }
        all
    }
}

/// The item among `items`, at any depth, whose UI ID is `id`.
pub(crate) fn find<'a>(items: &'a [Item], id: &UiId) -> Option<&'a Item> {
    items.iter().flat_map(Item::walk).find(|item| item.id == *id)
}

/// The messages for a screen reader's `action` on `item`, with its data,
/// or none when the item does not do that, or not now.
pub(crate) fn messages(item: &Item, action: accesskit::Action, data: Option<&accesskit::ActionData>) -> Vec<Message> {
    use accesskit::{Action, ActionData};
    if !item.enabled {
        return Vec::new();
    }
    match (action, data) {
        (Action::Click, _) => item.click.clone().into_iter().collect(),
        (Action::ShowContextMenu, _) => item.menu.clone().into_iter().collect(),
        (Action::Increment, _) => item.step.0.clone().into_iter().collect(),
        (Action::Decrement, _) => item.step.1.clone().into_iter().collect(),
        (Action::SetValue, Some(ActionData::NumericValue(value))) => item
            .set_number
            .as_ref()
            .map(|set| set.messages(*value))
            .unwrap_or_default(),
        (Action::SetValue, Some(ActionData::Value(text))) => {
            item.set_text.as_ref().map(|set| set.messages(text)).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
