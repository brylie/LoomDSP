//! A new narrower range for an exposed item, from the Low and High rows
//! (panels.md, Edit, Low and High).

use super::inspect::Row;
use crate::App;
use crate::param::{format, format_exact, range_end};
use kudelma_core::{KudelmaError, NotANumber, ParamRange, ParamSpec};
use kudelma_patch::data::name::shown;
use kudelma_patch::{ItemRange, RangeChange, RangeRefusal};

/// What the Low and High rows show of an item.
pub(super) struct WidgetRange {
    item: ItemRange,
    spec: ParamSpec,
    /// Low's text. Empty where it is the end an empty field stands for.
    pub(super) low: String,
    /// High's text, as Low's is.
    pub(super) high: String,
    /// What an empty Low stands for.
    pub(super) low_hint: String,
    /// What an empty High stands for.
    pub(super) high_hint: String,
}

impl WidgetRange {
    /// What the rows show of `item`, whose parameter is `spec`.
    fn new(item: ItemRange, spec: ParamSpec) -> Self {
        let (low, high) = item.ends;
        let text = |value: f32, empty: f32| {
            if value == empty {
                String::new()
            } else {
                field_text(&spec, value)
            }
        };
        Self {
            low: text(item.span().0, low),
            high: text(item.span().1, high),
            low_hint: field_text(&spec, low),
            high_hint: field_text(&spec, high),
            item,
            spec,
        }
    }

    /// What a screen reader hears of the fields of the item `name`.
    pub(super) fn about(&self, name: &str) -> String {
        let span = span_text(&self.spec, self.item.span());
        format!("{}'s range is {span} here. Empty means that end.", shown(name))
    }

    /// The value that `text` in a field means, where the field shows `has`
    /// for `value`. A text left as it was shown is the value itself, since
    /// the text can be rounded. `None` for an empty one.
    fn read(&self, text: &str, has: &str, value: f32) -> Result<Option<f32>, NotANumber> {
        match text.trim() {
            "" => Ok(None),
            text if text == has => Ok(Some(value)),
            text => self.spec.read_value_text(text).map(|value| Some(value + 0.0)),
        }
    }
}

/// `value` in a field: as a control shows it, or with more digits where that
/// is another value.
fn field_text(spec: &ParamSpec, value: f32) -> String {
    let text = format(spec, value);
    if spec.read_value_text(&text) == Ok(value) {
        text
    } else {
        format_exact(spec, value)
    }
}

/// `low` to `high`, in words.
fn span_text(spec: &ParamSpec, (low, high): (f32, f32)) -> String {
    format!("{} to {}", range_end(spec, low), range_end(spec, high))
}

/// Why the texts of Low and High are not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RangeError {
    /// Low's text is no value.
    Low,
    /// High's is none.
    High,
    /// Neither is one.
    Both,
    /// The range is refused.
    Refused(RangeRefusal),
    /// The engine's queue has no room for all of it.
    Busy,
    /// The engine or the hierarchy refused a part of it, with the words the
    /// status line shows.
    Failed(String),
}

impl From<RangeRefusal> for RangeError {
    fn from(why: RangeRefusal) -> Self {
        Self::Refused(why)
    }
}

impl RangeError {
    /// The fields to put right, the first one first.
    pub(super) fn rows(&self) -> &'static [Row] {
        match self {
            Self::Low => &[Row::Low],
            Self::High => &[Row::High],
            Self::Both | Self::Refused(_) | Self::Busy | Self::Failed(_) => &[Row::Low, Row::High],
        }
    }

    /// The reason as a sentence.
    pub(super) fn sentence(&self) -> String {
        let text = self.to_string();
        if text.ends_with('.') { text } else { format!("{text}.") }
    }
}

impl std::fmt::Display for RangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Low => "Low: type a number",
            Self::High => "High: type a number",
            Self::Both => "Low and High: type a number",
            Self::Refused(why) => return why.fmt(f),
            Self::Busy => return write!(f, "Cannot change the range: {}", crate::undo::BUSY),
            Self::Failed(why) => why,
        })
    }
}

impl App {
    /// What Low and High show of the item `name` on the panel shown, where
    /// it has a range.
    pub(super) fn widget_range(&self, name: &str) -> Option<WidgetRange> {
        let session = &self.session;
        let graph = session.controller.graph();
        let item = session.hierarchy.item_range(graph, &session.level, name)?;
        // The full range, with a span in dB that follows another value
        // resolved from the module's values; not `Node::spec`, which
        // narrows to the control range.
        let node = graph.node(item.module)?;
        let spec = node.descriptor.spec_at(item.index, &node.params)?;
        Some(WidgetRange::new(item, spec))
    }

    /// What the line says of the range that the item `name` keeps.
    pub(super) fn range_stays(&self, name: &str) -> String {
        match self.widget_range(name) {
            Some(range) if range.item.range.is_some() => {
                format!("The range stays {}.", span_text(&range.spec, range.item.span()))
            }
            _ => "The full range stays.".to_string(),
        }
    }

    /// Gives the item `name` the range that is typed, as one step of Undo.
    /// An end that is not typed in (`None`) is what its field shows now.
    pub(super) fn take_range(&mut self, name: &str, low: Option<&str>, high: Option<&str>) -> Result<(), RangeError> {
        let range = self
            .widget_range(name)
            .ok_or(RangeError::Refused(RangeRefusal::NoRange))?;
        let span = range.item.span();
        let (low, high) = (low.unwrap_or(&range.low), high.unwrap_or(&range.high));
        let (low, high) = match (
            range.read(low, &range.low, span.0),
            range.read(high, &range.high, span.1),
        ) {
            (Ok(low), Ok(high)) => (low, high),
            (Err(_), Ok(_)) => return Err(RangeError::Low),
            (Ok(_), Err(_)) => return Err(RangeError::High),
            (Err(_), Err(_)) => return Err(RangeError::Both),
        };
        self.set_widget_range(name, &range.spec, low, high)
    }

    /// Gives the item `name` the range `low` to `high`, as one step of Undo
    /// with the value it moves, the control range it selects, and the outer
    /// range it clears. The same range makes no step.
    fn set_widget_range(
        &mut self,
        name: &str,
        spec: &ParamSpec,
        low: Option<f32>,
        high: Option<f32>,
    ) -> Result<(), RangeError> {
        self.close_slider_gesture();
        // The value that plays, where a MIDI control moved it just now.
        self.sync_midi_values();
        let session = &self.session;
        let (graph, level) = (session.controller.graph(), session.level.clone());
        let mut tried = session.hierarchy.clone();
        let change = tried.set_exposed_range(graph, &level, name, low, high)?;
        let value = |app: &Self| {
            let node = app.session.controller.graph().node(change.item.module);
            node.and_then(|node| node.params.get(change.item.index).copied())
        };
        let before = value(self);
        let mut words = None;
        if change.changed {
            if self.session.retry_commit.is_some()
                || self.commands_for(&change) > self.session.controller.free_commands()
            {
                return Err(RangeError::Busy);
            }
            // What came before, such as an undo, says nothing here.
            let _ = tried.take_panel_notes();
            self.session.step_name = Some(format!("change range of {}", shown(name)));
            // Why it failed, as the status line says it.
            let mut failed = None;
            words = self.words_of(|app| {
                app.edit(|app| {
                    let was = match app.hold_range(&change) {
                        Ok(was) => was,
                        Err(e) => {
                            let refusal = format!("Cannot change the range: {e}");
                            app.alerts.warn(refusal.clone());
                            failed = Some(refusal);
                            return;
                        }
                    };
                    let changed = app.try_change_hierarchy("change the range", |hierarchy, _| {
                        *hierarchy = tried;
                        Ok(())
                    });
                    if let Err(refusal) = changed {
                        if let Some(was) = was {
                            app.give_back_range(&change, was, before);
                        }
                        failed = Some(refusal);
                        return;
                    }
                    app.commit();
                    let graph = app.session.controller.graph();
                    if let Some(value) = app.session.hierarchy.value_to_set(graph, &level, name) {
                        app.set_param(change.item.module.0, change.item.index, value);
                        app.refresh_values();
                    }
                });
            });
            self.session.step_name = None;
            if let Some(refusal) = failed {
                return Err(RangeError::Failed(refusal));
            }
        }
        let moved = value(self).filter(|now| Some(*now) != before);
        let mut said = match change.item.range {
            Some(range) => vec![format!("{}: {}.", shown(name), span_text(spec, range))],
            None => vec![format!("{}: the full range.", shown(name))],
        };
        let ends = [
            (change.low_moved, "Low", change.item.ends.0),
            (change.high_moved, "High", change.item.ends.1),
        ];
        let ends = ends.into_iter().filter(|(moved, ..)| *moved);
        said.extend(ends.map(|(_, end, to)| format!("{end} moved to {}.", format(spec, to))));
        said.extend(moved.map(|value| format!("The value moved to {}.", format(spec, value))));
        said.extend(change.cleared.iter().map(|cleared| cleared.sentence(Some(name))));
        self.say_with(&said.join(" "), words);
        Ok(())
    }

    /// The most commands a new range sends: the value in every stack copy, by
    /// the control range or the sync and once more at the end, and the commit.
    fn commands_for(&self, change: &RangeChange) -> usize {
        let copies = self.session.hierarchy.copies_of(change.item.module).len();
        2 * (1 + copies) + 1
    }

    /// Selects the control range that holds a new range, and gives back the
    /// one there was. `None` where the one selected holds it.
    pub(super) fn hold_range(&mut self, change: &RangeChange) -> Result<Option<ParamRange>, KudelmaError> {
        let (module, index) = (change.item.module, change.item.index);
        let Some(control) = change.control else {
            return Ok(None);
        };
        let node = self.session.controller.graph().node(module);
        let was = node.and_then(|node| node.range(index));
        let partner = node.and_then(|node| node.descriptor.range_partner(index));
        self.session.controller.set_range(module, index, control)?;
        for index in [Some(index), partner].into_iter().flatten() {
            self.session.edits.touch(module.0, index);
        }
        Ok(was)
    }

    /// Selects the control range `was` again, with the value there was, after
    /// a refused change, also in the stack copies, which a sync that was
    /// refused half way can have left with the new ones.
    pub(super) fn give_back_range(&mut self, change: &RangeChange, was: ParamRange, value: Option<f32>) {
        let (module, index) = (change.item.module, change.item.index);
        let controller = &mut self.session.controller;
        let back = controller.set_range(module, index, was).and_then(|()| {
            let value = value.map(|value| controller.set_param(module, index, value));
            value.transpose().map(|_| ())
        });
        if let Err(e) = back {
            self.alerts.warn(e.to_string());
        }
        if let Ok(renamed) = self.session.hierarchy.sync(&mut self.session.controller) {
            self.assignments_renumbered(&renamed);
        }
    }
}
