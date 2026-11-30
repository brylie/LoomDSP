//! GPU data and the custom wgpu primitive that draws the canvas.

use crate::camera::Camera;
use crate::controls::ControlGeometry;
use crate::scene::{ModuleView, PortShape, Scene};
use crate::stats::{self, Counter};
use crate::tile_text::{self, TextKind};
use crate::trace::{Segment, TraceGeometry};
use bytemuck::{Pod, Zeroable};
use loom_style::Style;
use loom_ui::paint::{
    INSTANCE_ATTRIBUTES, InstanceBuffer, PaintList, PaintRenderer, SHAPE_ATTRIBUTES, Shape, Target, packed,
};
use loom_ui_core::{Color, Point, Rect, Size};

/// Corner radius of tiles, in world units.
pub(crate) const TILE_RADIUS: f32 = 5.0;
/// Width of a tile's edge, in world units.
pub(crate) const TILE_EDGE: f32 = 1.0;
/// Cable width, in world units.
pub(crate) const CABLE_WIDTH: f32 = 2.4;
/// Thinnest a cable is drawn, in physical pixels.
pub(crate) const CABLE_MIN_PX: f32 = 1.2;

/// The boxes of a jack at `centre` (visual-system.md, How a jack is drawn):
/// its shape's box at its outside size, stroke included, with a border in
/// `colour`, filled in it when `patched`; and Phase's hand, in the jack's
/// colour on a hollow jack and the tile's on a filled one. The diamond is a
/// square turned a quarter of a half turn.
pub(crate) fn jack(centre: Point, shape: PortShape, colour: Color, patched: bool, style: &Style) -> Vec<Shape> {
    let tokens = &style.canvas.jack;
    let (width, height) = match shape {
        PortShape::Diamond => (style.diamond_side(), style.diamond_side()),
        _ => style.jack_size(shape),
    };
    let rect = Rect::new(
        Point::new(centre.x - width * 0.5, centre.y - height * 0.5),
        Size::new(width, height),
    );
    let fill = if patched { colour } else { Color::TRANSPARENT };
    let (radius, angle) = match shape {
        PortShape::Circle | PortShape::PhaseRing => (width * 0.5, 0.0),
        PortShape::Pill => (width.min(height) * 0.5, 0.0),
        PortShape::Square => (tokens.corner, 0.0),
        PortShape::Diamond => (tokens.corner, std::f32::consts::FRAC_PI_4),
    };
    let mut boxes = vec![Shape::new(rect, radius, fill, colour, tokens.stroke).turned(angle)];
    if shape == PortShape::PhaseRing {
        // From half the hand's width below the centre to the outline's
        // inner edge above it.
        let top = centre.y - (height * 0.5 - tokens.stroke);
        let bottom = centre.y + tokens.hand * 0.5;
        let hand = Rect::new(
            Point::new(centre.x - tokens.hand * 0.5, top),
            Size::new(tokens.hand, bottom - top),
        );
        let ink = if patched { style.surfaces.tile } else { colour };
        boxes.push(Shape::new(hand, tokens.hand * 0.5, ink, Color::TRANSPARENT, 0.0));
    }
    boxes
}

/// Part of a ring, for knobs. Its quad covers only the ring, so the
/// fragment shader never runs outside it (ADR-0010).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Arc {
    /// Centre x, centre y, radius, thickness, in world units.
    circle: [f32; 4],
    /// Start angle and sweep in radians, clockwise from the top; unused.
    angles: [f32; 4],
    colour: [f32; 4],
    unused: [f32; 4],
}

impl Arc {
    /// A ring segment from `start` through `sweep` radians, clockwise from
    /// the top.
    pub fn new(centre: Point, radius: f32, thickness: f32, start: f32, sweep: f32, colour: Color) -> Self {
        Self {
            circle: [centre.x, centre.y, radius, thickness],
            angles: [start, sweep, 0.0, 0.0],
            colour: packed(colour),
            unused: [0.0; 4],
        }
    }

    /// The sweep in radians.
    #[cfg(test)]
    pub fn sweep(&self) -> f32 {
        self.angles[1]
    }

    /// The colour, packed as the GPU reads it.
    #[cfg(test)]
    pub fn colour(&self) -> [f32; 4] {
        self.colour
    }
}

/// One cable.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Cable {
    ends: [f32; 4],
    colour_from: [f32; 4],
    colour_to: [f32; 4],
    params: [f32; 4],
}

impl Cable {
    /// A cable between two world points.
    pub fn new(from: Point, to: Point, colour_from: Color, colour_to: Color, dashed: bool) -> Self {
        Self {
            ends: [from.x, from.y, to.x, to.y],
            colour_from: packed(colour_from),
            colour_to: packed(colour_to),
            params: [CABLE_WIDTH, if dashed { 1.0 } else { 0.0 }, CABLE_MIN_PX, 0.0],
        }
    }

    /// The colours at its two ends, packed as the GPU reads them.
    #[cfg(test)]
    pub fn colours(&self) -> ([f32; 4], [f32; 4]) {
        (self.colour_from, self.colour_to)
    }

    /// An installed cable uses the same stroke in the scene and when focused.
    pub(crate) fn installed(from: Point, to: Point, cable: &crate::CableView, style: &Style) -> Self {
        let (from_colour, to_colour) = (style.signal(cable.signal_from), style.signal(cable.signal_to));
        let mut line = Self::new(from, to, from_colour, to_colour, cable.delayed);
        line.params[0] *= cable.width.scale();
        line.params[2] *= cable.width.scale();
        line
    }

    /// Draws the cable at a third of the usual width: a modulation line.
    pub fn thin(mut self) -> Self {
        self.params[0] = CABLE_WIDTH / 3.0;
        self
    }

    /// Draws a disabled modulation line at half the normal modulation width.
    pub fn half_width(mut self) -> Self {
        self.params[0] *= 0.5;
        self.params[2] *= 0.5;
        self
    }

    /// The same curve drawn `extra` logical pixels wider on screen, `extra`
    /// split between its two sides, at `zoom` on a display of `scale`
    /// physical pixels per logical one: a strip under a selected cable.
    pub(crate) fn widened(mut self, extra: f32, zoom: f32, scale: f32) -> Self {
        let on_screen = (self.params[0] * zoom).max(self.params[2] / scale.max(f32::MIN_POSITIVE));
        self.params[0] = (on_screen + extra) / zoom;
        self.params[2] = 0.0;
        self
    }

    /// The same curve as a solid strip in `colour`, with no dash.
    pub(crate) fn solid(mut self, colour: Color) -> Self {
        self.colour_from = packed(colour);
        self.colour_to = packed(colour);
        self.params[1] = 0.0;
        self
    }

    /// The width in world units, and the thinnest it is drawn, in physical
    /// pixels.
    #[cfg(test)]
    pub fn widths(&self) -> (f32, f32) {
        (self.params[0], self.params[2])
    }

    /// Draws the cable at full opacity, in front of the tiles.
    pub fn focused(mut self) -> Self {
        self.params[3] = 1.0;
        self
    }
}

/// The boxes the canvas draws for `scene`'s tiles, jacks, and bars in
/// `style`, as plain values: what a host's tests and the gallery read to
/// check a jack's shape, size, and fill without a GPU.
pub fn scene_shapes(scene: &Scene, style: &Style) -> Vec<Shape> {
    Geometry::build(scene, style).shapes
}

/// What a cached build was made from: the generations it keys on and the
/// style that coloured it (visual-system.md, A new style reaches the GPU).
/// A cache rebuilds, and the renderer uploads, when its key differs, so a
/// new style reaches every built tile, port, cable, knob, and trace. Pan,
/// and a zoom within one level of detail, change no key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BuildKey {
    /// The generations of what it was built from: the scene's, then the
    /// values' or the traces' (0 for the scene's own geometry).
    pub generations: [u64; 2],
    /// For traces: true when drawn in full, at close zoom.
    pub full: bool,
    /// The fingerprint of the style it was coloured with.
    pub style: u64,
}

impl BuildKey {
    /// The key of a build from the scene at `scene`, other data at `other`,
    /// drawn in full or not, with the style whose fingerprint is `style`.
    pub fn new(scene: u64, other: u64, full: bool, style: u64) -> Self {
        Self {
            generations: [scene, other],
            full,
            style,
        }
    }
}

/// A style with its fingerprint, taken once: what each cached build is
/// coloured from. The canvas model takes the fingerprint when it is given
/// the style, and its builds carry that one number in their keys, so a
/// build's key and the cache's comparison come from one computation. A
/// plain `&Style` turns into one by taking its fingerprint, as the tests
/// build.
#[derive(Debug, Clone, Copy)]
pub struct Styled<'a> {
    /// The style.
    style: &'a Style,
    /// Its fingerprint.
    key: u64,
}

impl<'a> Styled<'a> {
    /// `style` with the fingerprint `key` already taken from it.
    pub(crate) fn with_key(style: &'a Style, key: u64) -> Self {
        Self { style, key }
    }
}

impl<'a> Styled<'a> {
    /// The style.
    pub(crate) fn style(&self) -> &'a Style {
        self.style
    }

    /// The style's fingerprint.
    pub(crate) fn key(&self) -> u64 {
        self.key
    }
}

impl<'a> From<&'a Style> for Styled<'a> {
    fn from(style: &'a Style) -> Self {
        Self::with_key(style, style.fingerprint())
    }
}

/// Whether a build with key `given` uploads over what the renderer holds,
/// last uploaded with key `held` (none before the first upload). A pure
/// function of the two keys, so it is tested with no GPU: the same key
/// uploads nothing, and a new generation or a new style uploads.
pub(crate) fn needs_upload(held: Option<BuildKey>, given: BuildKey) -> bool {
    held != Some(given)
}

/// GPU instances for one scene. Built on the CPU when the scene or the
/// style changes, uploaded once, then reused every frame.
#[derive(Debug, Default)]
pub struct Geometry {
    /// The scene generation and the style this was built from.
    pub key: BuildKey,
    /// Cables, drawn behind the tiles and dimmed. Focused cables are drawn
    /// again in front, from the overlay.
    pub cables: Vec<Cable>,
    /// Tiles, then text bars, then ports. Tiles come first so cables can go
    /// between them.
    pub shapes: Vec<Shape>,
    /// Number of tile shapes at the start of `shapes`.
    pub tiles: u32,
    /// After the tiles come the shapes that only some zoom levels draw
    /// (panels.md, Level of detail), in this order, so each level draws one
    /// range (see [`Geometry::bars`]): clock marks, clock dots, caption bars,
    /// port label bars, title bars.
    ///
    /// Shapes of the full clock marks on transport inputs: a ring and two
    /// hands each, drawn close up.
    pub clock_marks: u32,
    /// Number of plain dots that stand in for clock marks at middle zoom.
    pub clock_dots: u32,
    /// Bars standing in for text too small to draw: caption bars.
    pub caption_bars: u32,
    /// Number of port label bars.
    pub port_bars: u32,
    /// Number of title bars.
    pub title_bars: u32,
    /// Number of bars for the text in a control's box. They come after the
    /// other bars, because they draw over the box (see [`Geometry::value_bars`]).
    pub value_bars: u32,
}

impl Geometry {
    /// Builds instances for every module, port, and cable in a scene.
    pub fn build<'s>(scene: &Scene, style: impl Into<Styled<'s>>) -> Self {
        let styled = style.into();
        let (style, style_key) = (styled.style(), styled.key());
        stats::count(Counter::SceneBuilds);
        let mut cables = Vec::with_capacity(scene.cables().len());
        for cable in scene.cables() {
            let (Some(from), Some(to)) = (
                scene.module(cable.from.0).filter(|m| cable.from.1 < m.outputs.len()),
                scene.module(cable.to.0).filter(|m| cable.to.1 < m.inputs.len()),
            ) else {
                continue;
            };
            cables.push(Cable::installed(
                from.output_position(cable.from.1),
                to.input_position(cable.to.1),
                cable,
                style,
            ));
        }

        let patched = scene.patched_ports();
        let ports: usize = scene.modules().iter().map(|m| m.inputs.len() + m.outputs.len()).sum();
        let mut shapes = Vec::with_capacity(scene.modules().len() * 3 + ports);
        let mut markers = Vec::with_capacity(ports);
        for module in scene.modules() {
            let bounds = module.bounds();
            shapes.push(Shape::new(
                bounds,
                TILE_RADIUS,
                style.surfaces.tile,
                if module.unknown {
                    Color::TRANSPARENT
                } else {
                    style.surfaces.tile_edge
                },
                TILE_EDGE,
            ));
            if module.unknown {
                let dash: f32 = 6.0;
                let mut x = 0.0;
                while x < bounds.width {
                    let width = dash.min(bounds.width - x);
                    for y in [bounds.y, bounds.y + bounds.height - 1.0] {
                        shapes.push(Shape::new(
                            Rect::new(Point::new(bounds.x + x, y), Size::new(width, 1.0)),
                            0.0,
                            style.surfaces.text_dim,
                            Color::TRANSPARENT,
                            0.0,
                        ));
                    }
                    x += dash * 2.0;
                }
                let mut y = 0.0;
                while y < bounds.height {
                    let height = dash.min(bounds.height - y);
                    for x in [bounds.x, bounds.x + bounds.width - 1.0] {
                        shapes.push(Shape::new(
                            Rect::new(Point::new(x, bounds.y + y), Size::new(1.0, height)),
                            0.0,
                            style.surfaces.text_dim,
                            Color::TRANSPARENT,
                            0.0,
                        ));
                    }
                    y += dash * 2.0;
                }
            }
            // Header: a rounded strip, then a square strip over its lower
            // half so only the top corners are round. Its fill is neutral,
            // the same for every family: a family shows by its icon and
            // name (visual-system.md, Module families).
            let header = Rect::new(module.position, Size::new(module.width(), crate::scene::HEADER));
            let fill = style.surfaces.header;
            shapes.push(Shape::new(header, TILE_RADIUS, fill, Color::TRANSPARENT, 0.0));
            let lower = Rect::new(
                Point::new(header.x, header.y + header.height * 0.5),
                Size::new(header.width, header.height * 0.5),
            );
            shapes.push(Shape::new(lower, 0.0, fill, Color::TRANSPARENT, 0.0));

            let module_ports = module
                .inputs
                .iter()
                .enumerate()
                .map(|(i, p)| (module.input_position(i), p, false, i))
                .chain(
                    module
                        .outputs
                        .iter()
                        .enumerate()
                        .map(|(i, p)| (module.output_position(i), p, true, i)),
                );
            for (centre, port, output, index) in module_ports {
                // Filled when patched, hollow when not: whether a port is
                // patched comes from its cables, so it changes only with
                // them. A port of an unknown module has no type: a hollow
                // circle in dim text (visual-system.md, Jacks).
                let patched = patched.contains(&(module.id, output, index));
                let drawn = if module.unknown {
                    jack(centre, PortShape::Circle, style.surfaces.text_dim, false, style)
                } else {
                    jack(centre, port.shape, style.signal(port.signal), patched, style)
                };
                markers.extend(drawn);
            }
            // Assignment count badges sit with the markers, over the
            // cables. Their numbers are text.
            for index in 0..module.outputs.len() {
                if let Some(rect) = scene.badge_bounds(module.id, index) {
                    markers.push(Shape::new(
                        rect,
                        rect.height * 0.5,
                        style.roles.assignment,
                        Color::TRANSPARENT,
                        0.0,
                    ));
                }
            }
        }
        let tiles = shapes.len() as u32;

        let (mut marks, mut dots) = (Vec::new(), Vec::new());
        for module in scene.modules() {
            clock_marks(module, style, &mut marks, &mut dots);
        }
        let (clock_marks, clock_dots) = (marks.len() as u32, dots.len() as u32);
        shapes.append(&mut marks);
        shapes.append(&mut dots);

        let (mut captions, mut labels, mut titles, mut values) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for module in scene.modules() {
            tile_text::for_each(module, style, |item| {
                let bar = item.bar();
                if bar.width <= 0.0 {
                    return;
                }
                let (list, colour) = match item.kind {
                    TextKind::Title => (&mut titles, style.canvas.title_bar),
                    TextKind::Port(_) => (&mut labels, style.canvas.text_bar),
                    TextKind::Value(_) => (&mut values, style.canvas.text_bar),
                    TextKind::Caption(_) | TextKind::Option(..) | TextKind::Unknown => {
                        (&mut captions, style.canvas.text_bar)
                    }
                };
                list.push(Shape::new(bar, bar.height * 0.5, colour, Color::TRANSPARENT, 0.0));
            });
        }
        let (caption_bars, port_bars, title_bars) = (captions.len() as u32, labels.len() as u32, titles.len() as u32);
        let value_bars = values.len() as u32;
        shapes.append(&mut captions);
        shapes.append(&mut labels);
        shapes.append(&mut titles);
        shapes.append(&mut values);
        shapes.append(&mut markers);

        Self {
            key: BuildKey::new(scene.generation(), 0, false, style_key),
            cables,
            shapes,
            tiles,
            clock_marks,
            clock_dots,
            caption_bars,
            port_bars,
            title_bars,
            value_bars,
        }
    }

    /// Index of the first port marker in `shapes`.
    pub fn markers(&self) -> u32 {
        self.tiles
            + self.clock_marks
            + self.clock_dots
            + self.caption_bars
            + self.port_bars
            + self.title_bars
            + self.value_bars
    }

    /// The bars for text in a control's box, or nothing: they show only at
    /// middle zoom, and draw after the controls, so the box does not hide them.
    pub fn value_bars(&self, middle: bool) -> std::ops::Range<u32> {
        let end = self.markers();
        let start = if middle { end - self.value_bars } else { end };
        start..end
    }

    /// The shapes each zoom level adds to the tiles. Close up (`shown`
    /// false): the full clock marks, and no text bars, since the text is
    /// drawn. At middle zoom (`titles` false): clock dots, and bars for port
    /// labels and captions. Far out (`titles` true): bars for titles and
    /// port labels, where controls, captions, and clock marks are not drawn.
    pub fn bars(&self, shown: bool, titles: bool) -> std::ops::Range<u32> {
        let marks = self.tiles;
        let dots = marks + self.clock_marks;
        let captions = dots + self.clock_dots;
        let ports = captions + self.caption_bars;
        match (shown, titles) {
            (false, _) => marks..dots,
            (true, false) => dots..ports + self.port_bars,
            (true, true) => ports..ports + self.port_bars + self.title_bars,
        }
    }
}

/// Adds the clock mark of each input of `module` that follows the
/// transport: two hands from its centre, with no ring, to `marks`, since
/// the ring with a hand is the Phase jack; and the plain dot that stands
/// in for it at middle zoom to `dots`. Both in the dim text, which no
/// family colours (visual-system.md, What stays of the family colours).
fn clock_marks(module: &ModuleView, style: &Style, marks: &mut Vec<Shape>, dots: &mut Vec<Shape>) {
    let colour = style.surfaces.text_dim;
    let mark = &style.canvas.clock_mark;
    let half = mark.hand * 0.5;
    for index in 0..module.inputs.len() {
        let Some(c) = module.clock_mark_centre(index) else {
            continue;
        };
        // A long hand up and a short one to the right, round at their ends.
        let up = Rect::new(
            Point::new(c.x - half, c.y - mark.long),
            Size::new(mark.hand, mark.long + half),
        );
        let right = Rect::new(
            Point::new(c.x - half, c.y - half),
            Size::new(mark.short + half, mark.hand),
        );
        marks.push(Shape::new(up, half, colour, Color::TRANSPARENT, 0.0));
        marks.push(Shape::new(right, half, colour, Color::TRANSPARENT, 0.0));
        let d = mark.dot;
        let dot = Rect::new(Point::new(c.x - d, c.y - d), Size::new(2.0 * d, 2.0 * d));
        dots.push(Shape::new(dot, d, colour, Color::TRANSPARENT, 0.0));
    }
}

/// Things drawn on top of the scene that change often: selection, hover,
/// the cable being dragged, the selection box.
#[derive(Debug, Default, Clone)]
pub struct Overlay {
    /// Cables in front of the tiles: those of selected and hovered modules,
    /// and the one being dragged.
    pub cables: Vec<Cable>,
    /// Shapes (outlines, highlights).
    pub shapes: Vec<Shape>,
}

/// What one frame of the canvas draws: plain data, built by the canvas and
/// given to [`CanvasRenderer::prepare`].
#[derive(Debug)]
pub struct CanvasFrame {
    pub(crate) geometry: std::sync::Arc<Geometry>,
    /// Panel controls. `None` when zoomed out too far to draw them.
    pub(crate) controls: Option<std::sync::Arc<ControlGeometry>>,
    /// Scope traces. `None` when zoomed out too far to draw them.
    pub(crate) traces: Option<std::sync::Arc<TraceGeometry>>,
    pub(crate) overlay: Overlay,
    /// The range of `geometry.shapes` that holds the text bars to draw.
    pub(crate) bars: std::ops::Range<u32>,
    /// The range of `geometry.shapes` that holds the bars drawn over boxes.
    pub(crate) value_bars: std::ops::Range<u32>,
    pub(crate) camera: Camera,
    /// Opacity of cables that are not in focus.
    pub(crate) cable_dim: f32,
    /// Text and floating boxes painted over the scene, in the host's
    /// logical pixels. Empty until the host paints into it.
    pub(crate) paint: PaintList,
    /// The canvas background, drawn first over the canvas's place.
    pub(crate) background: Color,
    /// The dot grid over the background, from the style.
    pub(crate) grid: GridDots,
}

/// The dot grid as the grid pipeline's one instance, from the style
/// definition: the dots' colour, then their spacing in world units, their
/// radius, and the on-screen spacing below which they fade, both in
/// pixels at a display scale of 1, and a pad.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub(crate) struct GridDots {
    colour: [f32; 4],
    dots: [f32; 4],
}

impl GridDots {
    /// The grid `style` draws.
    pub(crate) fn of(style: &Style) -> Self {
        Self {
            colour: packed(style.surfaces.canvas_dot),
            dots: [
                style.canvas.grid_dot_spacing,
                style.canvas.grid_dot_radius,
                style.canvas.grid_dot_fade,
                0.0,
            ],
        }
    }
}

/// The canvas background as the fill pipeline's one instance: where the
/// canvas is in the target, in physical pixels, and its colour.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct Fill {
    view: [f32; 4],
    colour: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Globals {
    origin: [f32; 2],
    size: [f32; 2],
    zoom: f32,
    scale: f32,
    cable_dim: f32,
    pad: f32,
}

/// What [`CanvasRenderer::draw`] draws, kept from the frame last prepared.
#[derive(Debug, Default)]
struct DrawPlan {
    /// The range of scene shapes that holds the text bars to draw.
    bars: std::ops::Range<u32>,
    /// The range of scene shapes that holds the bars drawn over boxes.
    value_bars: std::ops::Range<u32>,
    /// Whether panel controls are drawn at this zoom.
    controls: bool,
    /// Whether scope traces are drawn at this zoom.
    traces: bool,
}

/// Draws the patch canvas with `wgpu`: the pipelines for `canvas.wgsl` and
/// the instance buffers they read.
///
/// It names no UI toolkit. A host gives it a device, a queue, and a render
/// pass whose viewport is the canvas's place, and calls
/// [`prepare`](Self::prepare) then [`draw`](Self::draw) for each frame it
/// draws. One renderer owns its buffers, so two canvases need two
/// renderers.
///
/// It assumes a colour target with one sample per pixel, and blends with
/// premultiplied alpha. A host that draws into a multisampled pass would
/// need a sample count here; nothing asks for one yet.
pub struct CanvasRenderer {
    shapes: wgpu::RenderPipeline,
    cables: wgpu::RenderPipeline,
    arcs: wgpu::RenderPipeline,
    traces: wgpu::RenderPipeline,
    grid: wgpu::RenderPipeline,
    /// The background, under everything else.
    fill: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    scene_cables: InstanceBuffer,
    scene_shapes: InstanceBuffer,
    overlay_cables: InstanceBuffer,
    overlay_shapes: InstanceBuffer,
    control_arcs: InstanceBuffer,
    control_shapes: InstanceBuffer,
    /// Result preview curves, uploaded with the controls.
    control_lines: InstanceBuffer,
    /// Scope trace pieces: the one buffer a moving scope uploads.
    trace_segments: InstanceBuffer,
    /// Filled shapes under the traces: the other buffer a moving display
    /// uploads, never the controls.
    trace_fills: InstanceBuffer,
    /// The background's one instance, and what it last held, so a frame
    /// with the same place and colour uploads nothing.
    background: InstanceBuffer,
    background_uploaded: Option<Fill>,
    /// The grid's one instance, and what it last held.
    grid_dots: InstanceBuffer,
    grid_uploaded: Option<GridDots>,
    uploaded: Option<BuildKey>,
    controls_uploaded: Option<BuildKey>,
    traces_uploaded: Option<BuildKey>,
    /// The overlay last uploaded, as bytes: cables, then shapes. A frame
    /// whose overlay is the same uploads nothing.
    overlay_uploaded: (Vec<u8>, Vec<u8>),
    tiles: u32,
    markers: u32,
    plan: DrawPlan,
    /// Painted text and boxes, drawn last.
    paint: PaintRenderer,
}

const FILL_ATTRIBUTES: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];

impl CanvasRenderer {
    /// Builds the pipelines and empty buffers for a colour target of
    /// `format`.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("loom-canvas shaders"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("loom-canvas globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("loom-canvas globals layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Globals>() as u64),
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("loom-canvas globals"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("loom-canvas pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });

        let make = |label: &str, vs: &str, fs: &str, buffers: &[wgpu::VertexBufferLayout<'_>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    buffers,
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: 1,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            })
        };

        // A shape's instance has five vec4s, the last its shadow's blur;
        // the canvas's own instances have four.
        let instance_layout = |stride: usize| wgpu::VertexBufferLayout {
            array_stride: stride as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: if stride == std::mem::size_of::<Shape>() {
                &SHAPE_ATTRIBUTES
            } else {
                &INSTANCE_ATTRIBUTES
            },
        };

        Self {
            shapes: make(
                "loom-canvas shapes",
                "vs_shape",
                "fs_shape",
                &[instance_layout(std::mem::size_of::<Shape>())],
            ),
            cables: make(
                "loom-canvas cables",
                "vs_cable",
                "fs_cable",
                &[instance_layout(std::mem::size_of::<Cable>())],
            ),
            arcs: make(
                "loom-canvas arcs",
                "vs_arc",
                "fs_arc",
                &[instance_layout(std::mem::size_of::<Arc>())],
            ),
            traces: make(
                "loom-canvas traces",
                "vs_trace",
                "fs_trace",
                &[instance_layout(std::mem::size_of::<Segment>())],
            ),
            grid: make(
                "loom-canvas grid",
                "vs_grid",
                "fs_grid",
                &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GridDots>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &FILL_ATTRIBUTES,
                }],
            ),
            fill: make(
                "loom-canvas background",
                "vs_fill",
                "fs_fill",
                &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Fill>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &FILL_ATTRIBUTES,
                }],
            ),
            globals,
            bind_group,
            scene_cables: InstanceBuffer::new(device, "loom-canvas scene cables"),
            scene_shapes: InstanceBuffer::new(device, "loom-canvas scene shapes"),
            overlay_cables: InstanceBuffer::new(device, "loom-canvas overlay cables"),
            overlay_shapes: InstanceBuffer::new(device, "loom-canvas overlay shapes"),
            control_arcs: InstanceBuffer::new(device, "loom-canvas control arcs"),
            control_shapes: InstanceBuffer::new(device, "loom-canvas control shapes"),
            control_lines: InstanceBuffer::new(device, "loom-canvas control lines"),
            trace_segments: InstanceBuffer::new(device, "loom-canvas trace segments"),
            trace_fills: InstanceBuffer::new(device, "loom-canvas trace fills"),
            background: InstanceBuffer::new(device, "loom-canvas background"),
            background_uploaded: None,
            grid_dots: InstanceBuffer::new(device, "loom-canvas grid"),
            grid_uploaded: None,
            uploaded: None,
            controls_uploaded: None,
            traces_uploaded: None,
            overlay_uploaded: (Vec::new(), Vec::new()),
            tiles: 0,
            markers: 0,
            plan: DrawPlan::default(),
            paint: PaintRenderer::new(device, format),
        }
    }
}

/// The canvas's shader source: the UI layer's paint shaders, which hold
/// the globals and the shape stage, then the canvas's own stages, in one
/// module (`canvas.wgsl`).
pub(crate) fn shader() -> String {
    [loom_ui::paint::SHADER, include_str!("canvas.wgsl")].concat()
}

/// Vertices per cable strip. Must match `SEGMENTS` in the shader.
const CABLE_VERTICES: u32 = (crate::scene::CABLE_SEGMENTS + 1) * 2;

impl CanvasRenderer {
    /// Uploads what `frame` changed since the last frame, and remembers
    /// what [`draw`](Self::draw) is to draw. Call it once per drawn frame,
    /// before the pass begins.
    ///
    /// Each kind of data uploads only when its own key changes: the scene
    /// by its generation, the controls and the traces by theirs, each with
    /// the style (`BuildKey`, `needs_upload`), and the
    /// overlay when its bytes differ. Pan and zoom write only the globals
    /// (ADR-0010).
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &CanvasFrame, target: Target) {
        let globals = Globals {
            origin: [frame.camera.origin.x, frame.camera.origin.y],
            size: [target.size.width.max(1.0), target.size.height.max(1.0)],
            zoom: frame.camera.zoom,
            scale: target.scale,
            cable_dim: frame.cable_dim,
            pad: 0.0,
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        stats::frame();

        // The background moves only with the canvas's place or colour.
        let fill = Fill {
            view: [
                target.origin.x * target.scale,
                target.origin.y * target.scale,
                target.size.width * target.scale,
                target.size.height * target.scale,
            ],
            colour: packed(frame.background),
        };
        if self.background_uploaded != Some(fill) {
            self.background.upload(device, queue, &[fill]);
            self.background_uploaded = Some(fill);
        }
        // The grid moves only with the style.
        if self.grid_uploaded != Some(frame.grid) {
            self.grid_dots.upload(device, queue, &[frame.grid]);
            self.grid_uploaded = Some(frame.grid);
        }

        if needs_upload(self.uploaded, frame.geometry.key) {
            self.scene_cables.upload(device, queue, &frame.geometry.cables);
            self.scene_shapes.upload(device, queue, &frame.geometry.shapes);
            stats::count(Counter::SceneUploads);
            self.uploaded = Some(frame.geometry.key);
            self.tiles = frame.geometry.tiles;
            self.markers = frame.geometry.markers();
        }
        // Control values have their own buffers: a knob turn uploads only
        // these, never the tiles, ports, or cables.
        if let Some(controls) = &frame.controls
            && needs_upload(self.controls_uploaded, controls.key)
        {
            self.control_arcs.upload(device, queue, &controls.arcs);
            self.control_shapes.upload(device, queue, &controls.shapes);
            self.control_lines.upload(device, queue, &controls.lines);
            stats::count(Counter::ControlUploads);
            self.controls_uploaded = Some(controls.key);
        }
        // A new trace uploads its own buffer and nothing else.
        if let Some(traces) = &frame.traces
            && needs_upload(self.traces_uploaded, traces.key)
        {
            self.trace_segments.upload(device, queue, &traces.segments);
            self.trace_fills.upload(device, queue, &traces.fills);
            stats::count(Counter::TraceUploads);
            self.traces_uploaded = Some(traces.key);
        }
        // The overlay is built every frame, but often does not change: a
        // live dot moving under still modulation lines changes only the
        // controls.
        let cables: &[u8] = bytemuck::cast_slice(&frame.overlay.cables);
        let shapes: &[u8] = bytemuck::cast_slice(&frame.overlay.shapes);
        if self.overlay_uploaded.0 != cables || self.overlay_uploaded.1 != shapes {
            stats::count(Counter::OverlayUploads);
        }
        if self.overlay_uploaded.0 != cables {
            self.overlay_cables.upload(device, queue, &frame.overlay.cables);
            self.overlay_uploaded.0 = cables.to_vec();
        }
        if self.overlay_uploaded.1 != shapes {
            self.overlay_shapes.upload(device, queue, &frame.overlay.shapes);
            self.overlay_uploaded.1 = shapes.to_vec();
        }
        self.plan = DrawPlan {
            bars: frame.bars.clone(),
            value_bars: frame.value_bars.clone(),
            controls: frame.controls.is_some(),
            traces: frame.traces.is_some(),
        };
        let painted = self.paint.prepare(device, queue, &frame.paint, target);
        stats::add(Counter::GlyphRasters, painted.glyph_rasters);
        stats::add(Counter::TextUploads, painted.uploads);
        stats::add(Counter::GlyphSkips, painted.glyph_skips);
    }

    /// Draws the frame last prepared into `pass`.
    ///
    /// The host sets the pass's viewport and scissor to the canvas's place
    /// in its target before the call. The renderer never sets them, never
    /// begins or ends a pass, and never presents: it does not own the
    /// window, the surface, or the frame.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let plan = &self.plan;
        pass.set_bind_group(0, &self.bind_group, &[]);

        if !self.background.is_empty() {
            pass.set_pipeline(&self.fill);
            pass.set_vertex_buffer(0, self.background.slice());
            pass.draw(0..4, 0..1);
        }
        if !self.grid_dots.is_empty() {
            pass.set_pipeline(&self.grid);
            pass.set_vertex_buffer(0, self.grid_dots.slice());
            pass.draw(0..4, 0..1);
        }

        // Cables behind the tiles, so modules read as solid objects. Then
        // text bars on the tiles, then the focused cables in front, then
        // ports over every cable end, then panel controls and the preview
        // curves in their frames, then scope traces in theirs, then the
        // selection, hover, and focus outlines.
        let tiles = self.tiles.min(self.scene_shapes.len());
        let markers = self.markers.min(self.scene_shapes.len());
        let bars = plan.bars.start.min(markers)..plan.bars.end.min(markers);
        let value_bars = plan.value_bars.start.min(markers)..plan.value_bars.end.min(markers);
        let (arcs, controls, lines) = if plan.controls {
            (
                self.control_arcs.len(),
                self.control_shapes.len(),
                self.control_lines.len(),
            )
        } else {
            (0, 0, 0)
        };
        let (traces, fills) = if plan.traces {
            (self.trace_segments.len(), self.trace_fills.len())
        } else {
            (0, 0)
        };
        let layers = [
            (
                &self.cables,
                &self.scene_cables,
                CABLE_VERTICES,
                0..self.scene_cables.len(),
            ),
            (&self.shapes, &self.scene_shapes, 4, 0..tiles),
            (&self.shapes, &self.scene_shapes, 4, bars),
            (
                &self.cables,
                &self.overlay_cables,
                CABLE_VERTICES,
                0..self.overlay_cables.len(),
            ),
            (&self.shapes, &self.scene_shapes, 4, markers..self.scene_shapes.len()),
            (&self.arcs, &self.control_arcs, 4, 0..arcs),
            (&self.shapes, &self.control_shapes, 4, 0..controls),
            (&self.shapes, &self.scene_shapes, 4, value_bars),
            (&self.traces, &self.control_lines, 4, 0..lines),
            (&self.shapes, &self.trace_fills, 4, 0..fills),
            (&self.traces, &self.trace_segments, 4, 0..traces),
            (&self.shapes, &self.overlay_shapes, 4, 0..self.overlay_shapes.len()),
        ];
        for (render, buffer, vertices, instances) in layers {
            if !instances.is_empty() {
                pass.set_pipeline(render);
                pass.set_vertex_buffer(0, buffer.slice());
                pass.draw(0..vertices, instances);
            }
        }
        // Text and floating boxes over everything, in the order painted.
        self.paint.draw(pass);
    }

    /// Uploads one cable in the target's own coordinates, for a renderer
    /// that draws nothing else: the cable dragged across the window. `zoom`
    /// is the canvas's zoom, so the cable is as thick as on the canvas.
    pub fn prepare_cable(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cable: Cable,
        zoom: f32,
        target: Target,
    ) {
        let globals = Globals {
            origin: [0.0, 0.0],
            size: [target.size.width.max(1.0), target.size.height.max(1.0)],
            zoom,
            scale: target.scale,
            cable_dim: 1.0,
            pad: 0.0,
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let bytes = bytemuck::bytes_of(&cable);
        if self.overlay_uploaded.0 != bytes {
            self.overlay_cables.upload(device, queue, &[cable]);
            self.overlay_uploaded.0 = bytes.to_vec();
        }
    }

    /// Draws the cable last given to [`prepare_cable`](Self::prepare_cable)
    /// into `pass`, under the same rules as [`draw`](Self::draw).
    pub fn draw_cable(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_pipeline(&self.cables);
        pass.set_vertex_buffer(0, self.overlay_cables.slice());
        pass.draw(0..CABLE_VERTICES, 0..1);
    }
}

#[cfg(test)]
mod tests;
