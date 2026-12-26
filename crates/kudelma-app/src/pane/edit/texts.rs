//! Where the text of a panel is, so that no mark crosses it (visual-system.md,
//! Selection and focus).

use kudelma_canvas::{LearnView, ModuleView, TextItem, TextKind, for_each_tile_text};
use kudelma_ui::paint::Align;
use kudelma_ui_core::{Point, Rect, Size};

/// The text of a panel, in world units.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Texts {
    /// Each widget's own: its caption, its options, and its value.
    widgets: Vec<Vec<Rect>>,
    /// All of it, with the labels and the frames' titles.
    pub(super) all: Vec<Rect>,
}

impl Texts {
    /// The text of `tile`, as it shows in `learn`.
    pub(super) fn of(tile: &ModuleView, learn: Option<&LearnView>) -> Self {
        let style = crate::canvas::canvas_style();
        let mut texts = Self {
            widgets: vec![Vec::new(); tile.panel.widgets.len()],
            all: Vec::new(),
        };
        for_each_tile_text(tile, style, |item| {
            let owner = match item.kind {
                TextKind::Caption(at)
                | TextKind::Option(at, _)
                | TextKind::LaneNumber(at, _)
                | TextKind::Value(at)
                | TextKind::Status(at)
                | TextKind::Line(at, _)
                | TextKind::Joiner(at) => Some(at),
                TextKind::Label(_) | TextKind::FrameTitle(_) => None,
                TextKind::Title | TextKind::Badge | TextKind::Unknown | TextKind::Port(_) => return,
            };
            // A caption gives way to the controller that is mapped.
            let learned = item.caption_replacement(tile, style, None, learn);
            let bounds = match learned {
                Some(text) => TextItem {
                    content: text,
                    ..item.clone()
                }
                .bounds(),
                // What is written there changes, so it is the room for it.
                None if matches!(item.kind, TextKind::Value(_) | TextKind::Status(_) | TextKind::Line(..)) => {
                    room(&item)
                }
                None => item.bounds(),
            };
            if bounds.width <= 0.0 {
                return;
            }
            texts.all.push(bounds);
            if let Some(own) = owner.and_then(|at| texts.widgets.get_mut(at)) {
                own.push(bounds);
            }
        });
        texts
    }

    /// The text of widget `at`.
    pub(super) fn widget(&self, at: usize) -> &[Rect] {
        self.widgets.get(at).map_or(&[], Vec::as_slice)
    }
}

/// The room for `item`, however long what it says is.
fn room(item: &TextItem<'_>) -> Rect {
    let line = item.bounds();
    let x = match item.align {
        Align::Left => item.anchor.x,
        Align::Center => item.anchor.x - item.width * 0.5,
        Align::Right => item.anchor.x - item.width,
    };
    Rect::new(Point::new(x, line.y), Size::new(item.width, line.height))
}
