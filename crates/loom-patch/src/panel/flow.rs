//! The derived panel: the widgets of a surface that has no designed panel
//! (`docs/design/panels.md`, Default panels, Layout).

use super::kinds::kind_of;
use super::{DesignedPanel, FLOW_WIDTH, LEAST_PANEL, PanelItem, PanelWidget};

/// Where things of these sizes go, left to right in order, in rows
/// [`FLOW_WIDTH`] units wide, each as tall as its tallest thing.
///
/// What would be taller than a tile can be wraps at two, three, or more times
/// that width, the least that makes it fit. With no width that fits, the list
/// has no place for the things past the end.
pub fn flow_places(sizes: &[(u8, u8)]) -> Vec<(u8, u8)> {
    let mut last = Vec::new();
    for times in 1..=u8::MAX / FLOW_WIDTH {
        last = flow(sizes, u16::from(times) * u16::from(FLOW_WIDTH));
        if last.len() == sizes.len() {
            break;
        }
    }
    last
}

/// Where things of these sizes go in rows `wrap` wide, up to the last one
/// that ends where a tile can.
fn flow(sizes: &[(u8, u8)], wrap: u16) -> Vec<(u8, u8)> {
    let most = u16::from(u8::MAX);
    let (mut x, mut y, mut row_height) = (0, 0, 0);
    let mut places = Vec::new();
    for &(w, h) in sizes {
        let (w, h) = (u16::from(w), u16::from(h));
        if x > 0 && x + w > wrap {
            x = 0;
            y += row_height;
            row_height = 0;
        }
        if x + w > most || y + h > most {
            break;
        }
        places.push((x as u8, y as u8));
        x += w;
        row_height = row_height.max(h);
    }
    places
}

impl DesignedPanel {
    /// The derived panel of a surface with these items, as it is shown. It
    /// can be larger than a designed panel can, so it is to be settled.
    pub(super) fn derived(items: &[PanelItem]) -> Self {
        let sizes: Vec<(u8, u8)> = items.iter().map(|(_, facts)| facts.size(&facts.own)).collect();
        let places = flow_places(&sizes);
        let widgets = items.iter().zip(places).map(|((name, facts), (x, y))| PanelWidget {
            kind: kind_of(&facts.own),
            at: (i64::from(x), i64::from(y)),
            bind: name.clone(),
            caption: None,
            slot: None,
            size: None,
        });
        Self {
            size: (i64::from(LEAST_PANEL.0), i64::from(LEAST_PANEL.1)),
            widgets: widgets.collect(),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests;
