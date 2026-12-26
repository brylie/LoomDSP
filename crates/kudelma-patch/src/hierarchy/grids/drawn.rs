//! A whole crossing grid drawn on a surface: one widget for all of its
//! parts, shown by its first part, on the module the parts reach
//! (panel-widgets.md, Crossing grid, Exposed on a surface).

use crate::flatten::ModulePath;
use crate::{Exposed, ItemIndex};
use kudelma_core::{CrossingSpec, Graph, ModuleId, WidgetKind};

/// True when the item `index` of `exposed` is the first part of its grid:
/// the one that stands for the whole grid on a surface.
pub(crate) fn first_part(exposed: &[Exposed], index: usize) -> bool {
    let Some(grid) = exposed.get(index).and_then(|e| e.grid.as_ref()) else {
        return false;
    };
    let module = exposed[index].module;
    !exposed[..index]
        .iter()
        .any(|e| e.module == module && e.grid.as_ref().is_some_and(|g| g.name == grid.name))
}

/// The index of the first part of the grid that the item `index` of
/// `exposed` is a part of.
pub(crate) fn first_of(exposed: &[Exposed], index: usize) -> Option<usize> {
    let grid = exposed.get(index)?.grid.as_ref()?;
    let module = exposed[index].module;
    exposed
        .iter()
        .position(|e| e.module == module && e.grid.as_ref().is_some_and(|g| g.name == grid.name))
}

impl crate::hierarchy::Hierarchy {
    /// The flat module that the grid part `exposed` of `level`'s surface
    /// reaches, and the spec of the module's grid that has the part's
    /// parameter. `None` when the part reaches no module that has one, as
    /// on a module this build does not know: such a grid is not drawn.
    pub fn grid_behind(
        &self,
        graph: &Graph,
        level: &ModulePath,
        exposed: &Exposed,
    ) -> Option<(ModuleId, &'static CrossingSpec)> {
        exposed.grid.as_ref()?;
        let (module, param) = self.resolve_exposed(level, exposed)?;
        let node = graph.node(module).filter(|node| node.unknown.is_none())?;
        let spec = node
            .descriptor
            .panel
            .widgets
            .iter()
            .find_map(|widget| match widget.kind {
                WidgetKind::Crossings { spec } if spec.params().any(|p| p == param) => Some(spec),
                _ => None,
            })?;
        Some((module, spec))
    }

    /// For each item of `level`'s surface, the grid widget it shows: the
    /// first part of a grid that can be drawn has its module's grid.
    pub(in crate::hierarchy) fn drawn_grids(&self, graph: &Graph, level: &ModulePath) -> Vec<Option<WidgetKind>> {
        let exposed = self.surface_items(level);
        (0..exposed.len())
            .map(|index| {
                if !first_part(exposed, index) {
                    return None;
                }
                let (_, spec) = self.grid_behind(graph, level, &exposed[index])?;
                Some(WidgetKind::Crossings { spec })
            })
            .collect()
    }

    /// The flat module and the grid that the item `item` of the sub-patch
    /// tile or front panel `instance` draws, when it is the first part of a
    /// grid that can be drawn.
    pub fn grid_at(
        &self,
        graph: &Graph,
        instance: ModuleId,
        item: ItemIndex,
    ) -> Option<(ModuleId, &'static CrossingSpec)> {
        let level = self.surface_path(instance)?;
        let exposed = self.surface_items(level);
        first_part(exposed, item.0).then_some(())?;
        self.grid_behind(graph, level, &exposed[item.0])
    }

    /// The part of the grid that the item `item` of `instance` draws that
    /// stands for the cell `cell`'s level, or with `mute` its mute.
    pub fn grid_cell(
        &self,
        graph: &Graph,
        instance: ModuleId,
        item: ItemIndex,
        cell: usize,
        mute: bool,
    ) -> Option<ItemIndex> {
        let (_, spec) = self.grid_at(graph, instance, item)?;
        let crossing = spec.cells.get(cell)?;
        let param = if mute { crossing.mute } else { crossing.level };
        let exposed = self.surface_items(self.surface_path(instance)?);
        let first = &exposed[item.0];
        let name = &first.grid.as_ref()?.name;
        let part = exposed.iter().position(|e| {
            e.module == first.module && e.grid.as_ref().is_some_and(|g| g.name == *name && g.param == param)
        })?;
        Some(ItemIndex(part))
    }
}
