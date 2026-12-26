//! The icons before the words of a select list or a two-way box, where the
//! choices have them (panel-widgets.md, Select list, Icons).

use super::*;

impl CanvasModel<'_> {
    /// The icon of the choice that the select list or two-way box `widget` of
    /// `module` is at, if its choices have icons.
    pub(super) fn shown_choice_icon(&self, module: u32, widget: usize) -> Option<kudelma_style::Icon> {
        let Some(WidgetViewKind::Select { icons, .. } | WidgetViewKind::TwoWay { icons, .. }) =
            self.widget_kind(module, widget)
        else {
            return None;
        };
        let chosen = self.position(module, widget).round().max(0.0) as usize;
        icons.get(chosen).copied()
    }

    /// A choice's icon in a select list, at `rect` on the window.
    pub(super) fn choice_icon_run(
        &self,
        (stroke, fill): kudelma_style::Icon,
        rect: Rect,
        colour: Color,
        clip: Rect,
    ) -> kudelma_ui::paint::IconRun {
        kudelma_ui::paint::IconRun {
            icon: kudelma_ui::paint::VectorIcon { stroke, fill },
            grid: kudelma_style::Icons::GRID,
            rect,
            stroke: self.style.icons.stroke,
            colour,
            clip,
        }
    }
}
