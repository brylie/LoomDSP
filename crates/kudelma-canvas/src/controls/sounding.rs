//! The level each bar of a step grid sounds at now (panel-widgets.md, Step
//! grid, The bars layout, Sounding marks), as the app works it out from the
//! module's parameters.

use super::{NEXT_GENERATION, Ordering, PanelValues};

impl PanelValues {
    /// Sets or clears the levels the bars of the grid at widget `widget`
    /// sound at now, as plain gains, one for each drawn bar: none while they
    /// sound as they are drawn. A live mark, as a playing step is: no
    /// picture and no control is built again for it. The live generation
    /// moves too, so a screen reader gets the levels at most every 250 ms
    /// (ui-layer.md, section 7, rule 7).
    pub fn set_grid_sounding(&mut self, module: u32, widget: usize, levels: Option<Vec<f32>>) {
        let key = (module, widget);
        if self.grid_sounding.get(&key) == levels.as_ref() {
            return;
        }
        match levels {
            Some(levels) => self.grid_sounding.insert(key, levels),
            None => self.grid_sounding.remove(&key),
        };
        self.live = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        self.marks += 1;
        self.playing += 1;
    }

    /// Every bars grid's sounding levels the app gave, by tile and widget.
    pub fn grids_sounding(&self) -> impl Iterator<Item = ((u32, usize), &[f32])> {
        self.grid_sounding.iter().map(|(&key, levels)| (key, levels.as_slice()))
    }

    /// The levels the bars of the grid at widget `widget` sound at, while
    /// they differ from the bars.
    pub fn grid_sounding(&self, module: u32, widget: usize) -> Option<&[f32]> {
        self.grid_sounding.get(&(module, widget)).map(Vec::as_slice)
    }
}
