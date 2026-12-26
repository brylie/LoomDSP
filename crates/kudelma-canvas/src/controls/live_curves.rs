//! The curves and marks a response curve draws at the values in use now
//! (module-faces.md, The live curve), as the app works them out.

use super::{NEXT_GENERATION, Ordering, PanelValues};

impl PanelValues {
    /// Sets a response curve's live curves, as a live value: one line per
    /// output that has moved, none while nothing has. The generation moves
    /// only if the lines did.
    pub fn set_live_curves(&mut self, module: u32, widget: usize, curves: &[Vec<[f32; 2]>]) {
        if self.live_curves(module, widget) == curves {
            return;
        }
        self.live_curves.insert((module, widget), curves.to_vec());
        self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        self.live = self.generation;
    }

    /// Sets a response curve's live marks, as a live value: a place from 0 to
    /// 1 for each frequency that has moved. The generation moves only if the
    /// marks did.
    pub fn set_live_marks(&mut self, module: u32, widget: usize, marks: &[f32]) {
        if self.live_marks(module, widget) == marks {
            return;
        }
        self.live_marks.insert((module, widget), marks.to_vec());
        self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        self.live = self.generation;
    }

    /// A response curve's live marks, empty while nothing moves it.
    pub fn live_marks(&self, module: u32, widget: usize) -> &[f32] {
        self.live_marks.get(&(module, widget)).map_or(&[], Vec::as_slice)
    }

    /// A response curve's live curves, empty while nothing moves it.
    pub fn live_curves(&self, module: u32, widget: usize) -> &[Vec<[f32; 2]>] {
        self.live_curves.get(&(module, widget)).map_or(&[], Vec::as_slice)
    }
}
