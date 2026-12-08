//! Ending what the pointer holds (ui-layer.md, section 5, rule 21).
//!
//! The runtime's pointer can hold five things until a release: a press on
//! one of its elements, a scroll thumb's drag, a slider's drag, a press or
//! drag on a drag source, and a custom element's capture. One function ends
//! them, for one of four reasons, so a new hold or a new reason must answer
//! for every pair before it builds (#1096).

use crate::app::App;
use crate::draw::Panels;
use crate::view::Layer;

/// What the runtime's pointer can hold until a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hold {
    /// A left press on one of the runtime's elements, which a release on it
    /// makes a click.
    Press,
    /// A press on a scroll container's bar, and the thumb's drag.
    Thumb,
    /// A slider's drag.
    Slide,
    /// A press on a drag source, and its drag once it starts.
    DragSource,
    /// A custom element's capture of the pointer.
    Capture,
}

impl Hold {
    /// Every hold, in the order they end. The capture goes last: ending it
    /// settles the hover, which may end the others again, harmlessly. A
    /// test checks it lists every hold (`all_lists_every_hold`).
    pub(crate) const ALL: [Self; 5] = [Self::Press, Self::Thumb, Self::Slide, Self::DragSource, Self::Capture];
}

/// Why the runtime ends what the pointer holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EndHolds {
    /// The pointer left the window.
    LeftWindow,
    /// The input layer is now this one: a hold in a layer below it ends,
    /// as when an overlay or a question opens mid-drag.
    LayerRose(Layer),
    /// The pointer is lost, the window lost the keys, or the window hid.
    Lost,
    /// Escape was pressed.
    Escape,
}

impl<A: App> Panels<'_, A> {
    /// Ends what the pointer holds for `why`, by the table of section 5,
    /// rule 21, and clears the hover where the rule says. Every end of a
    /// hold for one of the four reasons calls this. Returns true when what
    /// is drawn may have changed, or, for [`EndHolds::Escape`], when Escape
    /// cancelled a drag, so the key is taken. The two meanings agree today:
    /// under Escape only (DragSource, Escape) changes anything, and no
    /// pressed look moves, so a redraw is due exactly when the key is
    /// taken.
    pub(crate) fn end_holds(&mut self, why: EndHolds) -> bool {
        let pressed = self.shown_pressed();
        let mut changed = false;
        for hold in Hold::ALL {
            changed |= self.end_hold(hold, why);
        }
        changed |= match why {
            EndHolds::LeftWindow => {
                self.pointer.at = None;
                self.pointer.set_hover(None)
            }
            EndHolds::LayerRose(input) => {
                self.pointer.hovered.as_ref().is_some_and(|(layer, _)| *layer < input) && self.pointer.set_hover(None)
            }
            EndHolds::Lost | EndHolds::Escape => false,
        };
        changed || self.shown_pressed() != pressed
    }

    /// Ends one hold for `why`, or keeps it. Returns true when a slider's
    /// drag ended or a drag source's drag was cancelled.
    ///
    /// No wildcard, on purpose: every pair of hold and reason is answered.
    fn end_hold(&mut self, hold: Hold, why: EndHolds) -> bool {
        use EndHolds::{Escape, LayerRose, LeftWindow, Lost};
        match (hold, why) {
            // A press ends with no click, as a release elsewhere would
            // (section 3, rule 4).
            (Hold::Press, LeftWindow | Lost) => {
                self.pointer.pressed = None;
                false
            }
            (Hold::Press, LayerRose(input)) => {
                if self.pointer.pressed.as_ref().is_some_and(|(layer, _)| *layer < input) {
                    self.pointer.pressed = None;
                }
                false
            }
            (Hold::Press, Escape) => false,
            // A scroll thumb's drag stops where it is.
            (Hold::Thumb, LeftWindow | Lost) => {
                self.pointer.thumb = None;
                false
            }
            (Hold::Thumb, LayerRose(input)) => {
                let below = self
                    .pointer
                    .thumb
                    .as_ref()
                    .is_some_and(|drag| self.window.layer_of(&drag.container).is_some_and(|layer| layer < input));
                if below {
                    self.pointer.thumb = None;
                }
                false
            }
            (Hold::Thumb, Escape) => false,
            // A slider's drag goes on outside the window, wherever the
            // pointer goes (rule 16), and ends where it is, with its one
            // End, when the pointer is lost or the layer rises above it.
            (Hold::Slide, LeftWindow | Escape) => false,
            (Hold::Slide, Lost) => self.end_slide(),
            (Hold::Slide, LayerRose(input)) => {
                let below = self
                    .pointer
                    .slide
                    .dragged()
                    .is_some_and(|id| self.window.layer_of(id).is_some_and(|layer| layer < input));
                below && self.end_slide()
            }
            // A drag source's drag goes on outside the window with no point
            // (rule 20); anything else cancels it.
            (Hold::DragSource, LeftWindow) => {
                let left = self.pointer.drags.left();
                self.report_dragged(left);
                false
            }
            (Hold::DragSource, LayerRose(input)) => {
                let cancelled = self.pointer.drags.cancel_below(input);
                let any = cancelled.is_some();
                self.report_dragged(cancelled);
                any
            }
            (Hold::DragSource, Lost) => {
                let cancelled = self.pointer.drags.cancel(false);
                let any = cancelled.is_some();
                self.report_dragged(cancelled);
                any
            }
            // Escape cancels only a drag that has started; before that the
            // key is not the drag's and goes on.
            (Hold::DragSource, Escape) => {
                if self.pointer.drags.dragging().is_none() {
                    return false;
                }
                let cancelled = self.pointer.drags.cancel(true);
                self.report_dragged(cancelled);
                true
            }
            // A capture goes on outside the window and through Escape,
            // which the element hears as a key (section 9); it is cancelled
            // when the layer rises above it or the input is lost.
            (Hold::Capture, LeftWindow | Escape) => false,
            (Hold::Capture, LayerRose(input)) => {
                self.cancel_capture_below(input);
                false
            }
            (Hold::Capture, Lost) => {
                self.cancel_capture();
                false
            }
        }
    }

    /// Ends a slider's drag where it is and reports its End. Returns true
    /// when one was held.
    fn end_slide(&mut self) -> bool {
        let ended = self.pointer.slide.released();
        let any = ended.is_some();
        self.report_slid(ended);
        any
    }
}

#[cfg(test)]
mod tests;
