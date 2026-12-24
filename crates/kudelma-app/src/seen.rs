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
    /// What the larger view shows, while it is open.
    pub(crate) larger: Option<Seen>,
}

impl SeenBy {
    /// What `view` shows, to change.
    pub(crate) fn of_mut(&mut self, view: View) -> &mut Seen {
        match view {
            View::Canvas => &mut self.canvas,
            View::Pane => self.pane.get_or_insert_default(),
            View::Larger => self.larger.get_or_insert_default(),
        }
    }

    /// The tiles whose displays are on screen in any view, each once. The
    /// views never show the same tile: a surface's tile is in the level
    /// around it, and the front panel's is in none.
    pub(crate) fn displays(&self) -> Cow<'_, [u32]> {
        let others = [&self.pane, &self.larger];
        let others: Vec<&Seen> = others
            .into_iter()
            .flatten()
            .filter(|seen| !seen.displays.is_empty())
            .collect();
        if others.is_empty() {
            return Cow::Borrowed(&self.canvas.displays);
        }
        let mut all = self.canvas.displays.clone();
        for seen in others {
            all.extend(
                seen.displays
                    .iter()
                    .filter(|id| !all.contains(id))
                    .copied()
                    .collect::<Vec<_>>(),
            );
        }
        Cow::Owned(all)
    }

    /// The tiles whose controls are on screen in any view, or `None` while
    /// one of them has not said.
    pub(crate) fn controls(&self) -> Option<Cow<'_, BTreeSet<u32>>> {
        let canvas = self.canvas.controls.as_ref()?;
        let others = [&self.pane, &self.larger];
        let mut all = Cow::Borrowed(canvas);
        for seen in others.into_iter().flatten() {
            all = Cow::Owned(&*all | seen.controls.as_ref()?);
        }
        Some(all)
    }

    /// True while any view draws full scope traces.
    pub(crate) fn full_traces(&self) -> bool {
        self.canvas.full_traces
            || [&self.pane, &self.larger]
                .into_iter()
                .flatten()
                .any(|seen| seen.full_traces)
    }
}
