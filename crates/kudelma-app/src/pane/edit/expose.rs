//! Expose by drag (panels.md, Expose by drag): a control or a display
//! dragged from a tile with the shortcut key, or a row's label dragged from
//! the inspector, onto the Panel pane is exposed and placed where it is
//! dropped, as one step of Undo. It works in Play and in Edit, and a drop
//! follows the editor's rules for a move, so it lives beside them.
//!
//! The canvas reports a drag from a tile
//! ([`kudelma_canvas::CanvasEvent::ExposeDrag`]), and the runtime one from a
//! row's label (`row.rs`).
//! Here the app keeps its own record of it, so a drop after a change the
//! canvas does not know of (a closed pane, another level, another edit)
//! does nothing. Where a drop lands is worked out on a copy of the
//! hierarchy, so a refusal leaves the patch as it was. Its tests are in
//! `pane/edit/tests/expose.rs`, beside Edit's.

use super::Stop as EditStop;
use super::change::{Done, joined};
use crate::App;
use crate::alerts::Severity;
use crate::pane::Stop as PaneStop;
use kudelma_canvas::GRID;
use kudelma_core::{ModuleId, WidgetKind};
use kudelma_patch::arrange::{Change, PanelPart, Refusal};
use kudelma_patch::panel::Area;
use kudelma_patch::{DesignedPanel, Hierarchy, ItemRef, ModulePath, PANEL_FULL, PanelItem};
use kudelma_ui_core::Point;

mod hint;
mod marks;
mod row;

pub(crate) use hint::EXPOSE_TIP;
use marks::Shown;
pub(crate) use marks::{DropMarks, paint_drop};
pub(crate) use row::ROW_TIP;
#[cfg(test)]
pub(crate) use row::{CANNOT_DISPLAY, labels};

/// Said once a drag begins from a control with nowhere to go on the
/// surface the pane shows.
pub(crate) const CANNOT_CONTROL: &str = "This control cannot be exposed";

/// Said when the pane is closed while a drag goes on.
pub(crate) const OPEN_THE_PANEL: &str = "Open the panel to drop it there";
/// Said of a drop outside the pane, or on its header.
pub(crate) const NOT_ADDED: &str = "Not added to the panel";
/// Said when a drag that began is cancelled.
pub(crate) const CANCELLED: &str = "Expose cancelled";

/// What the patch was as a drag began. A change to its modules, cables,
/// tiles, levels, or panels since ends the drag. A value that moves does
/// not, so this counts no undo steps: a turn of a knob is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Began {
    /// The graph's count of structural edits.
    graph: u64,
    /// The canvas scene's generation, which is new after every rebuild
    /// and never after a value moves.
    scene: u64,
}

/// What an expose drag carries.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Source {
    /// Widgets of a tile, dragged with the key: one, or two for a face
    /// handle.
    Widgets(Vec<usize>),
    /// An inspector row, by its Expose button for the surface around it:
    /// one item, as that button exposes.
    Row(crate::inspector::ExposureRow),
}

/// An expose drag that the app follows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExposeDrag {
    /// The tile it came from.
    module: u32,
    /// What it carries.
    source: Source,
    /// The level shown as it began.
    level: ModulePath,
    /// The patch as it began.
    began: Began,
    /// Where the pointer is, in the window, or `None` outside it.
    pub(crate) at: Option<Point>,
    /// True once something ended it that the canvas does not know of, such
    /// as a closed pane: it goes on to the release and drops nothing.
    ended: bool,
    /// What it shows over the pane, worked out as the pointer moves.
    shown: Option<Shown>,
}

impl ExposeDrag {
    /// Ends the drag with no word: the canvas goes on to its release, and
    /// that drops nothing.
    pub(crate) fn end(&mut self) {
        self.ended = true;
    }
}

/// What a drop of some widgets would expose.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Wanted {
    /// Items to expose on the surface at `level`, through `member`.
    Expose {
        /// The surface's level.
        level: ModulePath,
        /// The member of that level the items are on.
        member: u32,
        /// Each item and what it is called.
        items: Vec<(ItemRef, String)>,
    },
    /// Every item is exposed already, under these names.
    Already(Vec<String>),
    /// Why it cannot be exposed.
    Cannot(String),
}

/// What a drag's Expose buttons add up to, as they are read.
#[derive(Debug, Default)]
struct Wants {
    /// The surface's level and the member there, once an item has one.
    target: Option<(ModulePath, u32)>,
    /// Each item to expose and what it is called.
    items: Vec<(ItemRef, String)>,
    /// The names of items exposed already.
    already: Vec<String>,
}

/// Items exposed on a copy of the hierarchy, before they are placed.
struct Exposed {
    /// The surface's level.
    level: ModulePath,
    /// The member of that level the items are on.
    member: u32,
    /// Each item and what it is called.
    items: Vec<(ItemRef, String)>,
    /// The copy, with the items exposed where a new item goes.
    copy: Hierarchy,
    /// The items' widgets on it.
    parts: Vec<PanelPart>,
    /// The block their widgets make, in panel units.
    block: Area,
}

/// Where a drop puts its items, worked out on a copy of the hierarchy.
#[derive(Debug, Clone)]
struct Landing {
    /// The surface's level.
    level: ModulePath,
    /// The member of that level the items are on.
    member: u32,
    /// Each item and what it is called.
    items: Vec<(ItemRef, String)>,
    /// The panel with the items in their places.
    panel: DesignedPanel,
    /// The items' widgets on it.
    parts: Vec<PanelPart>,
    /// The block the items take on it, in panel units.
    place: Area,
    /// What else the change did, for what is said.
    done: Done,
}

impl App {
    /// The canvas reports a drag of `widgets` of tile `module` at `at`.
    pub(crate) fn expose_drag(&mut self, module: u32, widgets: Vec<usize>, at: Option<Point>) {
        self.expose_drag_from(module, Source::Widgets(widgets), at);
    }

    /// A drag of `source` from tile `module` is at `at`: it begins, or it
    /// moves.
    fn expose_drag_from(&mut self, module: u32, source: Source, at: Option<Point>) {
        let same = |drag: &ExposeDrag| drag.module == module && drag.source == source;
        if let Some(drag) = self.session.pane.expose.as_mut().filter(|drag| same(drag)) {
            drag.at = at;
            self.show_drop();
            return;
        }
        // A drag begins: what stops it is said once, now. With the pane
        // closed no drag starts.
        if !self.pane_open {
            self.alerts.announce(OPEN_THE_PANEL);
        } else if let Wanted::Cannot(why) = self.wanted_from(module, &source) {
            self.alerts.warn(why);
        }
        let (began, level) = (self.began(), self.session.level.clone());
        self.session.pane.expose = Some(ExposeDrag {
            module,
            source,
            level,
            began,
            at,
            ended: !self.pane_open,
            shown: None,
        });
        self.show_drop();
    }

    /// Whether a drop of `drag` can still land: nothing ended it, the pane
    /// is open, and the level and the patch are as they were when it began.
    /// The outline, the ghost, and the drop all ask this.
    fn lands(&self, drag: &ExposeDrag) -> bool {
        !drag.ended && self.pane_open && drag.level == self.session.level && drag.began == self.began()
    }

    /// The patch as it is now, to tell whether it changed during a drag.
    fn began(&self) -> Began {
        Began {
            graph: self.session.controller.revision(),
            scene: self.session.scene.generation(),
        }
    }

    /// The canvas reports that the drag ended with no drop. Only Escape,
    /// which the player chose, is spoken; a lost window or pointer ends
    /// it with no word.
    pub(crate) fn expose_cancel(&mut self, escape: bool) {
        let drag = self.session.pane.expose.take();
        if escape && drag.is_some_and(|drag| !drag.ended) {
            self.alerts.announce(CANCELLED);
        }
    }

    /// Ends the drag with no word, as the pane closes: the release that
    /// follows drops nothing.
    pub(crate) fn end_expose_drag(&mut self) {
        if let Some(drag) = &mut self.session.pane.expose {
            drag.end();
        }
    }

    /// Keeps the drag of the patch that `old` was, ended, as a new patch
    /// replaces it. The canvas goes on sending the drag and then its drop,
    /// which must not expose anything on the new patch.
    pub(crate) fn carry_expose_drag(&mut self, old: Option<ExposeDrag>) {
        self.session.pane.expose = old.map(|mut drag| {
            drag.end();
            drag
        });
    }

    /// The canvas reports a drop of `widgets` of tile `module` at `at`, a
    /// window point, or `None` outside the window.
    pub(crate) fn expose_drop(&mut self, module: u32, widgets: Vec<usize>, at: Option<Point>) {
        self.expose_drop_from(module, &Source::Widgets(widgets), at);
    }

    /// A drop of `source` from tile `module` at `at`, a window point, or
    /// `None` outside the window.
    fn expose_drop_from(&mut self, module: u32, source: &Source, at: Option<Point>) {
        let Some(drag) = self.session.pane.expose.take() else {
            return;
        };
        let ours = drag.module == module && drag.source == *source;
        if !ours || !self.lands(&drag) {
            return;
        }
        let wanted = self.wanted_from(module, source);
        // Said as the drag began.
        if let Wanted::Cannot(_) = wanted {
            return;
        }
        let Some(cell) = at.and_then(|at| self.pane_cell(at)) else {
            self.alerts.announce(NOT_ADDED);
            return;
        };
        match wanted {
            Wanted::Expose { level, member, items } => match self
                .exposed(level, member, items)
                .and_then(|exposed| self.landing(exposed, cell))
            {
                Ok(landing) => self.land_exposed(landing),
                Err(why) => self.alerts.warn(why),
            },
            Wanted::Already(names) => self.show_exposed(&names),
            Wanted::Cannot(_) => {}
        }
    }

    /// What a drop of `source` from tile `module` would expose.
    fn wanted_from(&self, module: u32, source: &Source) -> Wanted {
        match source {
            Source::Widgets(widgets) => self.wanted(module, widgets),
            Source::Row(row) => self.row_wanted(row),
        }
    }

    /// What a drop of `widgets` of tile `module` would expose: the items the
    /// canvas menu's Expose would, on the enclosing surface.
    fn wanted(&self, module: u32, widgets: &[usize]) -> Wanted {
        let mut wants = Wants::default();
        for &widget in widgets {
            let exposures = self.widget_exposures(module, widget);
            let mut outer = exposures.into_iter().filter(|exposure| !exposure.own).peekable();
            if outer.peek().is_none() {
                return Wanted::Cannot(self.cannot_words(module, widget));
            }
            for exposure in outer {
                if let Some(why) = exposure.off() {
                    return Wanted::Cannot(why.to_string());
                }
                for row in &exposure.rows {
                    if !self.want_row(row, &mut wants) {
                        return Wanted::Cannot(self.cannot_words(module, widget));
                    }
                }
            }
        }
        self.wanted_of(wants, || self.cannot_words(module, widgets[0]))
    }

    /// Adds what the Expose button `row` puts on its surface to `wants`.
    /// False when it has nowhere to go.
    fn want_row(&self, row: &crate::inspector::ExposureRow, wants: &mut Wants) -> bool {
        if let Some(name) = &row.name {
            wants.already.push(name.clone());
            return true;
        }
        let found = match &row.display {
            Some(item) => self.display_target(row.module, item),
            None => self
                .exposure_target(row.module, row.index)
                .map(|(level, member, param, label)| (level, member, ItemRef::param(&param), label)),
        };
        let Some((level, member, item, label)) = found else {
            return false;
        };
        wants.target = Some((level, member));
        wants.items.push((item, label));
        true
    }

    /// What `wants` adds up to. Only the surface the pane shows can take
    /// the drop; elsewhere it says `cannot`.
    fn wanted_of(&self, wants: Wants, cannot: impl FnOnce() -> String) -> Wanted {
        match wants.target {
            Some((level, _)) if level != self.session.level => Wanted::Cannot(cannot()),
            Some((level, member)) => Wanted::Expose {
                level,
                member,
                items: wants.items,
            },
            None => Wanted::Already(wants.already),
        }
    }

    /// Why widget `widget` of tile `module` has no Expose button.
    fn cannot_words(&self, module: u32, widget: usize) -> String {
        let node = self.session.controller.graph().node(ModuleId(module));
        let kind = node
            .and_then(|node| node.descriptor.panel.widgets.get(widget))
            .map(|w| &w.kind);
        let what = match kind {
            Some(WidgetKind::Spectrum) => "A spectrum",
            Some(WidgetKind::LevelHistory) => "A level history",
            Some(WidgetKind::XyScope { .. }) => "An XY scope",
            Some(WidgetKind::Grid { .. }) => "A step grid",
            _ => return CANNOT_CONTROL.to_string(),
        };
        format!("{what} cannot be exposed")
    }

    /// The panel cell under window point `at`, in grid units with fractions,
    /// or `None` where `at` is outside the pane's panel area.
    fn pane_cell(&self, at: Point) -> Option<(f32, f32)> {
        let view = self.window_now.pane.as_ref()?;
        if !view.bounds.contains(at) {
            return None;
        }
        let tile = self.session.pane.tile()?;
        let screen = Point::new(at.x - view.bounds.x, at.y - view.bounds.y);
        let world = view.camera.to_world(screen);
        let origin = tile.panel_origin();
        Some(((world.x - origin.x) / GRID, (world.y - origin.y) / GRID))
    }

    /// Exposes `items` on a copy of the hierarchy, where a new item goes:
    /// nothing in the patch changes.
    fn exposed(&self, level: ModulePath, member: u32, items: Vec<(ItemRef, String)>) -> Result<Exposed, String> {
        let graph = self.session.controller.graph();
        let mut copy = self.session.hierarchy.clone();
        let mut parts = Vec::new();
        for (item, _) in &items {
            parts.push(PanelPart::Widget(copy.expose(graph, &level, member, item)?));
        }
        let arranging = copy.arranging(graph, &level).ok_or(PANEL_FULL)?;
        let areas: Vec<_> = (parts.iter())
            .filter_map(|part| arranging.panel().area_of(part, arranging.items()))
            .collect();
        // An item with no place has no room on the panel.
        if areas.len() != parts.len() {
            return Err(PANEL_FULL.to_string());
        }
        Ok(Exposed {
            level,
            member,
            items,
            copy,
            parts,
            block: block(&areas),
        })
    }

    /// Works out where the items of `exposed` land with the centre of their
    /// block at `cell`. The place asked for is moved inside the panel
    /// first, and then the block goes to the nearest free place, as a move
    /// does.
    fn landing(&self, exposed: Exposed, cell: (f32, f32)) -> Result<Landing, String> {
        let Exposed {
            level,
            member,
            items,
            copy,
            parts,
            block:
                Area {
                    x: left,
                    y: top,
                    w: width,
                    h: height,
                },
        } = exposed;
        let graph = self.session.controller.graph();
        let before = (self.session.hierarchy.arranging(graph, &level)).map(|now| now.panel().size);
        let arranging = copy.arranging(graph, &level).ok_or(PANEL_FULL)?;
        let panel = arranging.panel();
        let (x, y) = asked(cell, (width, height));
        let x = x.clamp(0, (panel.size.0 - width).max(0));
        let y = y.clamp(0, (panel.size.1 - height).max(0));
        let arranged =
            arranging
                .change(&parts, &Change::Drag((x - left, y - top)))
                .map_err(|refusal| match refusal {
                    Refusal::NoRoomThere => PANEL_FULL.to_string(),
                    refusal => refusal.to_string(),
                })?;
        let names: Vec<String> = (parts.iter())
            .filter_map(|part| match part {
                PanelPart::Widget(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        let done = Done::of_drop(&arranging, &arranged, &names);
        let mut panel = arranged.panel().clone();
        if let Some(before) = before {
            panel.size = fitted(&panel, arranging.items(), before);
        }
        let placed: Vec<_> = (parts.iter())
            .filter_map(|part| panel.area_of(part, arranging.items()))
            .collect();
        Ok(Landing {
            level,
            member,
            items,
            place: block(&placed),
            panel,
            parts,
            done,
        })
    }

    /// Exposes the items of `landing` and places them, as one step of Undo,
    /// and says so in one message.
    fn land_exposed(&mut self, landing: Landing) {
        self.close_slider_gesture();
        let Landing {
            level,
            member,
            items,
            panel,
            parts,
            place: _,
            done,
        } = landing;
        let surface = (!level.is_root())
            .then(|| self.session.hierarchy.definition_at(&level))
            .flatten()
            .map(|definition| crate::inspector::surface_name(&definition.metadata.name));
        let labels: Vec<&str> = items.iter().map(|(_, label)| label.as_str()).collect();
        self.session.step_name = Some(format!("expose {}", labels.join(" and ")));
        let mut names = Vec::new();
        // A whole grid says what it took over (sub-patches.md, Exposing a
        // whole crossing grid).
        let mut control = None;
        let mut landed = false;
        let words = self.words_of(|app| {
            app.edit(|app| {
                landed = app.change_hierarchy("expose", |h, graph| {
                    for (item, _) in &items {
                        if item.kind == kudelma_patch::ItemKind::Control {
                            let done = h.expose_control(graph, &level, member, &item.name)?;
                            names.push(done.name.clone());
                            control = Some(done);
                        } else {
                            names.push(h.expose(graph, &level, member, item)?);
                        }
                    }
                    h.set_panel(&level, Some(panel));
                    Ok(())
                }) && app.commit();
            });
        });
        self.session.step_name = None;
        if !landed {
            return;
        }
        self.refresh_pane();
        let are = if names.len() > 1 { "are" } else { "is" };
        let names = names.join(" and ");
        let text = match (&control, surface) {
            (Some(control), surface) if items.len() == 1 => {
                crate::levels::controls::exposed_text(control, surface.as_deref())
            }
            (_, Some(surface)) => format!("{names} {are} exposed on {surface}"),
            (_, None) => format!("{names} added to the panel"),
        };
        let text = done.said(&text);
        // In Edit the new widgets are selected and have the keys, and the
        // line ends with where they are, after what came of the change,
        // such as a tile that is now a copy. In Play the focus stays.
        let mut words = words;
        if self.panel_edited() {
            self.session.pane.edit.selected = parts.iter().cloned().collect();
            if let Some(first) = parts.first() {
                self.focus_pane(Some(PaneStop::Edit(EditStop::Item(first.clone()))));
            }
            let place = self.place_text(&parts);
            words = Some(match words {
                Some((words, severity)) => (joined(&words, &place), severity),
                None => (place, Severity::Normal),
            });
        }
        self.say_with(&text, words);
    }

    /// An item that is exposed already is not added again: its widget gets
    /// the focus, where it can have it, and the line says it is there. In
    /// Play a display has no focus, so the line is all there is.
    fn show_exposed(&mut self, names: &[String]) {
        let Some(name) = names.first() else { return };
        let part = PanelPart::Widget(name.clone());
        let line = format!("{name} is on the panel already");
        if self.panel_edited() {
            if self.session.pane.edit.item(&part).is_some() {
                self.session.pane.edit.selected = [part.clone()].into();
                self.focus_pane(Some(PaneStop::Edit(EditStop::Item(part))));
            }
        } else if let Some(control) = self.pane_control_named(name) {
            self.focus_pane(Some(PaneStop::Control(control)));
            // The key help that comes with the focus would hide the line.
            self.session.pane.said_with_focus = Some((control, line.clone()));
        }
        self.alerts.announce(line);
    }

    /// The pane's control that shows the item `name`, while it takes the
    /// keys.
    fn pane_control_named(&self, name: &str) -> Option<(u32, usize)> {
        let pane = &self.session.pane;
        let index = pane.names.iter().position(|shown| shown.as_deref() == Some(name))?;
        pane.controls().into_iter().find(|&(_, widget)| widget == index)
    }
}

/// The corner a block `size` units across asks for with its centre at
/// `cell`, before it is moved inside the panel. Two cells that ask for the
/// same corner get the same place.
fn asked(cell: (f32, f32), size: (i64, i64)) -> (i64, i64) {
    // The cast keeps the value: a panel has at most 64 units a side.
    let corner = |at: f32, side: i64| (at - side as f32 / 2.0).round() as i64;
    (corner(cell.0, size.0), corner(cell.1, size.1))
}

/// The smallest area that holds every one of `areas`.
fn block(areas: &[Area]) -> Area {
    let left = areas.iter().map(|area| area.x).min().unwrap_or(0);
    let top = areas.iter().map(|area| area.y).min().unwrap_or(0);
    let right = areas.iter().map(|area| area.x + area.w).max().unwrap_or(0);
    let bottom = areas.iter().map(|area| area.y + area.h).max().unwrap_or(0);
    Area {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    }
}

/// The size of `panel` after a drop: as large as it was `before` the drop,
/// and only as much larger as its items need. A drop first puts the new
/// widget in a row of its own and then moves it, which can leave the panel
/// larger than it has to be.
fn fitted(panel: &DesignedPanel, items: &[PanelItem], before: (i64, i64)) -> (i64, i64) {
    let ends = (panel.parts(items).iter())
        .filter_map(|part| panel.area_of(part, items))
        .fold(before, |(w, h), area| (w.max(area.x + area.w), h.max(area.y + area.h)));
    (panel.size.0.min(ends.0), panel.size.1.min(ends.1))
}
