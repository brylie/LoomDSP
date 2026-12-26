//! The steps before a tile's text is drawn that look at its values
//! together: the form a row of like values shares, and the plate a
//! focused value stands on (panels.md, Values on the tile).

use super::super::Interaction;
use super::{CanvasInput, CanvasModel};
use crate::controls::PanelValues;
use crate::scene::ModuleView;
use crate::tile_text::{self, TextKind};
use kudelma_ui_core::Rect;
use std::collections::HashMap;

impl CanvasInput {
    /// The controls whose values show in place of their labels, and their
    /// module: the one being turned, each twin of a face handle being
    /// dragged, so every control the hand moves says its value
    /// (module-faces.md, A face as a panel widget, A handle is a hit
    /// target), or else the one with keyboard focus.
    pub(super) fn values_shown(&self) -> Option<(u32, Vec<usize>)> {
        match self.interaction {
            Interaction::Turning { module, widget, .. } => Some((module, vec![widget])),
            Interaction::Handle { module, axes, .. } => {
                let mut twins: Vec<usize> = axes.iter().flatten().map(|(twin, ..)| *twin).collect();
                twins.dedup();
                Some((module, twins))
            }
            _ => self.focus.control().map(|(module, widget)| (module, vec![widget])),
        }
    }
}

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

    /// The widgets whose values show on plates over their captions, and the
    /// plates (designer, 2026-12-21): one, or both of a dragged handle's.
    pub(super) fn plate_areas(&self, module: &ModuleView, active: &[(usize, &str)]) -> Vec<(usize, Rect)> {
        let mut areas = Vec::new();
        tile_text::for_each(module, self.style, |item| {
            if let (Some(text), TextKind::Caption(index)) = (
                item.caption_replacement(module, self.style, active, self.learn),
                item.kind,
            ) && module.panel.widgets[index].value_replaces_caption()
                && crate::input::learned_label(self.learn, module.id, item.kind).is_none()
            {
                areas.push((index, item.value_plate(module, self.style, &text)));
            }
        });
        areas
    }

    /// Whether `item` is a caption a plate meets, and has no plate itself: it is hidden whole while the plate is up, so no word shows cut at
    /// the plate's edge. The caption is tested where it is drawn: with its
    /// alignment, and as the learned label or value that stands in for it,
    /// at that text's anchor.
    pub(super) fn under_plate(
        &self,
        item: &tile_text::TextItem<'_>,
        module: &ModuleView,
        active: &[(usize, &str)],
        plates: &[(usize, Rect)],
    ) -> bool {
        let TextKind::Caption(index) = item.kind else {
            return false;
        };
        if plates.is_empty() || plates.iter().any(|(owner, _)| *owner == index) {
            return false;
        }
        let drawn = match item.caption_replacement(module, self.style, active, self.learn) {
            Some(text) => item.bounds_of(&text, item.replacement_anchor(module, self.style, &text)),
            None => item.bounds(),
        };
        plates.iter().any(|(_, plate)| drawn.intersects(*plate))
    }
}
