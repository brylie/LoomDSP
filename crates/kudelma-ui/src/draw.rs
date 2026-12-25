//! Drawing panels: the composed layout, painted (ui-layer.md, section 5,
//! rule 9).
//!
//! [`Runtime::paint`](crate::Runtime::paint) hands one layer's panels to a
//! [`TextPainter`], in draw order: each root of the layer in view order,
//! then the panels in its slots, each after all of its parent's elements.
//! That is the reverse of the order hit-testing tries them, so the user
//! clicks what they see on top.
//!
//! Inside a panel, elements are painted in tree order, parent before
//! children:
//!
//! - an element with a background or a border paints its box first, under
//!   everything inside it;
//! - a text element paints its text at the top-left of its content box,
//!   inside its border and padding, in its own colour or the panel style's.
//!   A text box taller than its lines keeps its text at the top, as in
//!   flexbox; centring is the parent's alignment;
//! - a text field paints, in a layer cut to its content box, its
//!   selection, then its text slid left by its scroll, then its caret while
//!   it has focus and nothing is selected. The caret is one logical pixel
//!   wide, snapped to whole physical pixels so it stays sharp at any scale,
//!   and steady, so a still window draws nothing;
//! - an element that clips starts a layer cut to its bounds, and ends it
//!   after its last child. The cut is a rectangle, even on round corners;
//! - a scroll container's thumb is painted after its layer ends, so the
//!   content never covers it (section 5, rule 12).
//!
//! Each panel is painted inside a layer cut to its slot, and to every clip
//! around the slot, so what overflows a slot shows nowhere, as it is hit
//! nowhere.
//!
//! The walk paints a whole layer each time it is asked: it runs only for
//! frames that are drawn, and a still window draws none (NFR-PERF-04).

use crate::access::Access;
use crate::app::App;
use crate::element::State;
use crate::field::{FieldState, Fields};
use crate::focus::Focus;
use crate::layout::{Layout, Record, cut};
use crate::paint::{Align, PanelStyle, Quad, TextPainter, TextRun, Vertical};
use crate::pointer::Pointer;
use crate::runtime::Counts;
use crate::view::Layer;
use crate::waker::Waker;
use crate::window::Window;
use kudelma_ui_core::{Color, Point, Rect, Size, TextMeasure, UiId, Vector};

/// The window's panels, lent to a driver's drawing code with the app
/// ([`Runtime::parts`](crate::Runtime::parts)): it lays them out
/// and paints them, with the typesetter it draws text with.
pub struct Panels<'a, A: App> {
    pub(crate) window: &'a mut Window,
    pub(crate) counts: &'a mut Counts,
    pub(crate) size: Size,
    pub(crate) focus: &'a mut Focus,
    pub(crate) pointer: &'a mut Pointer,
    /// The app, for what its elements mean: a click's message.
    pub(crate) app: &'a A,
    /// Posts a message for the next turn and wakes the driver.
    pub(crate) waker: &'a Waker<A::Message>,
    /// Physical pixels per logical pixel, for the caret.
    pub(crate) scale: f32,
    /// The custom elements' state, made, kept, or dropped at each layout.
    pub(crate) customs: &'a mut crate::custom::Customs<A>,
}

/// What painting a panel needs besides its layout: the fields' state,
/// which element has focus, which is hovered and which pressed (for the
/// [`Looks`](crate::Looks) of each), and the window's scale.
pub(crate) struct PaintState<'a> {
    /// The fields' state.
    pub(crate) fields: &'a Fields,
    /// The element with focus.
    pub(crate) focus: Option<&'a UiId>,
    /// The element under the pointer.
    pub(crate) hovered: Option<&'a UiId>,
    /// The element that shows as pressed ([`Panels::shown_pressed`]).
    pub(crate) pressed: Option<&'a UiId>,
    /// Physical pixels per logical pixel.
    pub(crate) scale: f32,
    /// The live value table, which live text elements show.
    pub(crate) live: &'a crate::live::LiveValues,
}

impl PaintState<'_> {
    /// The state `record` is painted in: off when its access is turned
    /// off, whatever else holds; then pressed, then hovered, then normal.
    fn state_of(&self, record: &Record) -> State {
        if record.access.as_ref().is_some_and(Access::is_disabled) {
            return State::Off;
        }
        let Some(id) = record.id.as_ref() else {
            return State::Normal;
        };
        if self.pressed == Some(id) {
            State::Pressed
        } else if self.hovered == Some(id) {
            State::Hovered
        } else {
            State::Normal
        }
    }
}

impl<A: App> Panels<'_, A> {
    /// The focused element when it is one of the runtime's text fields, as
    /// [`Runtime::focused_field`](crate::Runtime::focused_field) gives it,
    /// for a layer that drives the window between turns.
    pub fn focused_field(&self) -> Option<&UiId> {
        self.focus.id().filter(|id| self.window.fields.has(id))
    }

    /// Lays out what changed since the last call, and settles the focus
    /// on what is laid out, as [`Runtime::lay_out`](crate::Runtime::lay_out)
    /// does.
    pub fn lay_out(&mut self, text: &mut dyn TextMeasure) {
        let laid = self.window.lay_out(self.size, text);
        self.counts.panels_laid_out += laid.panels;
        self.counts.elements_laid_out += laid.elements;
        self.customs.settle(self.window.customs(), self.app);
        // An element the layout made or moved builds its nodes again; the
        // app hears of a change on the next turn (section 9, rule 3).
        self.build_custom_nodes_later();
        // A field that takes a waiting focus effect with all of its text
        // selected selects it now, as one already laid out does at once.
        if self.focus.settle(self.window)
            && let (Some(id), Some(now)) = (self.focus.id().cloned(), self.pointer.now)
            && self.window.fields.has(&id)
        {
            let _ = self.window.fields.act(&id, crate::field::FieldAction::SelectAll, now);
        }
        // A reveal scrolls a container in place, which moves the custom
        // elements inside it: settle them again, so their bounds, their
        // GPU viewports, and their nodes follow the scroll.
        let scrolled = self.reveal() | self.reveal_caret();
        if scrolled {
            self.customs.settle(self.window.customs(), self.app);
            self.build_custom_nodes_later();
        }
        self.place_hint(text);
        self.report_focus();
        self.report_hidden_anchors();
        // A custom element the layout moved from under the pointer hears
        // it left, on the next turn, since a layout runs outside one.
        self.report_custom_left();
        self.send_custom_later();
        // A drag source that left the layout ends its drag with a cancel
        // (section 5, rule 20). Here, not in `Runtime::lay_out`, since a
        // window's driver lays out through its panels.
        let window = &*self.window;
        let cancelled = self.pointer.drags.cancel_gone(|id| window.is_laid_out(id));
        if cancelled.is_some() {
            self.report_dragged(cancelled);
        }
    }

    /// Tells the app of each root placed under an element that stopped
    /// showing, scrolled out of view or cut away, once, on the next turn
    /// (section 5, rule 13). Only a settled layout says, since where things
    /// are is known only then. A root whose anchor shows again, or that
    /// leaves the view, is told again when it next hides.
    fn report_hidden_anchors(&mut self) {
        if !self.window.is_settled(self.size) {
            return;
        }
        let hidden = self.window.hidden_anchors();
        for root in hidden.iter().filter(|root| !self.window.anchors_hidden.contains(root)) {
            if let Some(message) = self.app.anchor_hidden(root) {
                self.waker.send(message);
            }
        }
        self.window.anchors_hidden = hidden;
    }

    /// Brings the element a keyboard focus move or a scroll effect named
    /// into view, once the layout is current (section 5, rule 12). Returns
    /// true when a container moved.
    pub(crate) fn reveal(&mut self) -> bool {
        if !self.window.is_settled(self.size) {
            return false;
        }
        let Some(id) = self.window.reveal.take() else {
            return false;
        };
        self.window.scroll_to_show(&id)
    }

    /// Brings a multi-line field's caret into view after an edit or a caret
    /// move in it, or its start or end after Home or End on a Mac
    /// (section 8, rule 7). It runs only right after a layout,
    /// never in the turn of the edit: there the view is not yet rebuilt
    /// with the edit, so a box that grows a line would still have its old
    /// height. The caret's place is read now, from the field as this layout
    /// left it. Returns true when a container moved.
    fn reveal_caret(&mut self) -> bool {
        if !self.window.is_settled(self.size) {
            return false;
        }
        let Some((id, show)) = self.window.caret_reveal.take() else {
            return false;
        };
        match show {
            crate::window::FieldShow::Edge(edge) => self.window.scroll_to_show_edge(&id, edge),
            crate::window::FieldShow::Caret => {
                let Some(caret) = self
                    .window
                    .fields
                    .get(&id)
                    .and_then(crate::field::FieldState::focus_rect)
                else {
                    return false;
                };
                self.window.scroll_to_show_inside(&id, caret)
            }
        }
    }

    /// Finds a named element or visible text in the current layout.
    pub fn locate(&self, id: Option<&UiId>, text: &str) -> Option<Rect> {
        id.and_then(|id| self.window.bounds(id))
            .or_else(|| self.window.text_bounds(text))
    }

    /// Where the element with UI ID `id` is in the current layout, in
    /// logical pixels, as [`Context::bounds`](crate::Context::bounds) gives
    /// it in a turn.
    pub fn bounds(&self, id: &UiId) -> Option<Rect> {
        self.window.bounds(id)
    }

    /// What of the element with UI ID `id` shows in the current layout,
    /// cut by every clip around it, as
    /// [`Context::shown_bounds`](crate::Context::shown_bounds) gives it.
    pub fn shown_bounds(&self, id: &UiId) -> Option<Rect> {
        self.window.shown_bounds(id)
    }

    /// Where the pointer is, in window logical pixels, as the runtime last
    /// heard, or `None` outside the window.
    pub fn pointer(&self) -> Option<Point> {
        self.pointer.at
    }

    /// The window's inside, in logical pixels.
    pub fn size(&self) -> Size {
        self.size
    }

    /// The state of the custom element with UI ID `id`, as its own type
    /// `S`, as [`Context::custom`](crate::Context::custom) reads it in a
    /// turn: for a driver that reads it between turns, such as a script's
    /// pointer finding a target.
    pub fn custom<S: 'static>(&self, id: &UiId) -> Option<&S> {
        let state: &dyn std::any::Any = self.customs.state(id)?;
        state.downcast_ref()
    }

    /// Chooses the hover text to show, from the hovered element and the
    /// focused one in the layers that take input, and lays it out
    /// (section 5, rule 11).
    fn place_hint(&mut self, text: &mut dyn TextMeasure) {
        // A layout may have moved the hovered element out from under a
        // pointer that did not move: it is hovered no more, unless the
        // pointer is on its hover text.
        if let (Some((_, id)), Some(at)) = (&self.pointer.hovered, self.pointer.at) {
            let keeps_hover = self.window.bounds(id).is_some_and(|anchor| {
                anchor.contains(at)
                    || self
                        .window
                        .hint()
                        .is_some_and(|hint| hint.source == *id && hint.keeps(at, anchor))
            });
            if !keeps_hover {
                self.pointer.set_hover(None);
            }
        }
        let input = self.app.input().layer;
        let window = &*self.window;
        let with_text = |id: &UiId| {
            window
                .layer_of(id)
                .filter(|layer| *layer >= input)
                .and_then(|_| window.hover_text_of(id))
                .map(|hover| (id.clone(), hover.to_string()))
        };
        let hovered = self.pointer.hovered.as_ref().and_then(|(_, id)| with_text(id));
        // Only the keyboard's focus shows hover text, as only it shows a
        // ring: a focus left behind by a click is not where the player is.
        let focused = self.focus.id().filter(|_| self.focus.ring).and_then(with_text);
        let chosen = self
            .pointer
            .hint
            .choose(hovered, focused, self.pointer.hover_moves, self.focus.moves);
        let style = self.app.hint_style();
        let shown = chosen.and_then(|(source, hover)| {
            let anchor = self.window.bounds(&source)?;
            // Above everything but a question, and above a question when
            // its element is in one, so the question's panel never covers
            // it.
            let layer = self
                .window
                .layer_of(&source)
                .filter(|layer| *layer == Layer::Question)
                .unwrap_or(Layer::Overlays);
            Some(crate::hint::place(
                source,
                hover,
                anchor,
                self.size,
                &style,
                text,
                layer,
            ))
        });
        self.window.set_hint(shown);
    }

    /// Asks for a turn when the focused element changed since the app was
    /// last told, for a move made outside a turn, by a layout or a press.
    /// That turn tells the app first, through [`App::focus_moved`], before
    /// any message that waits. So the report never goes on the queue, where
    /// a background result that came earlier would run before it and find
    /// the app's copy of the focus behind. A ring alone is no change.
    pub(crate) fn report_focus(&self) {
        if self.focused_part() != self.focus.reported {
            self.waker.nudge();
        }
    }

    /// The app's message for a focus move it has not been told of yet,
    /// marking it told. `None` when nothing moved, or the app does not ask.
    pub(crate) fn focus_report(&mut self) -> Option<A::Message> {
        // On a custom element, a move between the parts inside it is a
        // move too.
        let focused = self.focused_part();
        if focused == self.focus.reported {
            return None;
        }
        self.focus.reported.clone_from(&focused);
        self.app.focus_moved(focused.as_ref())
    }

    /// Paints the panels of `layer`, as
    /// [`Runtime::paint`](crate::Runtime::paint) does.
    ///
    /// # Panics
    ///
    /// In a debug build, if something changed since the last
    /// [`Panels::lay_out`].
    pub fn paint(&mut self, layer: Layer, painter: &mut dyn TextPainter, style: &PanelStyle) {
        debug_assert!(
            self.window.is_settled(self.size),
            "the window changed since it was last laid out: call Runtime::lay_out first"
        );
        let hovered = self.pointer.hovered.as_ref().map(|(_, id)| id.clone());
        let pressed = self.shown_pressed();
        let painted = self.window.paint(
            layer,
            painter,
            style,
            crate::window::Shown {
                focus: self.focus.id(),
                hovered: hovered.as_ref(),
                pressed: pressed.as_ref(),
                scale: self.scale,
            },
            &mut crate::custom::Kept {
                customs: self.customs,
                app: self.app,
            },
        );
        self.counts.panels_painted += painted.panels;
        self.counts.elements_painted += painted.elements;
        // The focus ring, over every panel of the focused element's layer,
        // so a panel painted later in the layer does not cover it, and cut
        // only by the window and the scroll containers around the element,
        // so a part scrolled out of view leaves no ring outside its
        // container (section 6, rule 3; section 5, rule 12).
        if let Some((id, bounds)) = crate::runtime::shown_ring(self.window, self.app, self.focus, self.customs)
            && self.window.layer_of(&id) == Some(layer)
        {
            let whole = Rect::new(Point::ORIGIN, self.size);
            let shows = self.window.ring_clip(&id).map_or(whole, |clip| cut(whole, clip));
            painter.begin_layer(shows);
            // A link that wraps has a ring around its words on each line,
            // not one around both lines and the words between.
            let pieces = self.window.pieces(&id);
            let radius = self.window.radius_of(&id);
            if pieces.is_empty() {
                painter.quad(ring(bounds, radius, style.ring));
            }
            for piece in pieces {
                painter.quad(ring(piece, radius, style.ring));
            }
            painter.end_layer();
        }
        // What an element draws above this layer goes here.
        painter.mark(crate::paint::Mark::LayerEnd(layer));
    }
}

/// The focus ring around an element with `bounds` and corner `radius`: an
/// outline `style.width` wide, `style.offset` outside the bounds, with
/// corners that follow the element's. The outline is drawn inside the
/// quad's box, so the box grows by the offset and the width.
pub(crate) fn ring(bounds: Rect, radius: f32, style: crate::focus::RingStyle) -> Quad {
    let grow = style.offset + style.width;
    Quad {
        relief: Default::default(),
        angle: 0.0,
        rect: Rect::new(
            Point::new(bounds.x - grow, bounds.y - grow),
            Size::new(bounds.width + 2.0 * grow, bounds.height + 2.0 * grow),
        ),
        fill: Color::TRANSPARENT,
        border: style.color,
        border_width: style.width,
        radius: radius + grow,
    }
}

/// What one paint call painted, for the runtime's counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Painted {
    /// Panels painted.
    pub(crate) panels: u64,
    /// Elements in them.
    pub(crate) elements: u64,
}

/// `rect` moved by `by`.
fn moved(rect: Rect, by: Vector) -> Rect {
    Rect::new(rect.position() + by, rect.size())
}

/// True when the record at `ancestor` is around the record at `index`.
fn is_around(records: &[Record], ancestor: usize, index: usize) -> bool {
    let mut at = records[index].parent;
    while let Some(parent) = at {
        if parent == ancestor {
            return true;
        }
        at = records[parent].parent;
    }
    false
}

impl Layout {
    /// Paints the panel with its corner at `origin` in the host, inside
    /// `clip`, there too. Returns how many elements it painted.
    pub(crate) fn paint(
        &self,
        origin: Point,
        clip: Rect,
        painter: &mut dyn TextPainter,
        style: &PanelStyle,
        fields: Option<&PaintState<'_>>,
        customs: &mut dyn crate::custom::PaintCustoms,
    ) -> u64 {
        let by = Vector::new(origin.x, origin.y);
        let records = self.records();
        // The clipping elements whose layers are open, outermost first.
        let mut open: Vec<usize> = Vec::new();
        // Each state look around the record, innermost last: its index,
        // its text colour, its quiet text colour, and how far its body is
        // sunk below where it rests, which its label drops with.
        let mut tints: Vec<(usize, Option<Color>, Option<Color>, f32)> = Vec::new();
        for (index, record) in records.iter().enumerate() {
            while let Some(&clipping) = open.last() {
                if is_around(records, clipping, index) {
                    break;
                }
                open.pop();
                painter.end_layer();
                paint_thumb(&records[clipping], by, painter);
            }
            while let Some(&(tinting, _, _, _)) = tints.last() {
                if is_around(records, tinting, index) {
                    break;
                }
                tints.pop();
            }
            let bounds = moved(record.bounds, by);
            let look = record.look;
            let shown = look.states.map(|states| {
                let state = fields.map_or(State::Normal, |live| live.state_of(record));
                states.of(state)
            });
            if let Some(shown) = shown {
                // A body that rests sunk, as a select's well does, keeps its
                // label where it is: only a press or a light sinks it more.
                let below_rest = (shown.relief.sink - look.relief.sink).max(0.0);
                tints.push((index, shown.text, shown.quiet, below_rest));
            }
            let tint = tints.last().and_then(|(_, colour, _, _)| *colour);
            let quiet_tint = tints.last().and_then(|(_, _, quiet, _)| *quiet);
            // A body pressed in, or lit and so sunk, carries its label and
            // icon down with it: a label left where the raised body had it
            // sits high in the sunk one (visual-system.md, Button roles).
            // The box itself stays: its shade draws the sink.
            let drop = Vector::new(0.0, tints.iter().map(|(_, _, _, sink)| sink).sum());
            if let Some(shadow) = shown.and_then(|shown| shown.shadow).or(look.shadow) {
                painter.shadow(crate::paint::Shadow {
                    rect: Rect::new(bounds.position() + shadow.offset, bounds.size()),
                    radius: look.radius,
                    colour: shadow.colour,
                    blur: shadow.blur,
                });
            }
            if look.draws_box() {
                let (border_width, border) = look.border.unwrap_or((0.0, Color::TRANSPARENT));
                painter.quad(Quad {
                    relief: shown.map_or(look.relief, |shown| shown.relief),
                    angle: 0.0,
                    rect: bounds,
                    fill: shown
                        .and_then(|shown| shown.background)
                        .or(look.background)
                        .unwrap_or(Color::TRANSPARENT),
                    border,
                    border_width,
                    radius: look.radius,
                });
            }
            if let Some(widget) = &record.widget {
                widget.paint(moved(bounds, drop), clip, painter, style);
            }
            if let Some(text) = self.text(index) {
                let content = moved(record.content, by);
                let shifted = moved(content, drop);
                // Its own clip too: a text that clips cuts its own letters.
                let shows = record.inner_clip().map_or(clip, |inner| cut(clip, moved(inner, by)));
                let field = record
                    .id
                    .as_ref()
                    .filter(|_| text.field)
                    .zip(fields)
                    .and_then(|(id, fields)| {
                        let state = fields.fields.get(id)?;
                        Some((state, fields.focus == Some(id), fields.scale))
                    });
                if let Some((state, focused, scale)) = field {
                    paint_field(
                        state,
                        focused,
                        content,
                        cut(shows, content),
                        text,
                        painter,
                        style,
                        scale,
                    );
                    if look.clip {
                        painter.begin_layer(bounds);
                        open.push(index);
                    }
                    continue;
                }
                // A live text shows the table's words, within its sample's
                // room; with none written yet it shows nothing.
                let words = if text.live {
                    let live = record
                        .id
                        .as_ref()
                        .zip(fields)
                        .and_then(|(id, fields)| fields.live.text(id))
                        .unwrap_or("");
                    debug_assert!(
                        painter.measure(live, text.style, None).width
                            <= painter.measure(text.text, text.style, None).width + 0.5,
                        "the live text {live:?} of {:?} is wider than its sample {:?}: keep what the app writes within the sample",
                        record.id,
                        text.text
                    );
                    live
                } else {
                    text.text
                };
                let cut;
                let words = if text.cut {
                    cut = cut_middle(words, text.style, content.width, painter);
                    cut.as_str()
                } else {
                    words
                };
                let run = TextRun {
                    text: words,
                    anchor: shifted.position(),
                    // A wrapping text breaks its lines at the width it was
                    // measured at, so it fits the height it was given.
                    bounds: Size::new(
                        if text.wrap { record.wrap_width } else { content.width },
                        content.height,
                    ),
                    align: Align::Left,
                    vertical: Vertical::Top,
                    style: text.style,
                    wrap: text.wrap,
                    colour: text
                        .colour
                        .or(text.quiet.then_some(quiet_tint.unwrap_or(style.quiet)))
                        .or(tint)
                        .unwrap_or(style.text),
                    clip: shows,
                };
                if text.spans.is_empty() {
                    painter.text(&run);
                } else {
                    painter.text_spans(&run, text.spans);
                }
            }
            // A custom element paints its own, after its box, cut to its
            // bounds and every clip around it (section 9, rule 4).
            if let (Some(kind), Some(id)) = (record.custom, &record.id) {
                let around = record.clip.map_or(clip, |inner| cut(clip, moved(inner, by)));
                painter.begin_layer(cut(around, bounds));
                // A host that draws the element with the GPU cuts here.
                painter.mark(crate::paint::Mark::Custom(id.clone()));
                customs.paint(id, kind, bounds, painter);
                painter.end_layer();
            }
            if look.clip {
                painter.begin_layer(bounds);
                open.push(index);
            }
        }
        for clipping in open.into_iter().rev() {
            painter.end_layer();
            paint_thumb(&records[clipping], by, painter);
        }
        records.len() as u64
    }
}

/// Paints a scroll container's thumb, moved by `by`, when its content
/// overflows: over its own clip's layer, which has ended, so the content
/// never covers it. A record that is no container paints nothing.
fn paint_thumb(record: &Record, by: Vector, painter: &mut dyn TextPainter) {
    let (Some(scroll), Some(thumb)) = (record.scroll, record.thumb()) else {
        return;
    };
    painter.quad(Quad {
        relief: Default::default(),
        angle: 0.0,
        rect: moved(thumb, by),
        fill: scroll.style.thumb,
        border: Color::TRANSPARENT,
        border_width: 0.0,
        radius: scroll.style.radius,
    });
}

/// `value` in logical pixels, moved to the nearest whole physical pixel
/// at `scale`.
fn snap(value: f32, scale: f32) -> f32 {
    (value * scale).round() / scale
}

/// Paints a text field: its selection, its text, and its caret when
/// `focused`, from its editor's layout or, for a single-line field, the
/// painter's own measure where it has one ([`Painter::field_geometry`]), in
/// a layer cut to `shows`, with its text's start at the corner of
/// `content`, slid left by its scroll.
#[expect(
    clippy::too_many_arguments,
    reason = "a field's state, its areas, and the painter, each needed to draw it"
)]
fn paint_field(
    state: &FieldState,
    focused: bool,
    content: Rect,
    shows: Rect,
    text: crate::layout::TextPaint<'_>,
    painter: &mut dyn TextPainter,
    style: &PanelStyle,
    scale: f32,
) {
    let many = state.lines() == crate::field::Lines::Many;
    // A painter with a measure of its own places a single-line field's
    // parts by it; the window's painter keeps the editor's.
    let geometry = (!many)
        .then(|| painter.field_geometry(&state.painted(text.style)))
        .flatten()
        .unwrap_or_else(|| state.geometry());
    let start = Point::new(content.x - geometry.scroll, content.y);
    painter.begin_layer(shows);
    for rect in &geometry.selection {
        painter.quad(Quad {
            relief: Default::default(),
            angle: 0.0,
            rect: Rect::new(Point::new(start.x + rect.x, start.y + rect.y), rect.size()),
            fill: style.selection,
            border: Color::TRANSPARENT,
            border_width: 0.0,
            radius: 0.0,
        });
    }
    // The placeholder, while nothing is typed or being composed. The caret
    // still shows over it, at the start, where typing will go.
    if let Some((hint, colour)) = text
        .placeholder
        .filter(|_| state.text().is_empty() && !state.composing())
    {
        painter.text(&TextRun {
            text: hint,
            anchor: start,
            bounds: Size::new(content.width, content.height),
            align: Align::Left,
            vertical: Vertical::Top,
            style: text.style,
            wrap: false,
            colour,
            clip: shows,
        });
    }
    // A multi-line field's text wraps at the width its editor wraps at, so
    // the letters sit on the lines its caret and selection do (section 8,
    // rule 7); a single-line field's runs on, to scroll inside its box. Its
    // digits are proportional, as its editor sets them (rule 6).
    let whole = [crate::paint::Span {
        len: state.text().len(),
        proportional: true,
        ..Default::default()
    }];
    painter.text_spans(
        &TextRun {
            text: state.text(),
            anchor: start,
            bounds: if many {
                Size::new(state.shown_width(), content.height)
            } else {
                Size::new(geometry.text_width.max(content.width), content.height)
            },
            align: Align::Left,
            vertical: Vertical::Top,
            style: text.style,
            wrap: many,
            colour: style.text,
            clip: shows,
        },
        &whole,
    );
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let width = scale.round().max(1.0) / scale;
    // Text the input method is composing is underlined, as the platforms
    // show it (section 8, rule 4): one line of a physical pixel at the
    // foot of each box it covers, in the text colour.
    for rect in &geometry.preedit {
        painter.quad(Quad {
            relief: Default::default(),
            angle: 0.0,
            rect: Rect::new(
                Point::new(start.x + rect.x, snap(start.y + rect.y + rect.height - width, scale)),
                Size::new(rect.width, width),
            ),
            fill: style.text,
            border: Color::TRANSPARENT,
            border_width: 0.0,
            radius: 0.0,
        });
    }
    if focused && let Some(caret) = geometry.caret {
        painter.quad(Quad {
            relief: Default::default(),
            angle: 0.0,
            rect: Rect::new(
                Point::new(snap(start.x + caret.x, scale), snap(start.y + caret.y, scale)),
                Size::new(width, snap(caret.height, scale)),
            ),
            fill: style.caret,
            border: Color::TRANSPARENT,
            border_width: 0.0,
            radius: 0.0,
        });
    }
    painter.end_layer();
}

#[cfg(test)]
pub(crate) mod tests;

/// What stands for the letters a line cut in the middle leaves out.
pub(crate) const CUT: &str = "…";

/// `words`, with as few letters from their middle swapped for [`CUT`] as
/// makes them fit `width` in `style`: both ends stay, the end a letter
/// longer where the two cannot be even, as a path's last folder matters
/// most. Whole when they fit, and [`CUT`] alone when nothing more does.
pub(crate) fn cut_middle(
    words: &str,
    style: kudelma_ui_core::TextStyle,
    width: f32,
    painter: &mut dyn TextPainter,
) -> String {
    let fits = |text: &str, painter: &mut dyn TextPainter| painter.measure(text, style, None).width <= width + 0.5;
    if fits(words, painter) {
        return words.to_string();
    }
    let letters: Vec<char> = words.chars().collect();
    let with = |kept: usize| {
        let head = kept / 2;
        let tail = kept - head;
        let mut text: String = letters[..head].iter().collect();
        text.push_str(CUT);
        text.extend(&letters[letters.len() - tail..]);
        text
    };
    // The most letters kept that still fit, found by halving: fewer kept
    // is never wider.
    let (mut low, mut high) = (0, letters.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        if fits(&with(mid), painter) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    with(low)
}
