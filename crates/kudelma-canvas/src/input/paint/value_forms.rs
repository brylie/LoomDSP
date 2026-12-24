//! The steps before a tile's text is drawn that look at its values
//! together: the form a row of like values shares, and the plate a
//! focused value stands on (panels.md, Values on the tile).

use super::CanvasModel;
use crate::controls::PanelValues;
use crate::scene::ModuleView;
use crate::tile_text::{self, TextKind};
use kudelma_ui_core::Rect;
use std::collections::HashMap;

impl CanvasModel<'_> {
    /// The text each value box on `module` shows, by widget: a row of like
    /// values shares one form (`strip_values`).
    pub(super) fn strip_forms(&self, values: &PanelValues, module: &ModuleView) -> HashMap<usize, String> {
        let mut boxes = Vec::new();
        tile_text::for_each(module, self.style, |item| {
            if let TextKind::Value(widget) = item.kind {
                let text = self.box_text(values, module, widget).to_string();
                boxes.push((widget, item.bounds().y, text, item.width, item.size));
            }
        });
        let strip: Vec<(f32, &str, f32, f32)> = boxes
            .iter()
            .map(|(_, line, text, width, size)| (*line, text.as_str(), *width, *size))
            .collect();
        boxes
            .iter()
            .map(|(widget, ..)| *widget)
            .zip(tile_text::strip_values(&strip))
            .collect()
    }

    /// The widget whose value shows on a plate over its caption, and the
    /// plate, while one does (designer, 2026-12-21).
    pub(super) fn plate_area(&self, module: &ModuleView, active: Option<(usize, &str)>) -> Option<(usize, Rect)> {
        let mut area = None;
        tile_text::for_each(module, self.style, |item| {
            if let (Some(text), TextKind::Caption(index)) = (
                item.caption_replacement(module, self.style, active, self.learn),
                item.kind,
            ) && module.panel.widgets[index].value_replaces_caption()
                && crate::input::learned_label(self.learn, module.id, item.kind).is_none()
            {
                area = Some((index, item.value_plate(module, self.style, &text)));
            }
        });
        area
    }

    /// Whether `item` is a caption the plate meets, other than its owner's:
    /// it is hidden whole while the plate is up, so no word shows cut at
    /// the plate's edge. The caption is tested where it is drawn: with its
    /// alignment, and as the learned label or value that stands in for it,
    /// at that text's anchor.
    pub(super) fn under_plate(
        &self,
        item: &tile_text::TextItem<'_>,
        module: &ModuleView,
        active: Option<(usize, &str)>,
        area: Option<(usize, Rect)>,
    ) -> bool {
        let (Some((owner, plate)), TextKind::Caption(index)) = (area, item.kind) else {
            return false;
        };
        if index == owner {
            return false;
        }
        let drawn = match item.caption_replacement(module, self.style, active, self.learn) {
            Some(text) => item.bounds_of(&text, item.replacement_anchor(module, self.style, &text)),
            None => item.bounds(),
        };
        drawn.intersects(plate)
    }
}
