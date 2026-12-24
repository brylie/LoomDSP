//! What Edit does to the panel, each as one step of Undo, and what is said of
//! it (panels.md, Moving and resizing; What is said).
//!
//! A command is one change. A drag and a held arrow are many changes and one
//! step, so they are open until they end ([`Open`]). Any other change of the
//! patch ends them first (`App::close_slider_gesture`). Quick presses of an
//! arrow are one step too, as on the canvas (`docs/design/undo.md`): the step
//! stays open for a while after the key comes up.

use super::Stop;
use crate::App;
use crate::alerts::Severity;
use crate::edits::ARROW_GROUP;
use crate::outline::count;
use kudelma_canvas::EditGrab;
use kudelma_patch::DesignedPanel;
use kudelma_patch::arrange::{Arranged, Arranging, Change, ChangeNote, PanelPart, Refusal, Way};
use std::time::Instant;

/// A change that is open: a drag, or an arrow key that is down.
#[derive(Debug)]
pub(super) struct Open {
    /// What holds it.
    hold: Hold,
    /// The items it acts on.
    parts: Vec<PanelPart>,
    /// What the patch held as it began.
    before: Option<DesignedPanel>,
    /// What was done so far, for what is said at the end.
    done: Option<Done>,
    /// Why the last part of it was refused.
    refused: Option<String>,
    /// The panel as the arrow key went down, while one is held.
    began: Option<Box<Arranging>>,
    /// The frame that took widgets in while it was held.
    took: Option<kudelma_patch::MarkKey>,
}

/// What holds a change open.
#[derive(Debug)]
enum Hold {
    /// The pointer.
    Drag {
        /// What it moves.
        what: What,
        /// The panel at the start, which every part of the drag starts from.
        start: Box<Arranging>,
        /// How wide the pane was.
        width: f32,
    },
    /// An arrow key.
    Key {
        /// The last one pressed.
        arrow: Arrow,
        /// When the step ends by itself, once the key is up.
        due: Option<Instant>,
    },
}

/// An arrow key, and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Arrow {
    /// Its way.
    pub(super) way: Way,
    /// What it changes.
    pub(super) what: What,
    /// By how many units.
    pub(super) by: i64,
}

/// What a change changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum What {
    /// Where the selection is.
    Place,
    /// How large the selected item is.
    Size,
    /// How large the panel is.
    Panel,
}

/// What a change did, as it is said after what it changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Done {
    /// A derived panel is a designed one now.
    by_hand: bool,
    /// How many controls moved to fit.
    moved: usize,
    /// How many controls have no room.
    no_room: usize,
    /// What a frame took in, or what moved down for its title.
    note: Option<String>,
}

impl Done {
    /// What `arranged` did to the panel of `arranging`.
    fn of(arranging: &Arranging, arranged: &Arranged) -> Option<Self> {
        if arranged.panel() == arranging.panel() {
            return None;
        }
        let note = arranged.note.as_ref().map(|note| match note {
            ChangeNote::TookIn(key, more) => {
                let frame = arranged.panel().frames.iter().find(|frame| frame.key == *key);
                let title = frame.and_then(|frame| frame.title.as_deref()).unwrap_or("Frame");
                let word = if *more == 1 { "control" } else { "controls" };
                format!("{title}: {more} more {word}")
            }
            ChangeNote::MovedDown(moved) => format!("Moved {} down for the title", count(*moved, "control")),
        });
        Some(Self {
            by_hand: arranging.was_derived(),
            moved: arranged.moved.len(),
            no_room: arranged.no_room.len(),
            note,
        })
    }

    /// What a drop that exposes `dropped` did: [`Done::of`], where a derived
    /// panel is a designed one now even where nothing else moved, and the
    /// dropped items are not counted as moved to fit (panels.md, Expose by
    /// drag, One step of Undo).
    pub(super) fn of_drop(arranging: &Arranging, arranged: &Arranged, dropped: &[String]) -> Self {
        let mut done = Self::of(arranging, arranged).unwrap_or_default();
        done.by_hand = arranging.was_derived();
        let dropped = |name: &&String| dropped.contains(name);
        done.moved = arranged.moved.iter().filter(|name| !dropped(name)).count();
        done
    }

    /// This, and then `more`.
    fn and(self, more: Self) -> Self {
        Self {
            by_hand: self.by_hand || more.by_hand,
            moved: self.moved + more.moved,
            no_room: self.no_room + more.no_room,
            note: more.note.or(self.note),
        }
    }

    /// `text`, and what else there is to say.
    pub(super) fn said(&self, text: &str) -> String {
        let fit = (self.moved > 0).then(|| format!("{} moved to fit.", count(self.moved, "control")));
        let room = (self.no_room > 0).then(|| {
            let kept = if self.no_room == 1 { "It is" } else { "They are" };
            format!(
                "No room for {}. {kept} kept but not shown.",
                count(self.no_room, "control")
            )
        });
        let by_hand = self.by_hand.then(|| "Panel is now arranged by hand.".to_string());
        let parts = [self.note.clone(), by_hand, fit, room];
        parts
            .into_iter()
            .flatten()
            .fold(text.to_string(), |said, part| joined(&said, &part))
    }
}

/// `more` after `said`, as sentences.
pub(super) fn joined(said: &str, more: &str) -> String {
    let dot = if said.is_empty() || said.ends_with('.') {
        ""
    } else {
        "."
    };
    let space = if said.is_empty() { "" } else { " " };
    format!("{said}{dot}{space}{more}")
}

impl Open {
    /// What it changes.
    fn what(&self) -> What {
        match &self.hold {
            Hold::Drag { what, .. } => *what,
            Hold::Key { arrow, .. } => arrow.what,
        }
    }

    /// The width the pane keeps while it is open.
    pub(super) fn pane_width(&self) -> Option<f32> {
        match self.hold {
            Hold::Drag { width, .. } => Some(width),
            Hold::Key { .. } => None,
        }
    }

    /// When the step ends by itself: after its arrow key came up.
    pub(super) fn due(&self) -> Option<Instant> {
        match self.hold {
            Hold::Key { due, .. } => due,
            Hold::Drag { .. } => None,
        }
    }

    /// True when a press of `arrow` for `parts` belongs to the step.
    fn takes(&self, arrow: Arrow, parts: &[PanelPart], now: Instant) -> bool {
        match &self.hold {
            Hold::Key { arrow: last, due } => {
                last.what == arrow.what && self.parts == parts && due.is_none_or(|due| now < due)
            }
            Hold::Drag { .. } => false,
        }
    }
}

impl App {
    /// The panel shown, to be changed.
    pub(super) fn arranging(&self) -> Option<Arranging> {
        let session = &self.session;
        (session.hierarchy).arranging(session.controller.graph(), &session.level)
    }

    /// Gives the level shown `panel`.
    fn put_panel(&mut self, panel: Option<DesignedPanel>) {
        let level = self.session.level.clone();
        if self.session.hierarchy.set_panel(&level, panel) {
            self.refresh();
        }
    }

    /// Runs `change`, which other words of the app can follow in the status
    /// line, and gives those words back.
    pub(crate) fn words_of(&mut self, change: impl FnOnce(&mut Self)) -> Option<(String, Severity)> {
        let before = self.alerts.status().to_string();
        change(self);
        let after = self.alerts.status();
        (after != before && !after.is_empty() && after != self.loops_text())
            .then(|| (after.to_string(), self.alerts.severity()))
    }

    /// Says `text`, and then the `words` that came of the same change, as one
    /// message.
    pub(crate) fn say_with(&mut self, text: &str, words: Option<(String, Severity)>) {
        match words {
            Some((words, severity)) if severity >= Severity::Warning => self.alerts.warn(joined(text, &words)),
            Some((words, _)) => self.alerts.announce(joined(text, &words)),
            None => self.alerts.announce(text),
        }
    }

    /// Changes the panel as one step of Undo named `name`, and then says
    /// `text` of it. `None`, with a warning, when it is refused.
    pub(super) fn change_panel(
        &mut self,
        name: String,
        parts: &[PanelPart],
        change: &Change,
        text: impl FnOnce(&Self, &Arranged) -> String,
    ) -> Option<Arranged> {
        self.try_change_panel(name, parts, change, text)
            .unwrap_or_else(|refusal| {
                self.alerts.warn(refusal.to_string());
                None
            })
    }

    /// [`App::change_panel`], which gives the refusal back. `None` where
    /// there is no panel.
    pub(super) fn try_change_panel(
        &mut self,
        name: String,
        parts: &[PanelPart],
        change: &Change,
        text: impl FnOnce(&Self, &Arranged) -> String,
    ) -> Result<Option<Arranged>, Refusal> {
        self.close_slider_gesture();
        let Some(arranging) = self.arranging() else {
            return Ok(None);
        };
        let arranged = arranging.change(parts, change)?;
        let done = Done::of(&arranging, &arranged);
        let panel = arranging.to_save(&arranged);
        self.session.step_name = Some(name);
        let words = self.words_of(|app| app.edit(|app| app.put_panel(panel)));
        // Nothing is left for another step.
        self.session.step_name = None;
        let text = text(self, &arranged);
        let text = done.map_or_else(|| text.clone(), |done| done.said(&text));
        if !text.is_empty() {
            self.say_with(&text, words);
        }
        Ok(Some(arranged))
    }

    /// Takes the panel's design away, so that it is derived again.
    pub(super) fn reset_panel(&mut self) {
        self.close_slider_gesture();
        self.session.step_name = Some("reset panel layout".to_string());
        let words = self.words_of(|app| app.edit(|app| app.put_panel(None)));
        self.session.step_name = None;
        self.say_with("Panel is automatic again.", words);
    }

    /// Opens a step of Undo that ends with [`App::end_panel_change`].
    fn open_change(&mut self, open: Open) {
        self.close_slider_gesture();
        self.session.edits.start_gesture();
        self.begin_edit();
        self.session.pane.edit.open = Some(open);
    }

    /// One press of `arrow`, or a repeat of it while it is held. One key
    /// that is held is one step of Undo, and so are quick presses.
    pub(super) fn arrow_change(&mut self, arrow: Arrow) {
        let now = self.clock.now();
        let parts = self.selected_parts();
        let hold = Hold::Key { arrow, due: None };
        let open = self.session.pane.edit.open.as_mut();
        if let Some(open) = open.filter(|open| open.takes(arrow, &parts, now)) {
            open.hold = hold;
            // The press before may have looked for a tile to unlink.
            self.begin_edit();
        } else {
            let before = self.saved_panel();
            self.open_change(Open {
                hold,
                parts,
                before,
                done: None,
                refused: None,
                began: None,
                took: None,
            });
        }
        let change = match arrow.what {
            What::Place => Change::Step(arrow.way, arrow.by),
            What::Size => Change::Grow(arrow.way),
            What::Panel => Change::GrowPanel(arrow.way),
        };
        let Some(arranging) = self.arranging() else { return };
        let Some(open) = &mut self.session.pane.edit.open else {
            return;
        };
        match arranging.change(&open.parts, &change) {
            Ok(mut arranged) => {
                open.refused = None;
                // What a frame took in is counted from where the key went
                // down, as a repeat can take in more or let go again.
                let began = open.began.get_or_insert_with(|| Box::new(arranging.clone()));
                if let Some(ChangeNote::TookIn(key, _)) = arranged.note {
                    open.took = Some(key);
                }
                if let Some(key) = open.took {
                    let more = began.took_in(arranged.panel(), key);
                    arranged.note = (more > 0).then_some(ChangeNote::TookIn(key, more));
                }
                if let Some(more) = Done::of(&arranging, &arranged) {
                    let note = open.took.map(|_| more.note.clone());
                    let mut done = open.done.take().unwrap_or_default().and(more);
                    if let Some(note) = note {
                        done.note = note;
                    }
                    open.done = Some(done);
                    self.put_panel(arranging.to_save(&arranged));
                }
            }
            Err(refusal) => {
                let refusal = refusal.to_string();
                open.refused = Some(refusal.clone());
                self.alerts.warn(refusal);
            }
        }
    }

    /// Starts a drag of `grab`. An item that is not selected is, alone.
    pub(super) fn start_drag(&mut self, grab: &EditGrab) {
        let (what, id) = match grab {
            EditGrab::Item(id) => (What::Place, Some(id)),
            EditGrab::Grip(id) => (What::Size, Some(id)),
            EditGrab::Panel => (What::Panel, None),
        };
        if let Some(id) = id {
            let Some(Stop::Item(part)) = self.session.pane.edit_stop_of(id) else {
                return;
            };
            if self.session.pane.edit.selected.contains(&part) {
                self.session.pane.edit.focus = Some(Stop::Item(part));
            } else {
                self.select_alone(part);
            }
        } else {
            self.session.pane.edit.focus = Some(Stop::Size);
        }
        let Some(start) = self.arranging() else { return };
        let parts = self.selected_parts();
        let before = self.saved_panel();
        let width = self.pane_width();
        self.open_change(Open {
            hold: Hold::Drag {
                what,
                start: Box::new(start),
                width,
            },
            parts,
            before,
            done: None,
            refused: None,
            began: None,
            took: None,
        });
    }

    /// The drag is at `to`, in grid units from its start. The panel is worked
    /// out from the start again, so the path of the pointer does not matter.
    pub(super) fn drag_to(&mut self, to: (i64, i64)) {
        let Some(open) = &mut self.session.pane.edit.open else {
            return;
        };
        let Hold::Drag { what, start, .. } = &open.hold else {
            return;
        };
        let change = match what {
            What::Place => Change::Drag(to),
            What::Size => Change::Resize(to),
            What::Panel => Change::ResizePanel(to),
        };
        let panel = match start.change(&open.parts, &change) {
            Ok(arranged) => {
                open.refused = None;
                open.done = Done::of(start, &arranged);
                start.to_save(&arranged)
            }
            Err(refusal) => {
                open.refused = Some(refusal.to_string());
                open.done = None;
                open.before.clone()
            }
        };
        self.put_panel(panel);
    }

    /// Takes the drag back: Escape.
    pub(super) fn cancel_drag(&mut self) {
        let is_drag = |open: &Open| matches!(open.hold, Hold::Drag { .. });
        let Some(open) = self.session.pane.edit.open.take_if(|open| is_drag(open)) else {
            return;
        };
        self.put_panel(open.before);
        self.end_gesture();
    }

    /// Ends a drag, as its button came up. A held arrow that took its place
    /// goes on.
    pub(super) fn end_drag(&mut self) {
        let open = self.session.pane.edit.open.as_ref();
        if open.is_some_and(|open| matches!(open.hold, Hold::Drag { .. })) {
            self.end_panel_change();
        }
    }

    /// The panel as the patch holds it: `None` for one that is derived.
    fn saved_panel(&self) -> Option<DesignedPanel> {
        self.session.hierarchy.panel_at(&self.session.level).cloned()
    }

    /// Ends the drag or the held arrow, as its one step of Undo, and says
    /// where that left the items.
    pub(crate) fn end_panel_change(&mut self) {
        let Some(open) = self.session.pane.edit.open.take() else {
            return;
        };
        let what = open.what();
        let verb = match what {
            What::Place => "move",
            What::Size | What::Panel => "resize",
        };
        let called = match what {
            What::Panel => "panel".to_string(),
            _ => self.parts_called(&open.parts),
        };
        self.session.step_name = Some(format!("{verb} {called}"));
        let words = self.words_of(Self::end_gesture);
        self.session.step_name = None;
        self.say_change(open, words);
    }

    /// Says what `open` did so far, with the `words` that came of it.
    fn say_change(&mut self, open: Open, words: Option<(String, Severity)>) {
        let (what, dragged) = (open.what(), matches!(open.hold, Hold::Drag { .. }));
        let text = open.done.map(|done| {
            let text = match what {
                What::Place => self.place_text(&open.parts),
                What::Size => self.size_text(&open.parts),
                What::Panel => self.panel_size_text(),
            };
            done.said(&text)
        });
        match (text, open.refused) {
            (Some(text), None) => self.say_with(&text, words),
            // A drag says its refusal when it ends, with what it did and
            // what came of that, such as a tile that is now a copy.
            (Some(text), Some(refusal)) if dragged => {
                let text = match words {
                    Some((words, _)) => joined(&text, &words),
                    None => text,
                };
                self.alerts.warn(joined(&refusal, &text));
            }
            // A key said its refusal as the items met the edge, so its
            // release says only where they ended.
            (Some(text), Some(_)) => self.say_with(&text, words),
            (None, Some(refusal)) if dragged => self.alerts.warn(refusal),
            _ => {}
        }
    }

    /// True while a drag or a held arrow is open.
    pub(crate) fn panel_change_open(&self) -> bool {
        self.session.pane.edit.open.is_some()
    }

    /// True while a drag or a held arrow has changed the panel: a step that
    /// Undo would take back.
    pub(crate) fn panel_change_made(&self) -> bool {
        let open = self.session.pane.edit.open.as_ref();
        open.is_some_and(|open| open.before.as_ref() != self.session.hierarchy.panel_at(&self.session.level))
    }

    /// Ends a held arrow, as its key came up or the keys went elsewhere.
    pub(crate) fn end_held_arrow(&mut self) {
        let open = self.session.pane.edit.open.as_ref();
        if open.is_some_and(|open| matches!(open.hold, Hold::Key { .. })) {
            self.end_panel_change();
        }
    }

    /// Ends quick presses of an arrow, at `now` or, with `None`, at once. An
    /// arrow that is down goes on.
    pub(crate) fn end_arrow_presses(&mut self, now: Option<Instant>) {
        let open = self.session.pane.edit.open.as_ref();
        let due = open.and_then(Open::due);
        if due.is_some_and(|due| now.is_none_or(|now| now >= due)) {
            self.end_panel_change();
        }
    }

    /// When quick presses of an arrow end by themselves.
    pub(crate) fn arrow_presses_due(&self) -> Option<Instant> {
        self.session.pane.edit.open.as_ref().and_then(Open::due)
    }

    /// The arrow key of `way` came up: what it did is said, and its step
    /// waits for another quick press.
    pub(super) fn edit_arrow_up(&mut self, way: Way) {
        let now = self.clock.now();
        let Some(open) = &mut self.session.pane.edit.open else {
            return;
        };
        match &mut open.hold {
            Hold::Key { arrow, due } if arrow.way == way && due.is_none() => *due = Some(now + ARROW_GROUP),
            _ => return,
        }
        let said = Open {
            hold: Hold::Key {
                arrow: Arrow {
                    way,
                    what: open.what(),
                    by: 1,
                },
                due: None,
            },
            parts: open.parts.clone(),
            before: None,
            done: open.done.take(),
            refused: open.refused.take(),
            began: None,
            took: None,
        };
        // What the next quick press takes in is counted from where it begins.
        (open.began, open.took) = (None, None);
        // The unlinking of a linked tile is said with it.
        let words = self.words_of(Self::unlink_edited);
        self.say_change(said, words);
    }

    /// What `parts` are called in a step of Undo: "Cutoff", "3 items".
    pub(super) fn parts_called(&self, parts: &[PanelPart]) -> String {
        match parts {
            [one] => {
                let item = self.session.pane.edit.item(one);
                item.map_or_else(|| "item".to_string(), |item| item.called().to_string())
            }
            several => count(several.len(), "item"),
        }
    }

    /// Where `parts` are: "Cutoff, column 3, row 2, 4 of 7".
    pub(super) fn place_text(&self, parts: &[PanelPart]) -> String {
        let items = &self.session.pane.edit.items;
        let mut found = (items.iter().enumerate()).filter(|(_, item)| parts.contains(&item.part));
        let Some((at, first)) = found.next() else {
            return String::new();
        };
        let rest: Vec<_> = found.map(|(_, item)| item).collect();
        let (x, y) = rest.iter().fold((first.area.x, first.area.y), |(x, y), item| {
            (x.min(item.area.x), y.min(item.area.y))
        });
        let place = format!("column {}, row {}", x + 1, y + 1);
        if rest.is_empty() {
            format!("{}, {place}, {} of {}", first.called(), at + 1, items.len())
        } else {
            format!("{}, {place}", count(rest.len() + 1, "item"))
        }
    }

    /// How large the one item of `parts` is: "Scope, 12 by 6".
    pub(super) fn size_text(&self, parts: &[PanelPart]) -> String {
        let item = parts.first().and_then(|part| self.session.pane.edit.item(part));
        item.map_or_else(String::new, |item| {
            format!("{}, {} by {}", item.called(), item.area.w, item.area.h)
        })
    }

    /// How large the panel is: "Panel size 12 by 8".
    pub(super) fn panel_size_text(&self) -> String {
        let (width, height) = self.session.pane.edit.size;
        format!("Panel size {width} by {height}")
    }
}
