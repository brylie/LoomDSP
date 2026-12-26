//! The UI IDs of the inspector's parts (`docs/design/ui-layer.md`, section
//! 4).
//!
//! Every key comes from what the part shows: the tile's flat ID, the kind
//! of item, the parameter's name in patch files or an exposed item's name
//! on its surface, an assignment's ID. None comes from a row's position,
//! so a row keeps its ID when rows are added or removed above it.
//!
//! Each part's element is keyed by its UI ID (`inspector/panel.rs`), so the
//! runtime's layout says where the part is, and the accessibility tree
//! names the part's node by the same ID.

use kudelma_ui_core::UiId;

/// The UI ID of the inspector's content for tile `tile`: every row's ID is
/// inside it.
pub(crate) fn panel(tile: u32) -> UiId {
    UiId::panel("inspector").with(tile)
}

/// What kind of item a row edits, as the key in its UI ID names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A module's own parameter.
    Param,
    /// An item a sub-patch exposes on its surface.
    Exposed,
}

impl Kind {
    /// The key in a UI ID.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Param => "param",
            Self::Exposed => "exposed",
        }
    }
}

/// The UI ID of a parameter's row on tile `tile`: `inspector/4/param/cutoff`
/// for a module's parameter, `inspector/7/exposed/Cutoff` for an item a
/// sub-patch exposes.
pub(crate) fn row(tile: u32, kind: Kind, name: &str) -> UiId {
    panel(tile).with(kind.key()).with(name)
}

/// The UI ID of a sub-patch tile's row for its surface item `exposed`:
/// `inspector/7/exposed/Cutoff`, or for a part of a whole crossing grid
/// inside the grid's group, `inspector/7/exposed/grid: Routing/Routing in1_to_out2`
/// (visual-system.md, The inspector, A crossing grid's rows).
pub(crate) fn exposed_row(tile: u32, exposed: &kudelma_patch::Exposed) -> UiId {
    match &exposed.grid {
        Some(grid) => panel(tile)
            .with(Kind::Exposed.key())
            .with(grid_group(&grid.name))
            .with(exposed.name.as_str()),
        None => row(tile, Kind::Exposed, &exposed.name),
    }
}

/// The key of the group of a crossing grid's rows on a sub-patch tile:
/// "grid: Routing". *Why the prefix:* a single item may have the grid's
/// own name, and its row's key must not meet the group's.
pub(crate) fn grid_group(name: &str) -> String {
    format!("grid: {name}")
}

/// The UI ID of a row under **Displays**, inside `parent`:
/// `inspector/4/displays/display/level` for a module's display value,
/// `inspector/4/displays/output/out` for an output a meter or a scope shows,
/// and `inspector/7/displays/exposed/Level` for one on a sub-patch's surface.
pub(crate) fn display(parent: &UiId, kind: &'static str, name: &str) -> UiId {
    part(parent, DISPLAYS).with(kind).with(name)
}

/// The UI ID of a whole crossing grid's row at the top of **Parameters**,
/// inside `parent`, by the grid's key: `inspector/8/grids/crossings`.
pub(crate) fn grid_row(parent: &UiId, key: &str) -> UiId {
    part(parent, GRIDS).with(key)
}

/// The key of the group of whole grid rows.
pub(crate) const GRIDS: &str = "grids";

/// The key of the **Displays** group.
pub(crate) const DISPLAYS: &str = "displays";

/// The key of a row's label, inside the row: it holds the row's hover
/// text, and a drag from it exposes the row (panels.md, Expose by drag).
pub(crate) const LABEL: &str = "label";

/// The UI ID of one part of a row, or of the panel, by a fixed name:
/// `value` for the slider or the choices, `field` for the typed value,
/// `range`, `midi/line/options`, and so on. An ID under another is
/// inside it on screen (ui-layer.md, section 4).
pub(crate) fn part(outer: &UiId, name: &'static str) -> UiId {
    name.split('/').fold(outer.clone(), UiId::with)
}

/// The UI ID of a modulation assignment's card under a parameter's row,
/// by the assignment's own ID.
pub(crate) fn assignment(row: &UiId, id: u32) -> UiId {
    row.clone().with("assignment").with(id)
}

/// The UI ID of an Expose or Unexpose button on `row`. A row can have two:
/// one for its own tile's surface (`own`) and one for the enclosing
/// sub-patch's. They are keyed by that role, not by the surface's name,
/// since two sub-patches can share a name.
pub(crate) fn expose(row: &UiId, own: bool) -> UiId {
    part(row, "expose").with(if own { "own" } else { "enclosing" })
}

/// The UI ID of a line under **Drives**: the output's label, then the
/// assignment the line shows, never its place under the output, so a line
/// keeps its node while lines before it come and go.
pub(crate) fn drives_line(panel: &UiId, output: &str, id: kudelma_core::AssignmentId) -> UiId {
    part(panel, "drives").with(output).with(id.0)
}

/// The UI ID of the **Load audio file** button of the data slot `name`.
pub(crate) fn load_audio(panel: &UiId, name: &str) -> UiId {
    part(panel, "data").with(name).with("load")
}

/// The UI ID of the Table list of the wavetable slot `name`.
pub(crate) fn table_list(panel: &UiId, name: &str) -> UiId {
    part(panel, "data").with(name).with("table")
}

/// The UI ID of the Frame length list of the wavetable slot `name`.
pub(crate) fn frame_length_list(panel: &UiId, name: &str) -> UiId {
    part(panel, "data").with(name).with("frame_length")
}

/// The Table list beside the Frame length list `id`, or `None` when `id` is
/// no Frame length list.
pub(crate) fn table_beside(id: &UiId) -> Option<UiId> {
    let (last, rest) = id.keys().split_last()?;
    if *last != kudelma_ui_core::IdKey::from("frame_length") {
        return None;
    }
    let (first, rest) = rest.split_first()?;
    let slot = rest
        .iter()
        .fold(UiId::panel(first.clone()), |id, key| id.with(key.clone()));
    Some(slot.with("table"))
}

/// The UI ID of the **Import Scala file** button of the tuning slot `name`.
pub(crate) fn import_tuning(panel: &UiId, name: &str) -> UiId {
    part(panel, "data").with(name).with("import")
}

/// The UI ID of the text field of the text slot `name`.
pub(crate) fn text_field(panel: &UiId, name: &str) -> UiId {
    part(panel, "data").with(name).with("field")
}

/// The UI ID of the **Apply** button of the text slot `name`.
pub(crate) fn apply_text(panel: &UiId, name: &str) -> UiId {
    part(panel, "data").with(name).with("apply")
}

/// The UI ID of the **Clear** button of the tuning slot `name`.
pub(crate) fn clear_tuning(panel: &UiId, name: &str) -> UiId {
    part(panel, "data").with(name).with("clear")
}

/// The UI ID of the patch's own inspector, shown while nothing is
/// selected.
pub(crate) fn patch() -> UiId {
    UiId::panel("inspector").with("patch")
}

#[cfg(test)]
mod tests;
