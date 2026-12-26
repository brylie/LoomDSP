//! The words in a step grid's column of lane names.

use super::{GridLayout, GridView};

impl GridView {
    /// True where the column says each lane's number and what the lane is
    /// for, "2 Pitch", on a tile as in the larger view (panel-widgets.md,
    /// Step grid, What a lane is for).
    pub fn says_kinds(&self) -> bool {
        self.layout == GridLayout::Rows && self.lanes.len() > 1 && self.lanes.iter().any(|lane| lane.kind.is_some())
    }

    /// Lane `lane`'s whole name in the column: its number and what it is
    /// for, "2 Pitch", where the lanes say that, else its label.
    pub fn column_name(&self, lane: usize) -> std::borrow::Cow<'_, str> {
        let view = &self.lanes[lane];
        match &view.kind {
            Some(kind) if self.says_kinds() => format!("{} {kind}", lane + 1).into(),
            _ => view.label.as_str().into(),
        }
    }

    /// Lane `lane`'s name as the column shows it: whole when it fits, else
    /// cut with "…", as a safety net. The hover text gives it whole.
    pub fn lane_name(&self, lane: usize) -> std::borrow::Cow<'_, str> {
        let name = self.column_name(lane);
        let shown = crate::fit_label(&name, self.name_width(), crate::tile_text::LABEL_SIZE);
        shown.into_owned().into()
    }
}
