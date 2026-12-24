//! Drag sources (ui-layer.md, section 5, rule 20).
//!
//! An element made with [`Element::drag_source`](crate::Element::drag_source)
//! can be dragged out of its place: a left press on it, then a move past
//! [`DRAG_SLOP`], starts a drag that holds the pointer until the release,
//! wherever the pointer goes, as a slider's drag does. The app hears it
//! through [`App::dragged`](crate::App::dragged) on the next turn, with the
//! pointer in window coordinates, or none while it is outside the window. What the drag carries and where it lands
//! are the app's: the runtime draws nothing for it and adds nothing to the
//! tree.
//!
//! A press with no move past the slop stays a click. Once the drag starts
//! there is no click. It ends with End at the release, or with Cancel when
//! Escape is pressed, the pointer is lost, the window loses the keys or is
//! hidden, the input layer rises above the source's layer, or the source
//! leaves the layout.

use crate::view::Layer;
use kudelma_ui_core::{Point, UiId};

/// How far, in logical pixels, the pointer moves from the press before a
/// drag starts. Less than that is a click, as on the patch canvas.
pub(crate) const DRAG_SLOP: f32 = 4.0;

/// Where a drag from a drag source is in its gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragPhase {
    /// The pointer moved past the slop from the press: the drag begins.
    Start,
    /// The pointer moved during the drag.
    Move,
    /// The pointer was let go: the drag ends where it is.
    End,
    /// Something ended the drag before the release: nothing should land.
    /// `escape` is true when the player pressed Escape, which the app may
    /// say; every other cause is no choice of theirs.
    Cancel {
        /// True for Escape.
        escape: bool,
    },
}

/// One report to the app: the source's UI ID, the phase, and the pointer,
/// or `None` outside the window.
pub(crate) type Dragged = (UiId, DragPhase, Option<Point>);

/// What a click's release does to the focus, as the press found it: leave
/// it (`None`), or move it to a stop or to none.
pub(crate) type ClickFocus = Option<Option<UiId>>;

/// A press held on a drag source, and whether its drag has started.
#[derive(Debug, Clone)]
struct Held {
    /// The source's UI ID.
    id: UiId,
    /// The layer it is in, to cancel when the input layer rises above it.
    layer: Layer,
    /// Where the press was.
    from: Point,
    /// Where the pointer was last, or `None` once it left the window.
    at: Option<Point>,
    /// True once the pointer moved past the slop.
    started: bool,
    /// Where the focus goes if this press is a click, found when it went
    /// down, so a layout that moves under a still pointer changes nothing.
    focus: ClickFocus,
}

/// The press held on a drag source, if any.
#[derive(Debug, Clone, Default)]
pub(crate) struct DragSources {
    /// The press, from a left press on a source until it ends.
    held: Option<Held>,
}

impl DragSources {
    /// Holds a left press at `at` on the source `id`, in `layer`. `focus`
    /// is where a click's release moves the focus.
    pub(crate) fn press(&mut self, id: UiId, layer: Layer, at: Point, focus: ClickFocus) {
        self.held = Some(Held {
            id,
            layer,
            from: at,
            at: Some(at),
            started: false,
            focus,
        });
    }

    /// True while a press is held on a source, its drag started or not.
    pub(crate) fn holds(&self) -> bool {
        self.held.is_some()
    }

    /// The source whose drag has started, if any.
    pub(crate) fn dragging(&self) -> Option<&UiId> {
        self.held.as_ref().filter(|held| held.started).map(|held| &held.id)
    }

    /// The pointer moved to `at`: Start once it is past the slop from the
    /// press, Move after that, and nothing before.
    pub(crate) fn moved(&mut self, at: Point) -> Option<Dragged> {
        let held = self.held.as_mut()?;
        held.at = Some(at);
        if held.started {
            return Some((held.id.clone(), DragPhase::Move, Some(at)));
        }
        if held.from.distance(at) < DRAG_SLOP {
            return None;
        }
        held.started = true;
        Some((held.id.clone(), DragPhase::Start, Some(at)))
    }

    /// The pointer left the window: a Move with no point, once the drag
    /// has started, so nothing shows where the pointer was last.
    pub(crate) fn left(&mut self) -> Option<Dragged> {
        let held = self.held.as_mut().filter(|held| held.started)?;
        held.at = None;
        Some((held.id.clone(), DragPhase::Move, None))
    }

    /// Forgets a press whose drag has not started, as a new press does.
    pub(crate) fn forget_press(&mut self) {
        if self.held.as_ref().is_some_and(|held| !held.started) {
            self.held = None;
        }
    }

    /// Where the focus goes, as the press found it, if a press that has not
    /// dragged is held: a release now is a click's.
    pub(crate) fn pending_click(&self) -> Option<ClickFocus> {
        self.held
            .as_ref()
            .filter(|held| !held.started)
            .map(|held| held.focus.clone())
    }

    /// The pointer was let go at `at`, or outside the window: End when the
    /// drag had started. The press ends either way; one with no drag is
    /// left to be a click.
    pub(crate) fn released(&mut self, at: Option<Point>) -> Option<Dragged> {
        let held = self.held.take()?;
        held.started.then_some((held.id, DragPhase::End, at))
    }

    /// Ends the press: Cancel, at the last point, when the drag had
    /// started. `escape` says Escape ended it.
    pub(crate) fn cancel(&mut self, escape: bool) -> Option<Dragged> {
        let held = self.held.take()?;
        held.started.then_some((held.id, DragPhase::Cancel { escape }, held.at))
    }

    /// Cancels when the input layer `input` rose above the source's layer,
    /// as an overlay or a question that opens mid-drag does.
    pub(crate) fn cancel_below(&mut self, input: Layer) -> Option<Dragged> {
        if self.held.as_ref().is_some_and(|held| held.layer < input) {
            return self.cancel(false);
        }
        None
    }

    /// Cancels when the source is no longer laid out: `laid_out` says
    /// whether a UI ID is.
    pub(crate) fn cancel_gone(&mut self, laid_out: impl Fn(&UiId) -> bool) -> Option<Dragged> {
        if self.held.as_ref().is_some_and(|held| !laid_out(&held.id)) {
            return self.cancel(false);
        }
        None
    }
}

#[cfg(test)]
mod tests;
