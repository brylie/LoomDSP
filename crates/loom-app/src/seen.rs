//! What is on screen, as each view of the patch reports it.
//!
//! The canvas and the Panel pane are two views of one patch, and a light, a
//! meter, or a scope can show in both. Each view says which tiles it shows,
//! once per change, and everything that reads live values asks here for the
//! two together (panels.md, The Panel pane, Two views, one panel).

use crate::canvas::View;
use std::borrow::Cow;
use std::collections::BTreeSet;

/// What one view shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    /// Tiles whose lights or meters are on screen. A slot's tile is its own
    /// id here, not its part's
    /// ([`App::visible_owners`](crate::App::visible_owners)).
    pub(crate) displays: Vec<u32>,
    /// Tiles whose controls are on screen at a zoom where they are drawn:
    /// only their live dots move each frame. `None` until the view first
    /// reports, so every control's does then.
    pub(crate) controls: Option<BTreeSet<u32>>,
    /// True while the view draws full scope traces (a tile at the Full
    /// step), false when it draws only their level.
    pub(crate) full_traces: bool,
}

impl Default for Seen {
    fn default() -> Self {
        Self {
            displays: Vec::new(),
            controls: None,
            full_traces: true,
        }
    }
}

/// What every view shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SeenBy {
    /// What the canvas shows.
    pub(crate) canvas: Seen,
    /// What the Panel pane shows, while it is open.
    pub(crate) pane: Option<Seen>,
}

impl SeenBy {
    /// What `view` shows, to change.
    pub(crate) fn of_mut(&mut self, view: View) -> &mut Seen {
        match view {
            View::Canvas => &mut self.canvas,
            View::Pane => self.pane.get_or_insert_default(),
        }
    }

    /// The tiles whose displays are on screen in any view, each once. The
    /// views never show the same tile: a surface's tile is in the level
    /// around it, and the front panel's is in none.
    pub(crate) fn displays(&self) -> Cow<'_, [u32]> {
        match &self.pane {
            Some(pane) if !pane.displays.is_empty() => {
                Cow::Owned(self.canvas.displays.iter().chain(&pane.displays).copied().collect())
            }
            _ => Cow::Borrowed(&self.canvas.displays),
        }
    }

    /// The tiles whose controls are on screen in any view, or `None` while
    /// one of them has not said.
    pub(crate) fn controls(&self) -> Option<Cow<'_, BTreeSet<u32>>> {
        let canvas = self.canvas.controls.as_ref()?;
        match &self.pane {
            Some(pane) => Some(Cow::Owned(canvas | pane.controls.as_ref()?)),
            None => Some(Cow::Borrowed(canvas)),
        }
    }

    /// True while any view draws full scope traces.
    pub(crate) fn full_traces(&self) -> bool {
        self.canvas.full_traces || self.pane.as_ref().is_some_and(|pane| pane.full_traces)
    }
}
