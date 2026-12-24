//! Elements: the tree a panel builds from its model (ui-layer.md, section 4).
//!
//! A panel describes what it shows as a tree of [`Element`]s: rows,
//! columns, stacks, text, and empty space. The tree is built again each
//! time the panel's model changes, and laid out by [`Layout`](crate::Layout).
//!
//! An element that must be found again (to hit it, focus it, or name it in
//! the accessibility tree) gets a key with [`Element::key`]. Its UI ID is
//! the panel's key, then the keys of the keyed elements around it, then its
//! own. An element with no key adds nothing to the path, so wrapping a part
//! in another row never changes its ID. Keys in a list that can change come
//! from what each row shows, never from its position (section 4, rule 3).
//!
//! # Sizes
//!
//! Sizes follow flexbox's defaults, not another toolkit's (decision of
//! 2026-11-14). [`Length`] sets only what it names:
//!
//! - [`Length::Fill`] grows by its share of the space left after every
//!   item's content, so two fill items with different content can end up
//!   of different sizes. Across a row (its height) it stretches to the
//!   row's height.
//! - [`Length::Shrink`] takes its content's size, and shrinks to its
//!   narrowest content when the row is too short.
//! - [`Length::Fixed`] takes that size when there is room, and shrinks too
//!   when there is not, down to its narrowest content.
//!
//! An item never shrinks below its narrowest content (its longest word, or
//! its widest fixed child). Across a row, an item with no alignment set
//! stretches to the row's height, as in flexbox.
//!
//! # Look
//!
//! An element may draw a box: a [`background`](Element::background), a
//! [`border`](Element::border), and a [`radius`](Element::radius). A border
//! takes room, as CSS's does with border-box sizing: the content sits
//! inside the border, then inside the padding. An element that
//! [`clip`](Element::clip)s cuts what is inside it to its bounds, a
//! rectangle even when its corners are round. Text draws in its
//! [`colour`](Element::colour), or in the panel style's text colour
//! ([`PanelStyle`](crate::paint::PanelStyle)).
//!
//! # Rich text
//!
//! [`Element::rich`] is one wrapping paragraph made of [`Inline`] pieces,
//! each in its own weight, face, and colour. A piece that is a link is a
//! part of its own: keyed, a focus stop, hit where its words are, with a
//! ring around them, and its own node for a screen reader. Its place comes
//! from where the paragraph sets its words, one rectangle per line it is
//! on, so a link that wraps is hit on both lines and nowhere between.

use crate::access::Access;
use crate::field::FieldBlock;
use crate::flow::Flow;
pub(crate) use crate::kind::Kind;
use crate::text::TextBlock;
use kudelma_ui_core::{Color, Face, IdKey, Key, Point, Span, TextStyle, UiId, Weight};
use std::num::NonZeroU16;
use std::ops::Range;

/// How large an element is along one axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    /// Grow by this many shares of the space left over. Along the cross
    /// axis of a row or column, and in a stack, it stretches to fill. A
    /// share is never 0, which would silently mean [`Length::Shrink`].
    Fill(NonZeroU16),
    /// The size of the content.
    Shrink,
    /// This many logical pixels when there is room.
    Fixed(f32),
}

impl Length {
    /// One share of the space left over, the usual fill.
    pub const FILL: Self = Self::Fill(NonZeroU16::MIN);

    /// `shares` shares of the space left over.
    ///
    /// # Panics
    ///
    /// If `shares` is 0, at compile time where it is a constant.
    pub const fn fill(shares: u16) -> Self {
        match NonZeroU16::new(shares) {
            Some(shares) => Self::Fill(shares),
            None => panic!("a fill length has at least one share"),
        }
    }
}

/// Where children sit along one axis of their container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// At the start: the left, or the top.
    Start,
    /// In the middle.
    Center,
    /// At the end: the right, or the bottom.
    End,
}

/// Space inside an element's edges, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Padding {
    /// Above the content.
    pub top: f32,
    /// Right of the content.
    pub right: f32,
    /// Below the content.
    pub bottom: f32,
    /// Left of the content.
    pub left: f32,
}

impl Padding {
    /// The same space on every side.
    pub const fn all(space: f32) -> Self {
        Self {
            top: space,
            right: space,
            bottom: space,
            left: space,
        }
    }

    /// `vertical` above and below, `horizontal` left and right.
    pub const fn symmetric(vertical: f32, horizontal: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }
}

impl From<f32> for Padding {
    fn from(space: f32) -> Self {
        Self::all(space)
    }
}

/// How an element is drawn, besides its text: the box it draws and
/// whether it clips. The default draws nothing and clips nothing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Look {
    /// The colour inside the box.
    pub(crate) background: Option<Color>,
    /// The width and colour of the outline, inside the box's edge.
    pub(crate) border: Option<(f32, Color)>,
    /// The radius of the box's corners.
    pub(crate) radius: f32,
    /// What is inside is cut to the element's bounds.
    pub(crate) clip: bool,
    /// Its look in each state, for an element that can be pressed: chosen
    /// when it is painted, so a hover or a press redraws it without
    /// building its panel again.
    pub(crate) states: Option<Looks>,
    /// A soft shadow under its box (section 5, rule 15).
    pub(crate) shadow: Option<ShadowStyle>,
    /// How its box stands when it has no state looks: flat, raised, or
    /// sunk (visual-system.md, Surfaces).
    pub(crate) relief: crate::paint::Relief,
}

/// A soft shadow under an element's box, from an app's token (section 5,
/// rule 15): its colour, how far it is moved from the box, and how wide
/// its edge fades.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowStyle {
    /// Its colour, alpha included.
    pub colour: Color,
    /// How far it is moved from the box, in logical pixels.
    pub offset: kudelma_ui_core::Vector,
    /// How wide its edge fades, in logical pixels.
    pub blur: f32,
}

impl Look {
    /// True when the element draws a box.
    pub(crate) fn draws_box(&self) -> bool {
        self.background.is_some() || self.border.is_some() || self.states.is_some()
    }

    /// The border's width, or 0.
    pub(crate) fn border_width(&self) -> f32 {
        self.border.map_or(0.0, |(width, _)| width)
    }
}

/// How a scroll container looks and moves (ui-layer.md, section 5, rule
/// 12). The app fills it from its style tokens, so `kudelma-ui` chooses no
/// size or colour of its own. It is given with the container, not at
/// paint, because layout needs it first: the gutter the bar takes and the
/// room the focus ring keeps are part of where the content goes.
///
/// The bar is a thumb on the right, drawn whenever the content is taller
/// than the container. No track is drawn: the panel behind it is the
/// track, so the thumb's colour needs a contrast of 3:1 or more against it
/// (WCAG 2.2, SC 1.4.11).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollStyle {
    /// The thumb's width, in logical pixels.
    pub width: f32,
    /// The room between the thumb and the container's edges.
    pub inset: f32,
    /// The radius of the thumb's corners.
    pub radius: f32,
    /// The thumb's colour.
    pub thumb: Color,
    /// How far the focus ring reaches outside an element: its offset and
    /// its width. The content keeps this much room on every side inside
    /// the clip, so a focused element at the edge keeps its whole ring.
    pub ring: f32,
    /// One line of the panel's body text, in logical pixels: the up and
    /// down arrows move this far, and a wheel's line three times this.
    pub line: f32,
    /// The shortest the thumb gets, so a long content still has a thumb a
    /// pointer can grab.
    pub min_thumb: f32,
    /// The room past the focus ring that a focus move leaves in view
    /// (section 5, rule 12).
    pub spare: f32,
}

impl ScrollStyle {
    /// The width the container keeps for the bar at its right: the thumb
    /// and the room on both sides of it. The content is laid out beside
    /// it, never under it.
    pub(crate) fn gutter(&self) -> f32 {
        self.width + 2.0 * self.inset
    }
}

/// The fill and the text colour of an element in one state, part of its
/// [`Looks`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StateLook {
    /// The fill inside its box, or none.
    pub background: Option<Color>,
    /// The colour of the text inside it that sets none of its own. `None`
    /// leaves it to the panel style's text colour.
    pub text: Option<Color>,
    /// The colour of the quiet text inside it ([`Element::quiet`]). `None`
    /// leaves it to the panel style's quiet colour. A highlighted menu row
    /// sets it, as quiet text on the row's raised fill is too faint to
    /// read (visual-system.md, Menus).
    pub quiet: Option<Color>,
    /// How its box stands: raised while it waits to be pressed, sunk while
    /// it is held or on (visual-system.md, Surfaces).
    pub relief: crate::paint::Relief,
    /// The soft shadow under it in this state, which a pressed button
    /// loses as it sinks. `None` keeps the element's own.
    pub shadow: Option<ShadowStyle>,
}

/// How an element that can be pressed looks in each state (visual-system.md,
/// Role tokens): the app fills it from its style tokens, so `kudelma-ui`
/// chooses no colour of its own.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Looks {
    /// Neither hovered nor pressed, and turned on.
    pub normal: StateLook,
    /// The pointer is over it.
    pub hovered: StateLook,
    /// A press on it is held with the pointer over it, or Space is held
    /// on it.
    pub pressed: StateLook,
    /// It is turned off.
    pub off: StateLook,
}

/// Which of its [`Looks`] an element shows when it is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    /// Neither hovered nor pressed.
    Normal,
    /// The pointer is over it.
    Hovered,
    /// A press on it is held.
    Pressed,
    /// Turned off.
    Off,
}

impl Looks {
    /// Its look in `state`.
    pub(crate) fn of(&self, state: State) -> StateLook {
        match state {
            State::Normal => self.normal,
            State::Hovered => self.hovered,
            State::Pressed => self.pressed,
            State::Off => self.off,
        }
    }
}

/// The size of a check box's box, or a menu item's mark, and the room
/// between it and its label, in logical pixels, which the host gives from
/// its style tokens (ui-layer.md, section 5, rule 17).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkSize {
    /// The mark's or the box's size.
    pub size: f32,
    /// The room between it and its label.
    pub gap: f32,
}

/// Where an overlay's root panel goes (ui-layer.md, section 5, rule 13),
/// in place of filling the window from its top-left corner.
#[derive(Debug, Clone, PartialEq)]
pub enum Placement {
    /// Its top-left corner at this point in the window.
    At(Point),
    /// Under the element with this UI ID, in another panel, its left edge
    /// at that element's, read from the layout already made.
    Under(UiId),
    /// As [`Placement::Under`] an element, but never over it: it is cut to
    /// the room down to `gap` above another, or to the window's bottom edge
    /// when that one is not there, so a scroll container inside it shrinks
    /// and scrolls.
    Below {
        /// The element it goes under.
        under: UiId,
        /// The element it stops above.
        above: UiId,
        /// The room left between the two, in logical pixels.
        gap: f32,
    },
    /// Centred in the window, for a panel that belongs to no one place.
    Centred,
    /// Beside the element with this UI ID, in another panel: a submenu
    /// beside its item. Its left edge is `inset` past the element's right
    /// edge and its top `inset` above the element's top, so with its own
    /// padding as `inset` its first row is level with the element and its
    /// edge meets the menu's. When it does not fit at the right, it goes
    /// as far to the left of the element instead.
    Beside {
        /// The element it goes beside.
        of: UiId,
        /// How far out from the element's box it goes.
        inset: f32,
    },
}

/// A link inside a rich text: the bytes of the text it covers, and what
/// it is as a part of its own.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Link {
    /// Its bytes in the paragraph's text.
    pub(crate) range: Range<usize>,
    /// Its key, under the paragraph's UI ID, or the one around it.
    pub(crate) key: IdKey,
    /// What it is to a screen reader.
    pub(crate) access: Access,
}

/// One piece of an [`Element::rich`] paragraph: some words, how they
/// differ from the paragraph's style, and, for a link, what the link is.
#[derive(Debug, Clone, PartialEq)]
pub struct Inline {
    text: String,
    span: Span,
    link: Option<(IdKey, Access)>,
}

impl Inline {
    /// `text` in the paragraph's own style.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            span: Span::default(),
            link: None,
        }
    }

    /// Bold letters.
    #[must_use]
    pub fn bold(mut self) -> Self {
        self.span.weight = Weight::Bold;
        self
    }

    /// The monospace face, for code.
    #[must_use]
    pub fn mono(mut self) -> Self {
        self.span.face = Face::Mono;
        self
    }

    /// Letters in `colour`, not the paragraph's.
    #[must_use]
    pub fn colour(mut self, colour: Color) -> Self {
        self.span.colour = Some(colour);
        self
    }

    /// A line under the letters, in their colour.
    #[must_use]
    pub fn underline(mut self) -> Self {
        self.span.underline = true;
        self
    }

    /// Makes the piece a link keyed `key`: a focus stop of its own, with
    /// `access` as its node (a `Role::Link` that offers Click). Its look
    /// is the app's to set, with [`colour`](Self::colour) and
    /// [`underline`](Self::underline), so the words show they are a link
    /// by more than colour (WCAG 2.2, SC 1.4.1).
    #[must_use]
    pub fn link(mut self, key: impl Into<IdKey>, access: Access) -> Self {
        self.link = Some((key.into(), access));
        self
    }
}

/// One node of a panel's tree. Build it with [`Element::row`],
/// [`Element::column`], [`Element::stack`], [`Element::text`], or
/// [`Element::space`], then set what differs from the defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub(crate) kind: Kind,
    pub(crate) bound_text: Option<IdKey>,
    pub(crate) bound_description: Option<IdKey>,
    pub(crate) key: Option<IdKey>,
    pub(crate) width: Length,
    pub(crate) height: Length,
    pub(crate) min: (Option<f32>, Option<f32>),
    pub(crate) max: (Option<f32>, Option<f32>),
    /// A fill size that shares its parent's room from nothing, not from its
    /// content ([`Element::even`]).
    pub(crate) even: bool,
    pub(crate) padding: Padding,
    pub(crate) spacing: f32,
    pub(crate) align_x: Option<Align>,
    pub(crate) align_y: Option<Align>,
    pub(crate) wrap: bool,
    pub(crate) opaque: bool,
    pub(crate) look: Look,
    pub(crate) focusable: bool,
    /// A focus stop while turned off too ([`Element::focusable_while_off`]).
    pub(crate) focusable_while_off: bool,
    /// A focus stop that Tab and Shift+Tab pass over ([`Element::focus_target`]).
    pub(crate) skipped_by_tab: bool,
    pub(crate) access: Option<Access>,
    /// What the panel is to a screen reader, on its root ([`Element::panel_node`]).
    pub(crate) panel_access: Option<Access>,
    pub(crate) hover: Option<String>,
    /// For a scroll container, the focus stop whose unused scroll keys move
    /// it ([`Element::keys_from`]).
    pub(crate) keys_from: Option<UiId>,
    /// The stop's unused scroll keys move it ([`Element::scrolls_from`]).
    pub(crate) scrolls_from_keys: bool,
    pub(crate) keys_first: Vec<Key>,
    /// For a scroll container, it is never a focus stop, even with no stop
    /// inside: a select's open list, whose select keeps the focus.
    pub(crate) passive: bool,
    /// The app hears the pointer moving onto it ([`Element::reports_hover`]).
    pub(crate) reports_hover: bool,
    /// The app hears a right press on it, or a screen reader's
    /// ShowContextMenu ([`Element::context_menu`]).
    pub(crate) context_menu: bool,
    /// A left press and a move drag it out ([`Element::drag_source`]).
    pub(crate) drag_source: bool,
    pub(crate) children: Vec<Element>,
    /// Where a root panel goes; `None` fills the window. Only a panel's
    /// root reads it.
    pub(crate) placement: Option<Placement>,
    /// A root panel hears a press outside it (section 5, rule 14). Only a
    /// panel's root reads it.
    pub(crate) closes_outside: bool,
}

impl Element {
    /// An element of `kind` with every default: shrink to content, no key.
    fn new(kind: Kind, children: Vec<Element>) -> Self {
        Self {
            kind,
            bound_text: None,
            bound_description: None,
            key: None,
            width: Length::Shrink,
            height: Length::Shrink,
            min: (None, None),
            max: (None, None),
            even: false,
            padding: Padding::default(),
            spacing: 0.0,
            align_x: None,
            align_y: None,
            wrap: false,
            opaque: false,
            look: Look::default(),
            focusable: false,
            focusable_while_off: false,
            skipped_by_tab: false,
            access: None,
            panel_access: None,
            hover: None,
            keys_from: None,
            scrolls_from_keys: false,
            keys_first: Vec::new(),
            passive: false,
            reports_hover: false,
            context_menu: false,
            drag_source: false,
            children,
            placement: None,
            closes_outside: false,
        }
    }

    /// `children` side by side, left to right.
    pub fn row(children: impl IntoIterator<Item = Element>) -> Self {
        Self::new(Kind::Flow(Flow::Row), children.into_iter().collect())
    }

    /// `children` one under another, top to bottom.
    pub fn column(children: impl IntoIterator<Item = Element>) -> Self {
        Self::new(Kind::Flow(Flow::Column), children.into_iter().collect())
    }

    /// `children` on top of each other, each laid out in the whole stack,
    /// the last on top. The stack is as large as its largest child.
    pub fn stack(children: impl IntoIterator<Item = Element>) -> Self {
        Self::new(Kind::Flow(Flow::Stack), children.into_iter().collect())
    }

    /// A piece of text whose words move while audio plays, such as a load
    /// reading: they come from the runtime's live value table, by this
    /// element's UI ID, which the app writes with
    /// [`Effects::live_text`](crate::Effects::live_text) (ui-layer.md, section
    /// 3, rule 7). A new value repaints it and rebuilds no panel. Its size is
    /// `sample`'s, the widest text it shows, so a new value never moves what
    /// is around it: the app keeps what it writes within the sample, and a
    /// debug build checks. Its node's value is the table's text too. It
    /// needs a key.
    pub fn live_text(sample: impl Into<String>, style: TextStyle) -> Self {
        let mut element = Self::text(sample, style);
        if let Kind::Text(TextBlock { live, .. }) = &mut element.kind {
            *live = true;
        }
        element
    }

    /// Words from a text entry in the panel's model ([`crate::View::panel_with_texts`]).
    /// Layout measures the actual words. This binding needs no UI ID and
    /// does not change which element receives clicks.
    pub fn bound_text(key: impl Into<IdKey>, style: TextStyle) -> Self {
        let mut element = Self::text("", style);
        element.bound_text = Some(key.into());
        element
    }

    /// Reads this element's accessibility description from a text entry in
    /// the panel's model, so it can share the words of a visible label.
    pub fn described_by_text(mut self, key: impl Into<IdKey>) -> Self {
        self.bound_description = Some(key.into());
        self
    }

    /// Describes the element's node as `words`, beside the name and the
    /// value its kind gives it, as a select's. It needs a node already.
    #[must_use]
    pub fn described(mut self, words: impl Into<String>) -> Self {
        debug_assert!(self.access.is_some(), "an element with no node has no description");
        self.access = self.access.take().map(|access| access.description(words));
        self
    }

    /// `text`, set in `style`, on one line.
    pub fn text(text: impl Into<String>, style: TextStyle) -> Self {
        Self::new(
            Kind::Text(TextBlock {
                text: text.into(),
                spans: Vec::new(),
                links: Vec::new(),
                style,
                wrap: false,
                colour: None,
                quiet: false,
                live: false,
                cut: false,
            }),
            Vec::new(),
        )
    }

    /// One paragraph made of `pieces`, set in `style` where a piece sets
    /// nothing else, breaking its lines between words to fit the width it
    /// gets. Each link among the pieces is a part of its own, keyed under
    /// this element's UI ID, or under the one around it when this element
    /// has no key.
    pub fn rich(pieces: impl IntoIterator<Item = Inline>, style: TextStyle) -> Self {
        let mut text = String::new();
        let mut spans = Vec::new();
        let mut links = Vec::new();
        for piece in pieces {
            let start = text.len();
            text.push_str(&piece.text);
            spans.push(Span {
                len: piece.text.len(),
                ..piece.span
            });
            if let Some((key, access)) = piece.link {
                links.push(Link {
                    range: start..text.len(),
                    key,
                    access,
                });
            }
        }
        Self::new(
            Kind::Text(TextBlock {
                text,
                spans,
                links,
                style,
                wrap: true,
                colour: None,
                quiet: false,
                live: false,
                cut: false,
            }),
            Vec::new(),
        )
    }

    /// A single-line text field showing `text`, the text the app holds,
    /// set in `style`. It is a focus stop, unless it is turned off, and a
    /// screen reader meets it as a text input: give it its name with
    /// [`Element::access`] and `Role::TextInput`. It needs a key.
    ///
    /// The field edits in place and tells the app each change through
    /// [`App::field_event`](crate::App::field_event). The text stays the
    /// app's: whenever a layout shows a text other than the field's, the
    /// field takes it, so an edit the app does not take goes back
    /// (ui-layer.md, section 8, rule 2).
    ///
    /// `caret_margin` is how far inside its box, in logical pixels, its
    /// caret stays when its text slides, so the caret never sits on the
    /// field's edge (section 8, rule 7). The host gives it from its tokens,
    /// as it gives a check box its [`MarkSize`](crate::MarkSize), so no
    /// field is built without one.
    pub fn field(text: impl Into<String>, style: TextStyle, caret_margin: f32) -> Self {
        let mut field = Self::new(
            Kind::Field(FieldBlock {
                text: text.into(),
                style,
                many: false,
                placeholder: None,
                caret_margin,
            }),
            Vec::new(),
        );
        field.focusable = true;
        field.look.clip = true;
        field
    }

    /// A multi-line text field showing `text`, the text the app holds, set
    /// in `style` (ui-layer.md, section 8, rule 7). It is a field in every
    /// other way: a focus stop, edited in place, telling the app each
    /// change through [`App::field_event`](crate::App::field_event), and
    /// taking the app's text at each layout. Give it its name with
    /// [`Element::access`] and `Role::TextInput`; a screen reader meets it
    /// as a multi-line text input. It needs a key.
    ///
    /// It wraps to its width and grows with its lines, so give it a width
    /// and leave its height to shrink. Enter inserts a line break, Tab
    /// leaves it, and the arrow keys move by line. A pasted text keeps its
    /// line breaks. It never commits: only focus leaving it ends editing.
    /// `caret_margin` is as for [`Element::field`].
    pub fn text_area(text: impl Into<String>, style: TextStyle, caret_margin: f32) -> Self {
        let mut area = Self::new(
            Kind::Field(FieldBlock {
                text: text.into(),
                style,
                many: true,
                placeholder: None,
                caret_margin,
            }),
            Vec::new(),
        );
        area.focusable = true;
        area.look.clip = true;
        area
    }

    /// A scroll container showing `child`, laid out at its own height,
    /// through a window as tall as the container, cut to it (ui-layer.md,
    /// section 5, rule 12). The wheel and the thumb scroll it, and so does
    /// focus moving to an element inside that is out of view. The content
    /// keeps `style.ring` of room on every side, so no ring inside is cut.
    ///
    /// The offset is the runtime's, kept by the container's UI ID across
    /// rebuilds, so it needs a key. It is a scroll view to a screen reader:
    /// give it a name with [`Element::access`] and `Role::ScrollView`. A
    /// container whose content has no focus stop is a stop itself, so a
    /// keyboard user can scroll it. Its own sizes size it: give it a fixed
    /// or filling height, or it grows to its child and never scrolls.
    pub fn scroll(child: Element, style: ScrollStyle) -> Self {
        let room = Self::new(Kind::Flow(Flow::Column), vec![child]).padding(style.ring);
        let mut scroll = Self::new(Kind::Scroll(style), vec![room]);
        scroll.look.clip = true;
        scroll
    }

    /// For a scroll container, takes its keys from the focus stop `stop` in
    /// the same panel, such as a search field above a list of results
    /// (ui-layer.md, section 5, rule 12). The container is then never a
    /// stop itself, even with no stop inside, so Tab does not stop twice
    /// for one list. It takes no scroll key itself: the app drives it from
    /// that stop's keys, by moving its highlight and asking for the row
    /// with `Effects::scroll_into_view`, as the APG combobox pattern does.
    /// [`Element::scrolls_from`] is the other kind. `stop` must be a focus stop of
    /// the panel when it is laid out; a debug build panics when it is not.
    /// Other elements take no keys this way, so a debug build panics on one.
    pub fn keys_from(mut self, stop: UiId) -> Self {
        if !matches!(self.kind, Kind::Scroll(_)) {
            debug_assert!(false, "only a scroll container takes its keys from a stop");
            return self;
        }
        self.keys_from = Some(stop);
        self
    }

    /// For a scroll container, as [`Element::keys_from`], and a scroll key
    /// the stop `stop` leaves unused also moves it, as it would move a
    /// container around the stop (ui-layer.md, section 6, rule 6, step 3):
    /// help's body scrolls from its Close button, which sits above it, so a
    /// keyboard user can read on without first tabbing to a link (WCAG 2.2,
    /// SC 2.1.1).
    #[must_use]
    pub fn scrolls_from(mut self, stop: UiId) -> Self {
        self = self.keys_from(stop);
        self.scrolls_from_keys = self.keys_from.is_some();
        self
    }

    /// The mark of a check box alone, `size` across, for a menu's
    /// checkable item (`menuitemcheckbox`), whose row is the menu item.
    pub fn check_mark(on: bool, size: f32) -> Self {
        Self::new(Kind::CheckMark(on), Vec::new())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
    }

    /// A slider showing `slider`'s position, from 0 to 1 along its travel
    /// (ui-layer.md, section 5, rule 16): a 4 px track and a 14 px round
    /// thumb, filling the width it gets. It is a focus stop, unless it is
    /// turned off, and takes the WAI-ARIA slider pattern's keys (section 6,
    /// rule 10). A drag, a double-click, a key, and a screen reader's
    /// Increment and Decrement reach the app through
    /// [`App::slid`](crate::App::slid); the app keeps the position, and the
    /// one it shows at the next layout wins.
    ///
    /// It needs a key, and a node the app gives with [`Element::access`]:
    /// `Role::Slider`, named by its parameter, with the parameter's own
    /// value and range, offering Increment, Decrement, and SetValue
    /// (section 7, rule 30). The runtime carries out Increment and
    /// Decrement; SetValue, in the parameter's units, goes to the app.
    pub fn slider(slider: crate::slider::Slider) -> Self {
        let mut element = Self::new(Kind::Slider(slider), Vec::new())
            .width(Length::FILL)
            .height(Length::Fixed(slider.look().target));
        element.focusable = true;
        element
    }

    /// A number box showing `number`'s value as `text`, set in `style`
    /// (panel-widgets.md, Number): the text centred in a box the app
    /// styles, with a background, a relief, padding, and a least height. It
    /// is a focus stop. A drag up or down, a double-click's reset, a key,
    /// and a screen reader's Increment and Decrement reach the app through
    /// [`App::slid`](crate::App::slid), as a slider's do; typing and a
    /// still click through [`App::typing`](crate::App::typing).
    ///
    /// It needs a key, and a node the app gives with [`Element::access`]:
    /// `Role::SpinButton` for a whole number, `Role::Slider` for a
    /// continuous one, named by its parameter, with the parameter's own
    /// value and range, offering Increment, Decrement, and SetValue.
    pub fn number_box(number: crate::number_box::NumberBox, text: impl Into<String>, style: TextStyle) -> Self {
        let mut element = Self::new(Kind::NumberBox(number), vec![Self::text(text, style)])
            .align_x(crate::Align::Center)
            .align_y(crate::Align::Center);
        element.focusable = true;
        element
    }

    /// A check box named `label`, set in `style`, checked when `on`
    /// (ui-layer.md, section 5, rule 17): a box `mark.size` across beside
    /// its label, `mark.gap` from it, with its edge when off and filled
    /// with its check mark when on, in the panel style's check box look
    /// (`PanelStyle::check`). A press on the box or the label toggles it and takes no
    /// focus; Space toggles it when it has focus (section 6, rule 11). Each
    /// toggle reaches the app as [`App::clicked`](crate::App::clicked) on
    /// the next turn, and a screen reader's Click through
    /// [`App::accessibility_event`](crate::App::accessibility_event), as a
    /// button's does. The app keeps whether it is on. It needs a key.
    pub fn checkbox(label: impl Into<String>, style: TextStyle, on: bool, mark: MarkSize) -> Self {
        let label = label.into();
        let (size, gap) = (mark.size, mark.gap);
        // The box sits on the middle of the label's first line.
        let lift = ((style.size * style.line_height - size) / 2.0).max(0.0);
        let mark = Self::new(Kind::CheckMark(on), Vec::new())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size));
        let mark = Self::column([mark]).padding(Padding {
            top: lift,
            ..Padding::default()
        });
        let words = Self::column([Self::text(label.clone(), style)]);
        let mut checkbox = Self::new(Kind::Flow(Flow::CheckBox), vec![mark, words]);
        checkbox.spacing = gap;
        checkbox.focusable = true;
        checkbox.access = Some(
            Access::new(crate::access::Role::CheckBox, label)
                .value(crate::access::Value::On(on))
                .action(crate::access::Action::Click),
        );
        checkbox
    }

    /// A select showing `select`'s chosen option (ui-layer.md, section 5,
    /// rule 18): a box with the chosen label and a mark that says it opens,
    /// filling the width it gets. It is a focus stop, unless it has no
    /// options, and takes the WAI-ARIA select-only combobox pattern's keys
    /// (section 6, rule 12). Its open list is the runtime's. A choice
    /// reaches the app through [`App::chose`](crate::App::chose); the app
    /// keeps it, and the one it shows at the next layout wins. Its node is
    /// a combo box named by `select`'s name (section 7, rule 32). It needs
    /// a key.
    pub fn select(select: crate::select::Select) -> Self {
        let style = select.style;
        let access = select.access();
        let children = crate::select::select_children(&select);
        let mut element = Self::new(Kind::Select(Box::new(select)), children)
            .width(Length::FILL)
            .spacing(style.mark_gap)
            .padding(Padding {
                top: style.padding_y,
                bottom: style.padding_y,
                left: style.padding_x,
                right: style.padding_x,
            })
            .background(style.background)
            .border(style.border_width, style.border)
            .relief(style.relief)
            .radius(style.radius);
        // Under the pointer its well lightens a step; pressed, it stays so.
        if let Some(hovered) = style.hovered {
            let state = |background| crate::element::StateLook {
                background: Some(background),
                relief: style.relief,
                ..crate::element::StateLook::default()
            };
            element = element.looks(Looks {
                normal: state(style.background),
                hovered: state(hovered),
                pressed: state(hovered),
                off: state(style.background),
            });
        }
        element.focusable = true;
        element.access = Some(access);
        element
    }

    /// A vector icon, `size` logical pixels square, in `look` (ui-layer.md,
    /// section 8, rule 11). It has no node of its own: an icon always sits
    /// beside the word it stands for, which a screen reader reads, so the
    /// icon is decorative, as WAI-ARIA's `presentation` role makes an image
    /// whose meaning the text beside it already gives.
    ///
    /// A tight row cannot shrink it: the icon is rasterised from its width,
    /// so it keeps its size as its least.
    pub fn icon(look: IconLook, size: f32) -> Self {
        Self::new(Kind::Icon(look), Vec::new())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .min_width(size)
            .min_height(size)
    }

    /// A fixed box `width` by `height` logical pixels in which `quads` are
    /// painted, each placed from the box's top left corner, turned as it
    /// says: a mark the host draws from its own shapes, such as a jack
    /// (ui-layer.md, section 8, rule 11). It has no node: the words beside
    /// it say what it shows.
    /// Like an icon, a tight row cannot shrink it.
    pub fn drawing(quads: Vec<crate::paint::Quad>, width: f32, height: f32) -> Self {
        Self::new(Kind::Drawing(quads), Vec::new())
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .min_width(width)
            .min_height(height)
    }

    /// A menu item's mark, `size` square, in `colour`: a tick for a
    /// checked item, or a dot for the chosen radio item of a group, and empty
    /// space of the same size when `on` is false, so every label in the
    /// menu starts at one place. The item's row carries its role and its
    /// checked state; the mark only draws.
    pub fn menu_mark(radio: bool, on: bool, colour: Color, size: f32) -> Self {
        if !on {
            return Self::space(Length::Fixed(size), Length::Fixed(size));
        }
        let glyph = if radio {
            crate::glyph::Glyph::Dot(colour)
        } else {
            crate::glyph::Glyph::Tick(colour)
        };
        Self::glyph(glyph, size)
    }

    /// A drawn mark, `size` square.
    pub(crate) fn glyph(glyph: crate::glyph::Glyph, size: f32) -> Self {
        Self::new(Kind::Glyph(glyph), Vec::new())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
    }

    /// For a scroll container: never a focus stop, even with no stop
    /// inside, for a list whose keys come from an element in another
    /// panel, as a select's open list does.
    pub(crate) fn passive(mut self) -> Self {
        self.passive = true;
        self
    }

    /// For a text field: `text` shown in `colour` while the field is empty
    /// and nothing is being composed in it, as a hint of what to type. It
    /// is not the field's value, and a screen reader hears it as the
    /// field's placeholder, after its name (`set_placeholder`). Its colour
    /// is the app's, which must reach 4.5:1 against the field (WCAG 2.2,
    /// SC 1.4.3), since it is text to read. On any other element it does
    /// nothing.
    #[must_use]
    pub fn placeholder(mut self, text: impl Into<String>, colour: Color) -> Self {
        if let Kind::Field(FieldBlock { placeholder, .. }) = &mut self.kind {
            *placeholder = Some((text.into(), colour));
        }
        self
    }

    /// Empty space, `width` by `height`.
    pub fn space(width: Length, height: Length) -> Self {
        Self::new(Kind::Flow(Flow::Space), Vec::new())
            .width(width)
            .height(height)
    }

    /// The place of the panel keyed `panel`, which is laid out inside it
    /// (ui-layer.md, section 5, rule 8). Its own sizes size it. Filling or
    /// fixed, the parent alone sizes it; shrinking, it asks the panel how
    /// large it is. It has no UI ID of its own: what is in it is the
    /// other panel's.
    pub fn slot(panel: UiId) -> Self {
        Self::new(Kind::Slot(panel), Vec::new())
    }

    /// A custom element of `kind`: a box the app fills, whose state the
    /// runtime keeps by its UI ID (ui-layer.md, section 9). It has no
    /// children and is sized like an empty space, so give it a width and a
    /// height. The first layout that finds it asks the app for its state
    /// ([`App::make_custom`](crate::App::make_custom)).
    ///
    /// # Panics
    ///
    /// In a debug build, when the panel is laid out, if it has no key: its
    /// state is kept by its UI ID.
    pub fn custom(kind: crate::CustomKind) -> Self {
        Self::new(Kind::Custom(kind), Vec::new())
    }

    /// Names the element, so it can be found again across rebuilds.
    pub fn key(mut self, key: impl Into<IdKey>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Its width.
    pub fn width(mut self, width: Length) -> Self {
        self.width = width;
        self
    }

    /// Its height.
    pub fn height(mut self, height: Length) -> Self {
        self.height = height;
        self
    }

    /// Shares its parent's room evenly with the other fill sizes that do,
    /// whatever its content: a fill size grows from nothing, not from its
    /// content's size, though never under its least size. Two even sides
    /// round a middle part keep the middle part in the middle, as a bar's
    /// sides keep its centre button centred.
    pub fn even(mut self) -> Self {
        self.even = true;
        self
    }

    /// The narrowest it may get.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min.0 = Some(width);
        self
    }

    /// The shortest it may get.
    pub fn min_height(mut self, height: f32) -> Self {
        self.min.1 = Some(height);
        self
    }

    /// The widest it may get.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max.0 = Some(width);
        self
    }

    /// The tallest it may get.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max.1 = Some(height);
        self
    }

    /// Space inside its edges.
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// Space between its children, and between the lines of a wrapping
    /// row.
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// Where its children sit from left to right. Unset, a row packs them
    /// at the start, and a column and a stack stretch them.
    pub fn align_x(mut self, align: Align) -> Self {
        self.align_x = Some(align);
        self
    }

    /// Where its children sit from top to bottom. Unset, a column packs
    /// them at the start, and a row and a stack stretch them.
    pub fn align_y(mut self, align: Align) -> Self {
        self.align_y = Some(align);
        self
    }

    /// For a row or a column, starts a new line when the children do not
    /// fit. For text, breaks lines between words to fit the width it gets.
    pub fn wrap(mut self) -> Self {
        if let Kind::Text(TextBlock { wrap, .. }) = &mut self.kind {
            *wrap = true;
        } else {
            self.wrap = true;
        }
        self
    }

    /// For one line of text: when its box is narrower than it, its middle
    /// gives way to "…", measured, so its start and its end stay seen, as
    /// a folder's path does in a menu (visual-system.md, Submenus). It can
    /// shrink to the "…" alone, so it never widens what holds it. Other
    /// elements have no letters, so a debug build panics on one.
    #[must_use]
    pub fn cut_middle(mut self) -> Self {
        match &mut self.kind {
            Kind::Text(TextBlock { cut, wrap: false, .. }) => *cut = true,
            _ => debug_assert!(false, "only one line of text is cut in the middle"),
        }
        self
    }

    /// For a text made from pieces ([`Element::rich`]): keeps it on one
    /// line, as [`Element::text`] is, so a box narrower than it cuts it
    /// rather than breaking its lines, while each piece keeps its own look,
    /// such as a bold word at its start (ui-layer.md, section 8, rule 10).
    /// On any other element it does nothing.
    #[must_use]
    pub fn rich_line(mut self) -> Self {
        if let Kind::Text(TextBlock { wrap, .. }) = &mut self.kind {
            *wrap = false;
        }
        self
    }

    /// Draws a box of `colour` over its bounds, under its children.
    pub fn background(mut self, colour: Color) -> Self {
        self.look.background = Some(colour);
        self
    }

    /// Draws an outline `width` wide, inside its bounds. The outline takes
    /// room: what is inside sits within it, then within the padding.
    pub fn border(mut self, width: f32, colour: Color) -> Self {
        self.look.border = Some((width, colour));
        self
    }

    /// Rounds the corners of its box by `radius`.
    pub fn radius(mut self, radius: f32) -> Self {
        self.look.radius = radius;
        self
    }

    /// Cuts what is inside it to its bounds, when drawn and when hit. The
    /// cut is a rectangle, even when the corners are round: a GPU scissor
    /// cannot round.
    pub fn clip(mut self) -> Self {
        self.look.clip = true;
        self
    }

    /// Its look in each state: a button's, chosen when it is painted
    /// (visual-system.md, Role tokens). Off when its access says it is
    /// turned off, whatever else holds; otherwise pressed while a press
    /// on it is held with the pointer over it, or while Space is held on
    /// it; otherwise hovered while the pointer is over it; otherwise
    /// normal. Its box takes the state's fill, over any
    /// [`background`](Self::background), and the text inside that sets
    /// no colour takes the state's. The focus ring is drawn over whichever
    /// shows. Only an element with a key is ever hovered or pressed.
    pub fn looks(mut self, looks: Looks) -> Self {
        self.look.states = Some(looks);
        self
    }

    /// For text, the colour of its letters. Unset, it is the panel style's
    /// text colour. Other elements have no letters, so a debug build panics
    /// on one.
    pub fn colour(mut self, colour: Color) -> Self {
        match &mut self.kind {
            Kind::Text(TextBlock { colour: set, .. }) => *set = Some(colour),
            _ => debug_assert!(false, "only text has a colour"),
        }
        self
    }

    /// For text, quiet letters: the panel style's quiet colour, or the
    /// quiet colour of the state look around it ([`StateLook::quiet`]), so
    /// a key beside a menu item's label reads on the item's highlight too.
    /// Other elements have no letters, so a debug build panics on one.
    pub fn quiet(mut self) -> Self {
        match &mut self.kind {
            Kind::Text(TextBlock { quiet, .. }) => *quiet = true,
            _ => debug_assert!(false, "only text can be quiet"),
        }
        self
    }

    /// Its hover text (ui-layer.md, section 5, rule 11): shown by the
    /// runtime while the pointer is over it or it has the focus, and its
    /// node's description when its access sets none (section 7, rule 23).
    /// Only an element with a key has it.
    pub fn hover_text(mut self, text: impl Into<String>) -> Self {
        self.hover = Some(text.into());
        self
    }

    /// Takes `keys` before the focused element inside it (ui-layer.md,
    /// section 6, rule 6, step 2b): while the focus is on it or inside it,
    /// a press of one of these keys goes to
    /// [`App::panel_key`](crate::App::panel_key) with this element's UI ID
    /// first, and a key the app answers `None` for goes on to the focused
    /// element as before. A browser's list keys over its search field are
    /// the case it is for: in WAI-ARIA's combobox, Up and Down move the
    /// list's highlight and never the caret. The nearest such element
    /// around the focus that names the key is asked, in the focus's own
    /// panel. Tab is never taken this way. It needs a key.
    #[must_use]
    pub fn takes_first(mut self, keys: impl IntoIterator<Item = Key>) -> Self {
        self.keys_first = keys.into_iter().filter(|key| *key != Key::Tab).collect();
        self
    }

    /// Tells the app when the pointer moves onto it, through
    /// [`App::hovered`](crate::App::hovered) on the next turn (ui-layer.md,
    /// section 3, rule 4): for an element whose hover means something to
    /// the app, such as a list's row, where it moves the highlight. Hover
    /// stays widget state for every other element. It needs a key.
    #[must_use]
    pub fn reports_hover(mut self) -> Self {
        self.reports_hover = true;
        self
    }

    /// Gives it a context menu that the app opens (ui-layer.md, section 5,
    /// rule 19): a right press on it, or a screen reader's ShowContextMenu
    /// on its node, reaches [`App::context_menu`](crate::App::context_menu)
    /// on the next turn. Its node offers ShowContextMenu. It needs a key.
    #[must_use]
    pub fn context_menu(mut self) -> Self {
        self.context_menu = true;
        self
    }

    /// Makes it a drag source (ui-layer.md, section 5, rule 20): a left
    /// press on it and a move past the click slop start a drag that holds
    /// the pointer until the release, and the app hears it through
    /// [`App::dragged`](crate::App::dragged) on the next turn. A press with
    /// no such move stays a click. It adds nothing to its node: the way
    /// with no drag is the app's (WCAG 2.2, SC 2.5.7). It needs a key. On
    /// an element that takes the press itself, a custom element, a slider,
    /// or a select, it does nothing: the press is that element's.
    #[must_use]
    pub fn drag_source(mut self) -> Self {
        self.drag_source = true;
        self
    }

    /// Makes it a focus stop: Tab and Shift+Tab reach it, a press on it
    /// focuses it, and its node offers the Focus action (ui-layer.md,
    /// section 6). Focus is by UI ID, so it needs a key.
    ///
    /// # Panics
    ///
    /// In a debug build, when the panel is laid out, if it has no key.
    pub fn focusable(mut self) -> Self {
        self.focusable = true;
        self
    }

    /// As [`Element::focusable`], but Tab and Shift+Tab pass over it, as an
    /// HTML element with `tabindex="-1"` is passed over: a press, a focus
    /// effect, or a screen reader's Focus focuses it, and the keys reach
    /// it as any focused element's (ui-layer.md, section 6, rule 2). For an
    /// element Tab reaches some other way, as the patch canvas is reached
    /// as the window's home element ([`App::home`](crate::App::home)).
    pub fn focus_target(mut self) -> Self {
        self.focusable = true;
        self.skipped_by_tab = true;
        self
    }

    /// As [`Element::focusable`], and still a focus stop while its node is
    /// turned off, for a menu item or a button (ui-layer.md, section 6,
    /// rule 2; the APG's "Focusability of disabled controls"): its node says
    /// it is off and offers Focus alone, and Enter, Space, and a click do
    /// nothing. Any other role is skipped while off.
    pub fn focusable_while_off(mut self) -> Self {
        self.focusable = true;
        self.focusable_while_off = true;
        self
    }

    /// What it is to a screen reader: its node comes from this element, so
    /// the node and the box laid out cannot disagree (section 7, rule 1).
    /// A node needs a UI ID, so it needs a key.
    ///
    /// # Panics
    ///
    /// In a debug build, when the panel is laid out, if it has no key or
    /// `access` breaks section 7, rule 2 ([`Access::problem`]).
    pub fn access(mut self, access: Access) -> Self {
        self.access = Some(access);
        self
    }

    /// Says what the panel this element is the root of is, to a screen
    /// reader: one node with the panel's own UI ID and bounds, around every
    /// node of the panel and of the panels in its slots (section 7, the
    /// role table's "Panel"). The toolbar is a toolbar named "Toolbar", a
    /// dialog a modal dialog named by its title. The element itself stays
    /// keyless, so it takes no pointer and no focus. Set it on the root
    /// only; anywhere else it is not read.
    pub fn panel_node(mut self, access: Access) -> Self {
        self.panel_access = Some(access);
        self
    }

    /// Takes the pointer where it covers, even where no keyed element is,
    /// so nothing under it is hit: a panel over the layer below.
    pub fn opaque(mut self) -> Self {
        self.opaque = true;
        self
    }

    /// Casts a soft shadow under the element's box, drawn first and cut
    /// only by its panel's clip (section 5, rule 15).
    pub fn shadow(mut self, shadow: ShadowStyle) -> Self {
        self.look.shadow = Some(shadow);
        self
    }

    /// Raises or sinks the element's box: raised for a part to press, sunk
    /// for one to read or fill in (visual-system.md, Surfaces). States set
    /// by [`Self::looks`] set their own.
    pub fn relief(mut self, relief: crate::paint::Relief) -> Self {
        self.look.relief = relief;
        self
    }

    /// On a panel's root: places the panel at `placement`, at its content
    /// size, moved in to stay inside the window, instead of filling the
    /// window (section 5, rule 13). A root under an element that is gone
    /// shows nothing until the element is back.
    pub fn placed(mut self, placement: Placement) -> Self {
        self.placement = Some(placement);
        self
    }

    /// On a panel's root: a press of any mouse button outside the panel,
    /// while its layer takes input, is taken and told to the app through
    /// [`App::pressed_outside`](crate::App::pressed_outside) (section 5,
    /// rule 14).
    pub fn closes_on_press_outside(mut self) -> Self {
        self.closes_outside = true;
        self
    }
}

#[cfg(test)]
mod tests;

/// How an icon element draws its icon: the drawing, the grid its path data
/// is on, its stroke's width, and its colour, all the host's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconLook {
    /// The drawing.
    pub icon: crate::paint::VectorIcon,
    /// The units across its path data's square grid.
    pub grid: f32,
    /// The width of its stroke, in logical pixels.
    pub stroke: f32,
    /// Its one colour.
    pub colour: Color,
}
