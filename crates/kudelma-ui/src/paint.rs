//! Painting: text and rounded boxes, in layers, for a GPU to draw.
//!
//! An element works out what goes where and hands each piece to a
//! [`Painter`], in the order it is to appear. It asks a [`TextMeasure`]
//! how large a piece of text is. One object does both, a [`TextPainter`],
//! so what is measured and what is drawn are set by the same code.
//!
//! The parts, from the element down to the GPU:
//!
//! - [`Typesetter`] sets text with Parley and keeps each layout while
//!   frames use it (docs/design/ui-layer.md, section 8).
//! - [`ListPainter`] paints into a [`PaintList`]: boxes and glyphs in
//!   layers, each cut to its clip, in the order painted.
//! - The glyph atlas (`atlas.rs`) rasterises glyphs with `swash` and packs
//!   them into two pages, one of coverage and one of colour.
//! - The plan (`plan.rs`) turns a list into draw steps, each with its
//!   scissor in the target's pixels. It is plain data, so its order is
//!   tested with no GPU.
//! - [`PaintRenderer`] uploads what changed and draws the steps with the
//!   shaders in `paint.wgsl` ([`SHADER`]).
//!
//! The atlas, the plan, and the renderer build with the `gpu` feature,
//! which the window shell turns on. Without it, an element can still paint
//! into a list and measure text.
//!
//! None of it knows what it paints. Kudelma's canvas paints its text and
//! floating parts through it, and the runtime paints its panels.

use kudelma_ui_core::{Color, Point, Rect, Size};

// The atlas and the plan serve only the GPU renderer, so they build with
// it. Both are plain code, and their tests need no GPU device.
#[cfg(feature = "gpu")]
mod atlas;
mod fonts;
#[cfg(feature = "gpu")]
mod gpu;
mod icon;
mod list;
#[cfg(feature = "gpu")]
mod plan;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod typesetter;

#[cfg(feature = "gpu")]
pub use gpu::{INSTANCE_ATTRIBUTES, InstanceBuffer, PaintCounts, PaintRenderer, SHAPE_ATTRIBUTES};
pub use icon::{MAX_ICON_SIDE, icon_coverage};
pub use list::{ListPainter, PaintList};
#[cfg(feature = "gpu")]
pub(crate) use plan::scissor;
#[cfg(feature = "gpu")]
pub use plan::{Shape, Target, packed};

pub use fonts::INTERFACE_FAMILY;
pub use typesetter::Typesetter;
pub(crate) use typesetter::{editing_contexts, monospace_fonts, properties, span_of};

// The style and the measuring trait live in `kudelma-ui-core`, so the layout
// measures text with the same types (docs/design/ui-layer.md, section 1).
pub use kudelma_ui_core::{Face, Span, TextMeasure, TextStyle, Weight};

/// The shaders that draw painted boxes and glyphs, and what a host's own
/// shaders may build on: the globals, the move to clip space, and
/// premultiplied colour. A host that draws more puts its own stages after
/// this source in one module, as Kudelma's canvas does, so the shared
/// part exists once.
pub const SHADER: &str = include_str!("paint/paint.wgsl");

/// What a host gives the panels it paints, so `kudelma-ui` decides no
/// colour of its own: the app fills it from its own style tokens, which
/// are what its contrast tests check.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelStyle {
    /// The colour of text that sets none of its own.
    pub text: Color,
    /// The colour of a text field's caret.
    pub caret: Color,
    /// The colour behind a text field's selected text.
    pub selection: Color,
    /// How the focus ring looks, around the element the keyboard focused
    /// (ui-layer.md, section 6, rule 3).
    pub ring: crate::focus::RingStyle,
    /// The colour of quiet text, such as a select option's note, that sets none of
    /// its own. It needs a contrast of 4.5:1 or more against the panel
    /// (WCAG 2.2, SC 1.4.3).
    pub quiet: Color,
    /// The colour of a mark: a select's V and a chosen option's tick, and a
    /// menu's dot. It needs a contrast of 3:1 or more against the panel
    /// (SC 1.4.11).
    pub mark: Color,
    /// The colour of a slider's thumb and the filled part of its track
    /// (section 5, rule 16). It needs
    /// a contrast of 3:1 or more against the panel (SC 1.4.11).
    pub primary: Color,
    /// The colour of the part of a slider's track that is not filled.
    pub track: Color,
    /// How a check box looks (section 5, rule 17).
    pub check: CheckLook,
    /// The size of the dot before a menu's chosen radio item, in logical
    /// pixels.
    pub dot: f32,
}

/// How a check box looks: an off box is its edge, and an on box is filled,
/// with its mark drawn on the fill (section 5, rule 17). The edge needs a
/// contrast of 3:1 or more against the panel, and so do the fill against
/// the panel and the mark against the fill (WCAG 2.2, SC 1.4.11).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckLook {
    /// The border of a box that is off.
    pub edge: Color,
    /// The fill and border of a box that is on.
    pub fill: Color,
    /// The check mark on an on box's fill.
    pub mark: Color,
    /// The width of an off box's edge, and of an on box's border. It is a
    /// mark, so the host gives at least its mark width.
    pub border: f32,
    /// The box's corner radius.
    pub radius: f32,
    /// The check mark's stroke width; a select's drawn marks are three
    /// quarters of it.
    pub stroke: f32,
}

/// How text sits on its anchor, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// Starts at the anchor.
    Left,
    /// Centred on the anchor.
    Center,
    /// Ends at the anchor.
    Right,
}

/// Where a run's anchor is, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vertical {
    /// The anchor is at the middle of the run's height.
    Center,
    /// The anchor is at the run's top.
    Top,
}

/// One piece of text to paint. The text is borrowed: a painter that keeps
/// it copies it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextRun<'a> {
    /// The text.
    pub text: &'a str,
    /// The point the run is placed by, in the host's logical pixels.
    /// `align` and `vertical` say which point of the run sits there.
    pub anchor: Point,
    /// The room the run has. Text wider than it is cut, or wrapped when
    /// `wrap` is set.
    pub bounds: Size,
    /// Where the anchor is, left to right.
    pub align: Align,
    /// Where the anchor is, top to bottom.
    pub vertical: Vertical,
    /// Size, line height, and weight.
    pub style: TextStyle,
    /// Break lines between words to fit `bounds`. Otherwise one line.
    pub wrap: bool,
    /// The colour of the letters.
    pub colour: Color,
    /// Nothing is painted outside this rectangle.
    pub clip: Rect,
}

/// One rounded box to paint, in the host's logical pixels.
#[derive(Clone, Copy, PartialEq)]
pub struct Quad {
    /// Where the box is.
    pub rect: Rect,
    /// The colour inside.
    pub fill: Color,
    /// The colour of the outline.
    pub border: Color,
    /// The width of the outline. Zero for none.
    pub border_width: f32,
    /// The radius of the corners.
    pub radius: f32,
    /// How far the box is turned about its centre, in radians, clockwise
    /// on screen. 0 for an upright box; a diamond is a square turned by a
    /// quarter of a half turn.
    pub angle: f32,
    /// How the box stands from what is under it: flat, raised to be
    /// pressed, or sunk to be read.
    pub relief: Relief,
}

/// Written as the derived form, with the relief only when the box has one,
/// so a recording of flat boxes reads as it did before boxes had relief.
impl std::fmt::Debug for Quad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut quad = f.debug_struct("Quad");
        quad.field("rect", &self.rect)
            .field("fill", &self.fill)
            .field("border", &self.border)
            .field("border_width", &self.border_width)
            .field("radius", &self.radius)
            .field("angle", &self.angle);
        if self.relief != Relief::FLAT {
            quad.field("relief", &self.relief);
        }
        quad.finish()
    }
}

/// How a box stands from what is under it (visual-system.md, Surfaces,
/// raised and sunk bodies). A raised body is lighter at its top and darker
/// at its foot, with a light line along its top edge; a sunk one is shaded
/// inside its top edge. The shape stage draws both, so neither costs a
/// shader of its own.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Relief {
    /// How much lighter the fill is at its top and darker at its foot, as
    /// a share of it. 0 for none.
    pub shade: f32,
    /// The opacity of the light line along its top edge. 0 for none.
    pub light: f32,
    /// How far a sunk body's inner shade reaches from its top, in logical
    /// pixels. 0 for none.
    pub sink: f32,
}

impl Relief {
    /// Flat: neither raised nor sunk.
    pub const FLAT: Self = Self {
        shade: 0.0,
        light: 0.0,
        sink: 0.0,
    };

    /// A raised body, shaded by `shade` with a top line at `light`.
    pub const fn raised(shade: f32, light: f32) -> Self {
        Self {
            shade,
            light,
            sink: 0.0,
        }
    }

    /// True for a raised body: one shaded or with a light top edge.
    pub fn is_raised(&self) -> bool {
        self.shade > 0.0 || self.light > 0.0
    }

    /// A sunk body, shaded inside its top edge over `sink`.
    pub const fn sunk(sink: f32) -> Self {
        Self {
            shade: 0.0,
            light: 0.0,
            sink,
        }
    }
}

impl Quad {
    /// A box with no outline.
    pub fn filled(rect: Rect, fill: Color, radius: f32) -> Self {
        Self {
            rect,
            fill,
            border: Color::TRANSPARENT,
            border_width: 0.0,
            radius,
            angle: 0.0,
            relief: Relief::FLAT,
        }
    }

    /// The same box with `relief`.
    #[must_use]
    pub fn relief(mut self, relief: Relief) -> Self {
        self.relief = relief;
        self
    }

    /// The same box turned by `angle` radians about its centre.
    #[must_use]
    pub fn turned(mut self, angle: f32) -> Self {
        self.angle = angle;
        self
    }
}

/// A vector icon: path data on a square grid, a stroke path and a fill
/// path, drawn in one colour (ui-layer.md, section 8, rule 11). The fill
/// path is filled by the even-odd rule, so a closed shape inside another
/// is a hole. The host gives the drawings; `kudelma-ui` holds none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VectorIcon {
    /// SVG path data stroked with round caps and joins. Empty for none.
    pub stroke: &'static str,
    /// SVG path data filled by the even-odd rule. Empty for none.
    pub fill: &'static str,
}

/// One icon to paint: where, how large, in what colour, and how wide its
/// stroke is, in the host's logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconRun {
    /// The drawing.
    pub icon: VectorIcon,
    /// The units across its path data's square grid.
    pub grid: f32,
    /// The square it fills: its top left corner and its side.
    pub rect: Rect,
    /// The width of its stroke, the same at every size.
    pub stroke: f32,
    /// Its one colour.
    pub colour: Color,
    /// Nothing is painted outside this rectangle.
    pub clip: Rect,
}

/// A straight mark between two points in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// The start of the mark.
    pub from: Point,
    /// The end of the mark.
    pub to: Point,
    /// The thickness across the mark.
    pub width: f32,
    /// The fill colour.
    pub colour: Color,
}

/// A soft shadow: a rounded box whose edge fades out over `blur`, half
/// inside and half outside `rect` (ui-layer.md, section 5, rule 15).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    /// The box before blurring, already moved by the shadow's offset.
    pub rect: Rect,
    /// The radius of its corners.
    pub radius: f32,
    /// Its colour, alpha included.
    pub colour: Color,
    /// How wide the fade at its edge is, in logical pixels.
    pub blur: f32,
}

/// A place in what was painted, for a host that cuts the painting there to
/// draw something else between (ui-layer.md, section 9, rule 4, draw order
/// is paint order).
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// The custom element with this UI ID begins its own layer here: what
    /// it draws with the GPU goes after what was painted before, and its
    /// own painting after that.
    Custom(kudelma_ui_core::UiId),
    /// The panels of this window layer end here: what an element draws
    /// above that layer goes here.
    LayerEnd(crate::view::Layer),
}

/// Takes what an element paints, in the order it is to appear: a later
/// piece is over an earlier one in the same layer, whether it is text or a
/// box. So a selection highlight goes before its text, and a caret after.
pub trait Painter {
    /// Paints one piece of text.
    fn text(&mut self, run: &TextRun<'_>);
    /// Paints one piece of text with `spans` over it: each in its own
    /// weight, face, and colour (the run's colour where it sets none), and
    /// underlined where it says so. The default paints the text plain, for
    /// a painter that does not set text.
    fn text_spans(&mut self, run: &TextRun<'_>, spans: &[Span]) {
        let _ = spans;
        self.text(run);
    }
    /// Paints one box.
    fn quad(&mut self, quad: Quad);
    /// Paints one straight mark.
    fn segment(&mut self, segment: Segment);
    /// Paints one soft shadow.
    fn shadow(&mut self, shadow: Shadow);
    /// Paints one icon. Every painter says what it does with one, so a
    /// new painter cannot drop icons without saying so.
    fn icon(&mut self, icon: &IconRun);
    /// Starts a layer: everything until [`end_layer`](Self::end_layer) is
    /// over everything painted before, text included, and is cut to
    /// `clip`. A floating part uses it, so its box covers the text under
    /// it.
    fn begin_layer(&mut self, clip: Rect);
    /// Ends the layer last started.
    fn end_layer(&mut self);
    /// Notes `mark` at this place in what was painted. A painter that
    /// keeps no order of layers ignores it, as by default.
    fn mark(&mut self, mark: Mark) {
        let _ = mark;
    }
    /// Where a single-line text field's parts go, for a painter that sets
    /// text by a measure of its own rather than a font's, so they sit on
    /// the text it sets. `None`, the default, keeps the field editor's own
    /// geometry, which sets text with the same fonts as the window's
    /// painter (ui-layer.md, section 8, rule 9).
    fn field_geometry(&mut self, field: &FieldText<'_>) -> Option<FieldGeometry> {
        let _ = field;
        None
    }
}

/// A single-line text field as [`Painter::field_geometry`] reads it.
#[derive(Debug, Clone, Copy)]
pub struct FieldText<'a> {
    /// The text it shows, with any text being composed.
    pub text: &'a str,
    /// How its text is set.
    pub style: TextStyle,
    /// Where its selection started, as a byte offset into the text.
    pub anchor: usize,
    /// Where its caret is, the selection's moving end, as a byte offset.
    pub focus: usize,
    /// The text being composed, as byte offsets, if any.
    pub preedit: Option<(usize, usize)>,
    /// The width its text shows in.
    pub width: f32,
    /// The room it keeps between its caret and either edge as it scrolls.
    pub caret_margin: f32,
}

/// Where a text field's parts go, each from the start of its text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FieldGeometry {
    /// How far its text is slid left, to keep the caret in view.
    pub scroll: f32,
    /// The width of its text on one line.
    pub text_width: f32,
    /// The selected part's boxes: none when the selection is a caret.
    pub selection: Vec<Rect>,
    /// The caret: its left edge and its line's top and height. None while
    /// something is selected.
    pub caret: Option<Rect>,
    /// The boxes of the text being composed, for its underline.
    pub preedit: Vec<Rect>,
}

/// Paints and measures with one object, so the size an element lays a box
/// out by is the size of the text drawn in it.
pub trait TextPainter: Painter + TextMeasure {}

impl<T: Painter + TextMeasure + ?Sized> TextPainter for T {}

#[cfg(test)]
mod tests;
