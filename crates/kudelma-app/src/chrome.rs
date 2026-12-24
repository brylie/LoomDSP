//! The window's root panel and the parts around the canvas (ui-layer.md,
//! section 2, the end of the bridge).
//!
//! One root panel, `window`, fills the window and holds, top to bottom, the
//! toolbar's slot, the breadcrumb's (inside a sub-patch only), a row of the
//! canvas's slot and the sidebar's column while it is open, then a 1 px
//! rule and the stats bar's slot. The sidebar has no rule: its tile
//! surface and its shadow mark its edge. The Panel pane's slot, while it
//! is open, and a rule of its own are between the canvas and the column. The canvas is a
//! panel of its own in its slot, one custom element (`canvas.rs`). One root,
//! not one per part, so the window is laid out and hit-tested once, and each
//! part keeps its own panel and UI IDs.

use crate::canvas::View as PatchView;
use crate::{App, Message, style};
use kudelma_ui::{Element, Layer, Length, View};
use kudelma_ui_core::UiId;

/// The root panel around the toolbar, the breadcrumb, and the bar.
pub(crate) fn window_id() -> UiId {
    UiId::panel("window")
}

impl App {
    /// Adds the root panel and every panel in its slots to the runtime's
    /// view.
    pub(crate) fn chrome_panels(&self, view: &mut View) {
        let shape = Shape {
            inside: !self.session.level.is_root(),
            content: if self.inspector_ours() {
                Some(crate::inspector::panel::inspector_id())
            } else if self.matrix_ours() {
                Some(crate::matrix::panel::matrix_id())
            } else {
                self.outline_slot()
            },
            tab: crate::tabs::label(self.right_tab),
            pane: self.pane_open.then(|| self.pane_width()),
            sidebar: self.sidebar_open,
        };
        view.panel_with(window_id(), Layer::Panels, shape, root);
        self.canvas_panel(view);
        self.pane_panel(view);
        self.toolbar_panel(view);
        self.breadcrumb_panel(view);
        self.bar_panel(view);
        self.tabs_panel(view);
        self.sidebar_edge_panel(view);
        self.inspector_panel(view);
        self.outline_panels(view);
        self.matrix_panel(view);
        // The browsers, then Preferences, then the chooser over it, then
        // help, which F1 opens over any of them (help-pages.md), so help
        // draws over them.
        self.browser_panel(view);
        self.patches_panel(view);
        self.preferences_panel(view);
        self.chooser_panel(view);
        self.larger_panel(view);
        self.help_panel(view);
        self.question_panel(view);
        self.menu_panel(view);
    }

    /// True when the canvas holds the keys: the runtime's focus is on the
    /// canvas element, or on a part inside it (ui-layer.md, section 6, rule
    /// 1). It then takes Tab and Shift+Tab first, and walks its tiles, as
    /// the arrow keys move a selected tile.
    pub(crate) fn canvas_has_focus(&self) -> bool {
        self.view_has_focus(PatchView::Canvas)
    }

    /// The runtime's focus, when it is on one of the runtime's parts and
    /// not on the canvas: a field, a button, a row. What a rule reads that
    /// asks whether such a part has the keys.
    pub(crate) fn part_focus(&self) -> Option<&UiId> {
        self.focus.as_ref().filter(|_| !self.canvas_has_focus())
    }

    /// True when the canvas has a part to hold the keys (Brylie's decision,
    /// 2026-11-19): one of its controls has the keyboard, the Outline
    /// follows one of its ports, or a tile is selected.
    pub(crate) fn canvas_has_a_part(&self) -> bool {
        self.a11y.focus_in(PatchView::Canvas).is_some()
            || !self.session.selection.is_empty()
            || self.session.outline.focus_port.is_some()
    }

    /// Keeps the canvas holding the runtime's focus exactly while it has a
    /// part to hold the keys, after an update that moves no focus itself,
    /// however the part came or went: Tab from nothing, a selection, the
    /// Outline, a screen reader's Focus, Escape. With a part and nothing
    /// focused, the canvas takes the focus, as the latest input would, so a
    /// press shows no ring. With no part, it lets the focus go, so Shift+Tab
    /// from nothing reaches the runtime's last stop, as before (ui-layer.md,
    /// section 6, rule 2). Only with nothing open over the canvas: under a
    /// panel the focus is the panel's, and the runtime gives it back when
    /// the panel closes. A focus effect of the update's own comes first, as
    /// does one that waits for a layout (a question's first answer, before
    /// it is laid out), or Tab's step from a menu that closes, which goes on
    /// from the stop the menu opened over, and the next update looks again.
    pub(crate) fn canvas_takes_focus(
        &self,
        effects: kudelma_ui::Effects<Message>,
        cx: &kudelma_ui::Context<'_, Message>,
    ) -> kudelma_ui::Effects<Message> {
        use crate::input_owner::InputOwner;
        let moves = effects.iter().any(|effect| {
            matches!(
                effect,
                kudelma_ui::Effect::Focus { .. }
                    | kudelma_ui::Effect::FocusAsInput(_)
                    | kudelma_ui::Effect::AfterDraw(Message::FocusStep { .. })
            )
        });
        if moves || cx.focus_waits() || !matches!(self.input_owner(), InputOwner::Canvas) {
            return effects;
        }
        match (self.canvas_has_a_part(), self.focus.as_ref()) {
            (true, None) => effects.and(kudelma_ui::Effects::focus_as_input(crate::canvas::canvas_id())),
            (false, Some(_)) if self.canvas_has_focus() => effects.and(kudelma_ui::Effects::unfocus()),
            _ => effects,
        }
    }

    /// Tab from a menu, which closed and gave the keys back to what opened
    /// it: on from there, as Tab on it goes (section 6, rule 8). The toolbar
    /// is one stop, and the Panel pane has an order of its own; from
    /// anything else it is the runtime's next stop.
    pub(crate) fn step_from_menu(&mut self, back: bool) {
        use kudelma_ui::{Effects, TabStep};
        // The pane's controls are no stop of the runtime's, which would
        // start again from the window's first.
        if self.view_has_focus(crate::canvas::View::Pane) {
            return self.tab_in_pane(back);
        }
        let header = self.header_stops();
        let from = (self.focus.clone()).filter(|id| header.contains(id) || self.toolbar_stops().contains(id));
        let Some(from) = from else {
            return self.effect(Effects::focus_step(back));
        };
        match self.tab_from(&from, None, back) {
            TabStep::To(stop) => self.effect(Effects::focus(stop)),
            TabStep::Leave => self.effect(Effects::unfocus()),
            TabStep::Send(message) => {
                self.effect(Effects::unfocus());
                self.post(message);
            }
        }
    }

    /// Every focus stop of the runtime's: each toolbar button, the
    /// breadcrumb's entries, then the bar's. A screen reader's Focus can
    /// reach any of them; Tab meets the toolbar as one stop
    /// ([`Self::top_stops`]).
    pub(crate) fn our_stops(&self) -> Vec<UiId> {
        let mut stops = self.question_stops();
        stops.extend(self.help_stops());
        stops.extend(self.larger_stops());
        stops.extend(self.chooser_stops());
        stops.extend(self.browser_stops());
        stops.extend(self.patches_stops());
        stops.extend(self.patches_tags());
        stops.extend(self.preferences_stops());
        stops.extend(self.menu_stops());
        stops.extend(self.toolbar_stops());
        stops.extend(self.breadcrumb_stops());
        stops.extend(self.header_stops());
        stops.extend(self.tabs_stops());
        stops.extend(self.inspector_stops());
        stops.extend(self.inspector_tags());
        stops.extend(self.outline_stops());
        stops.extend(self.matrix_stops());
        stops.extend(self.matrix_cells());
        stops.extend(self.bar_stops());
        stops
    }

    /// Where Tab goes from the runtime's stop `from` (ui-layer.md, section
    /// 6, rule 3, from row 2; Brylie's decisions of 2026-11-18 and
    /// 2026-11-19). The toolbar is one stop (the WAI-ARIA toolbar
    /// pattern): Tab into it lands on [`Self::toolbar_entry`], and Tab from
    /// any of its buttons leaves it. Forward out of the top run, the key
    /// goes on to the canvas, which takes it as Tab from nothing. Back from
    /// the top run's first stop, to the bar's last, and forward from the
    /// bar's last, to the top run's first: the order wraps. Back from the
    /// bar's first stop, to patch info's last field. `next` is the stop
    /// after `from` in the runtime's reading order, which inside the bar is
    /// where Tab goes.
    pub(crate) fn tab_from(&self, from: &UiId, next: Option<&UiId>, back: bool) -> kudelma_ui::TabStep<Message> {
        use kudelma_ui::TabStep;
        // The question keeps Tab among its answers, wrapping at both ends
        // (section 6, rule 6, step 2; the WAI-ARIA dialog pattern).
        // As a Move, which wraps and takes the focus along, so Tab from a
        // script, which reaches the question as its key, gives the same.
        if self.question_stops().contains(from) {
            let by = if back { -1 } else { 1 };
            return TabStep::Send(Message::Question(crate::question::Message::Move(by)));
        }
        // Tab stays inside help, wrapping at both ends (the WAI-ARIA modal
        // dialog pattern; help-pages.md, Keys, links, and focus).
        if self.help_stops().contains(from) {
            return self
                .help_next_stop(Some(from), back)
                .map_or(TabStep::Leave, TabStep::To);
        }
        // Tab from the larger view's Close or list goes to the dialog's
        // next stop, its widget included (the WAI-ARIA modal dialog
        // pattern).
        if let Some(step) = self.larger_tab(from, back) {
            return step;
        }
        // The browser's search field is its dialog's only stop, so Tab and
        // Shift+Tab stay on it (module-browser.md, Focus and Tab; the
        // WAI-ARIA modal dialog pattern).
        if self.browser_stops().contains(from) {
            return TabStep::To(from.clone());
        }
        // Tab loops inside Your patches, the tags as one stop
        // (patch-metadata.md, Keys; the WAI-ARIA modal dialog and toolbar
        // patterns).
        if let Some(to) = self.patches_next_stop(from, back) {
            return TabStep::To(to);
        }
        // Tab stays inside the licence chooser, wrapping at both ends (the
        // WAI-ARIA modal dialog pattern; patch-metadata.md, Keys).
        if let Some(to) = self.chooser_tab(from, next, back) {
            return TabStep::To(to);
        }
        // Tab stays inside Preferences, wrapping at both ends (the WAI-ARIA
        // modal dialog pattern; preferences.md, Keys and focus).
        if from.is_under(&crate::settings::preferences_id()) {
            return self
                .preferences_next_stop(from, back)
                .map_or(TabStep::Leave, TabStep::To);
        }
        // Tab on a menu item closes the menu and moves on from what opened
        // it (the WAI-ARIA menu pattern; section 6, rule 8).
        if self.menu_stops().contains(from) {
            return TabStep::Send(Message::MenuTab { back });
        }
        if let Some(step) = self.tab_from_header(from, back) {
            return step;
        }
        let (top, bar) = (self.top_stops(), self.bar_stops());
        let to = |stop: Option<&UiId>| stop.map_or(TabStep::Leave, |stop| TabStep::To(stop.clone()));
        // The tab list is one stop before its panel (the WAI-ARIA Tabs
        // pattern): Tab goes into the open panel, and Shift+Tab back into
        // the Panel pane, on its last control, or the canvas, on its last
        // tile, as reading order has it (Brylie's decision, 2026-11-29).
        // With neither, to the top run's last stop.
        if self.tabs_stops().contains(from) {
            return if back {
                self.tab_to_pane(true)
                    .or_else(|| self.enter_canvas(true))
                    .unwrap_or_else(|| to(top.last().or(bar.last())))
            } else {
                self.tab_into_panel(next)
            };
        }
        // The inspector's column, while the runtime draws it (plan 3.2,
        // row 4d): between the canvas and the bar in reading order.
        if let Some(step) = self.inspector_next_stop(from, back) {
            return step;
        }
        // The matrix, its grid one stop (plan 3.2, row 4e).
        if let Some(step) = self.matrix_next_stop(from, back) {
            return step;
        }
        // The Outline's tree is one stop, its current row, as is the jump
        // list's list: Tab goes on to the bar, or round to the top run, and
        // Shift+Tab back to the tab list, as from the column's other panels.
        let outline = self.outline_stops();
        if outline.contains(from) {
            return if back {
                to(self.tabs_stops().first().or(top.last()))
            } else {
                to(bar.first().or(top.first()))
            };
        }
        let column = if self.matrix_owns() {
            self.matrix_stops()
        } else if self.outline_slot().is_some() {
            outline
        } else {
            self.inspector_stops()
        };
        // A module's, an unknown module's, or a slot's rows have no list of
        // stops of the app's: Tab follows the runtime's reading order among
        // them, and past either end leaves the column as patch info does.
        // A step onto the toolbar lands on its one stop.
        if self.inspector_owns() && from.is_under(&crate::inspector::panel::inspector_id()) {
            let toolbar = self.toolbar_stops();
            let step = match next {
                Some(stop) if toolbar.contains(stop) => to(self.toolbar_entry().as_ref()),
                Some(stop) => TabStep::To(stop.clone()),
                None if back => to(bar.last().or(top.last())),
                None => to(bar.first().or(top.first())),
            };
            return step;
        }
        let rows = self.inspector_owns() && column.is_empty();
        // Any toolbar button stands for the toolbar's one stop.
        let toolbar = self.toolbar_stops();
        let entry = self.toolbar_entry();
        let from = match &entry {
            Some(entry) if toolbar.contains(from) => entry,
            _ => from,
        };
        if let Some(at) = top.iter().position(|stop| stop == from) {
            if back {
                at.checked_sub(1).map_or_else(
                    || {
                        if rows && bar.is_empty() {
                            // The last stop before the bar in reading
                            // order: the rows' last.
                            to(self.rows_last_stop().as_ref())
                        } else {
                            to(bar.last().or(column.last()))
                        }
                    },
                    |at| to(top.get(at)),
                )
            } else {
                // Out of the top run, into the canvas on its first tile, as
                // Tab from nothing; with no tile, on to the Panel pane, or
                // the tab list.
                top.get(at + 1).map_or_else(
                    || {
                        self.enter_canvas(false)
                            .or_else(|| self.tab_to_pane(false))
                            .unwrap_or_else(|| to(self.tabs_stops().first()))
                    },
                    |stop| TabStep::To(stop.clone()),
                )
            }
        } else if bar.contains(from) && !back && bar.last() == Some(from) {
            to(top.first())
        } else if bar.contains(from) && back && bar.first() == Some(from) {
            if let Some(last) = column.last() {
                TabStep::To(last.clone())
            } else if rows {
                to(next)
            } else if self.fields_among_ours() {
                TabStep::Send(Message::EnterFields { backwards: true })
            } else {
                TabStep::Leave
            }
        } else {
            to(next)
        }
    }

    /// Tab into the canvas from outside it: on its first tile in reading
    /// order, or its last when `back`, as Tab from nothing lands. The tile
    /// is selected on the next turn, and the canvas then takes the focus
    /// (`App::canvas_takes_focus`). `None` with no tile.
    pub(crate) fn enter_canvas(&self, back: bool) -> Option<kudelma_ui::TabStep<Message>> {
        let order = self.session.scene.reading_order();
        let tile = if back { order.last() } else { order.first() }?;
        Some(kudelma_ui::TabStep::Send(Message::Canvas(
            kudelma_canvas::CanvasEvent::SelectByKey(tile.id),
        )))
    }

    /// Where the focus goes when the canvas lets Tab go past its last
    /// tile, or Shift+Tab (`back`) past its first: on in the window's
    /// reading order, to the Panel pane or the right column's tab list, or
    /// back to the top run's last stop (Brylie's decision, 2026-11-29). The
    /// selection stays, so the column still shows the tile.
    pub(crate) fn tab_out_of_canvas(&mut self, back: bool) {
        self.session.outline.leave_canvas(None);
        if !back && self.enter_pane(false) {
            return;
        }
        let (top, bar) = (self.top_stops(), self.bar_stops());
        let stop = if back {
            top.last().or(bar.last()).cloned()
        } else {
            self.tabs_stops().first().or(bar.first()).or(top.first()).cloned()
        };
        if let Some(stop) = stop {
            self.effect(kudelma_ui::Effects::focus(stop));
        }
    }

    /// The last of the runtime's stops in a module's, an unknown module's,
    /// or a slot's rows, in reading order, as the window last laid them
    /// out (`window_now.rs`): the app keeps no list of its own for them.
    fn rows_last_stop(&self) -> Option<UiId> {
        let column = crate::inspector::panel::inspector_id();
        self.window_now
            .stops
            .iter()
            .rev()
            .find(|stop| stop.is_under(&column))
            .cloned()
    }

    /// The top run's stops as Tab meets them: the toolbar as one stop, its
    /// [`Self::toolbar_entry`], then, inside a sub-patch, the breadcrumb's
    /// entries, one stop each, since a breadcrumb is a list of links, not
    /// a toolbar.
    pub(crate) fn top_stops(&self) -> Vec<UiId> {
        let mut stops: Vec<UiId> = self.toolbar_entry().into_iter().collect();
        stops.extend(self.breadcrumb_stops());
        stops
    }

    /// The toolbar button Tab and Ctrl+Tab enter the toolbar on: the one
    /// last focused in this level while it is still turned on, otherwise
    /// the first turned-on button. `None` when every button is off.
    pub(crate) fn toolbar_entry(&self) -> Option<UiId> {
        let stops = self.toolbar_stops();
        self.session
            .outline
            .last_toolbar
            .clone()
            .filter(|id| stops.contains(id))
            .or_else(|| stops.into_iter().next())
    }
}

/// What the root's slots are: the breadcrumb's is there `inside` a
/// sub-patch, the Panel pane's while it is open, and the right column's
/// content slot holds the panel the runtime draws there: the inspector, the
/// matrix, the Outline's tree, or the jump list.
#[derive(Debug, Clone, PartialEq)]
struct Shape {
    inside: bool,
    content: Option<UiId>,
    /// The open tab's label, which names the tab panel around the content.
    tab: &'static str,
    /// The Panel pane's width, while it is open.
    pane: Option<f32>,
    /// True while the sidebar is open: the column is laid out only then.
    sidebar: bool,
}

/// The root: the toolbar's slot, the breadcrumb's inside a sub-patch, the
/// canvas's slot, a rule over the bar, and the bar's slot. The sidebar's
/// column is at the right edge: the tabs' slot, then the content's slot,
/// which holds the open tab's panel. The rules are 1 px in the edge colour.
fn root(shape: &Shape) -> Element {
    let slot = |id: UiId, height: f32| Element::slot(id).width(Length::FILL).height(Length::Fixed(height));
    let mut parts = vec![slot(crate::toolbar::toolbar_id(), style::TOOLBAR_HEIGHT)];
    if shape.inside {
        parts.push(slot(crate::breadcrumb::breadcrumb_id(), style::BREADCRUMB_HEIGHT));
    }
    // The canvas is a panel of its own in this slot (`canvas.rs`).
    let canvas = Element::slot(crate::canvas::canvas_id())
        .width(Length::FILL)
        .height(Length::FILL)
        .min_width(0.0)
        .min_height(0.0);
    let rule = |width: Length, height: Length| Element::space(width, height).background(style::EDGE);
    let content = if let Some(panel) = shape.content.clone() {
        // The open tab's content, in a tab panel named by its tab, which
        // the open tab says it controls (the WAI-ARIA Tabs pattern). A slot
        // says nothing itself, so the panel around it is a column of its
        // own (`crate::tabs::content_id`).
        Element::column([Element::slot(panel)
            .width(Length::FILL)
            .height(Length::FILL)
            .min_height(0.0)])
        .width(Length::FILL)
        .height(Length::FILL)
        .min_height(0.0)
        .key("content")
        .access(kudelma_ui::access::Access::new(
            kudelma_ui::access::Role::TabPanel,
            shape.tab,
        ))
    } else {
        Element::space(Length::FILL, Length::FILL)
    };
    // On the tile's surface, with no line at its edge (visual-system.md,
    // The sidebar). Its shadow is drawn over what is beside it by a panel
    // of its own (`sidebar::edge_panel`).
    let column = Element::column([slot(crate::tabs::tabs_id(), style::RIGHT_TABS_HEIGHT), content])
        .width(Length::Fixed(style::RIGHT_COLUMN_WIDTH))
        .height(Length::FILL)
        .background(style::SIDEBAR_FILL);
    let upright = || rule(Length::Fixed(style::RULE), Length::FILL);
    // The sidebar's shadow falls on the part beside it, drawn by a slot
    // over that part's right edge, after it.
    let shaded = |part: Element| {
        if !shape.sidebar {
            return part;
        }
        let edge = Element::slot(crate::sidebar::edge_id())
            .width(Length::Fixed(style::SIDEBAR_SHADOW_REACH))
            .height(Length::FILL);
        Element::stack([
            part,
            Element::row([Element::space(Length::FILL, Length::FILL), edge])
                .width(Length::FILL)
                .height(Length::FILL),
        ])
        .width(Length::FILL)
        .height(Length::FILL)
        .min_width(0.0)
        .min_height(0.0)
    };
    let mut row = Vec::new();
    if let Some(width) = shape.pane {
        // The Panel pane, between the canvas and the column (`pane.rs`).
        let pane = Element::slot(crate::pane::surface_id())
            .width(Length::Fixed(width))
            .height(Length::FILL)
            .min_height(0.0);
        row.extend([canvas, upright(), shaded(pane).width(Length::Fixed(width))]);
    } else {
        row.push(shaded(canvas));
    }
    // The sidebar, at the right edge while it is open (`sidebar.rs`).
    if shape.sidebar {
        row.push(column);
    }
    parts.push(Element::row(row).width(Length::FILL).height(Length::FILL));
    // No line above the status bar: its tone sets it apart (visual-system.md,
    // Status bar).
    parts.push(slot(crate::stats_bar::stats_id(), style::STATS_BAR_HEIGHT));
    Element::column(parts).width(Length::FILL).height(Length::FILL)
}
