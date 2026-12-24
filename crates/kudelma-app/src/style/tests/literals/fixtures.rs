//! The scanner's fixtures: each form the literal rule refuses is caught,
//! each it allows passes, and a call rustfmt breaks over lines is still
//! read whole (visual-system.md, The literal rule).

use super::*;

/// The lines of `source` with a finding of `what`; any size call counts as
/// [`What::SizeCall`] whatever its call.
fn lines(found: &[Finding], what: &What) -> Vec<usize> {
    let same = |f: &&Finding| match (&f.what, what) {
        (What::SizeCall(_), What::SizeCall(_)) => true,
        (a, b) => a == b,
    };
    found.iter().filter(same).map(|f| f.line).collect()
}

/// Every way to build a colour is refused, on its own line: the builders,
/// the fixed colours, a `hex(` call, and a struct literal with a number in
/// a field or a field taken from another colour, `wgpu::Color` included.
#[test]
fn every_colour_built_is_refused() {
    let source = "\
let a = Color::rgb(1.0, 0.0, 0.0);
let b = kudelma_ui_core::Color::rgba(0.0, 0.0, 0.0, 0.4);
let c = Color::rgb8(0x1C, 0x1E, 0x23);
let d = Color::rgba8(0xF5, 0xA6, 0x23, 0.12);
let e = hex(0x22242A);
let f = Color::WHITE;
let g = Color::BLACK;
let h = Color { r: 0.5, g, b, a };
let i = wgpu::Color { r: 0.1, g: 0.1, b: 0.1, a: 1.0 };
let j = Color { a: alpha, ..style.surfaces.tile };
let k = Color {
    r: 0.2,
    ..x
};
";
    assert_eq!(
        lines(&scan_rust(source), &What::Colour),
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
    );
}

/// What is not a colour built passes: a token, the clear colour, a return
/// type, a type's own declaration, a literal whose fields are all names,
/// and anything in a comment or a string.
#[test]
fn what_builds_no_colour_passes() {
    let source = r##"
let a = style.roles.audio;
let b = Color::TRANSPARENT;
fn tone(severity: Severity) -> Color {
fn swatch(family: Family) -> kudelma_ui_core::Color {
pub struct Color {
impl Color {
let c = wgpu::Color { r: f64::from(r), g: f64::from(g), b: f64::from(b), a: f64::from(a) };
// Color::rgb(1.0, 0.0, 0.0) and Color::WHITE in a comment
/* Color::BLACK in a block comment */
let d = "Color::WHITE in a string";
let e = r#"hex(0x123456)"#;
let f = my_hex(3);
let g = Color::WHITE_ISH;
"##;
    assert_eq!(lines(&scan_rust(source), &What::Colour), Vec::<usize>::new());
}

/// A number as the size argument of every call that takes one is refused,
/// on the call's line, and the canvas's constructors by the place of each
/// size.
#[test]
fn a_number_in_a_size_call_is_refused() {
    let source = "\
e.size(12.0)
kudelma_ui::text_size(9)
e.radius(4.0)
e.border(1.0, style::EDGE)
e.padding(5.0)
e.spacing(6.0)
e.min_width(10.0)
e.min_height(10.0)
e.max_width(480.0)
e.max_height(720.0)
Length::Fixed(40.0)
Shape::new(rect, 1.5, fill, border, 0.0)
Shape::new(rect, 0.0, fill, border, 2.0)
ArcShape::new(centre, 4.0, thickness, start, sweep, colour)
ArcShape::new(centre, radius, 2.5, start, sweep, colour)
Segment::with_width(from, to, colour, clip, 1.2)
kudelma_ui::Padding::symmetric(5.0, 10.0)
Padding::symmetric(style::PAD, 10.0)
Padding::all(6.0)
Quad::filled(rect, colour, 4.0)
";
    let calls: Vec<(usize, &str)> = scan_rust(source)
        .iter()
        .filter_map(|f| match f.what {
            What::SizeCall(call) => Some((f.line, call)),
            _ => None,
        })
        .collect();
    assert_eq!(
        calls.iter().map(|c| c.0).collect::<Vec<_>>(),
        (1..=20).collect::<Vec<_>>()
    );
    assert_eq!(calls[0].1, ".size(");
    assert_eq!(calls[13].1, "ArcShape::new(", "not `Shape::new(` inside it");
}

/// A call that rustfmt breaks over lines is read whole, and is found on
/// the line it starts.
#[test]
fn a_split_call_is_still_caught() {
    let source = "\
e.size(
    12.0,
)
let s = Shape::new(
    rect,
    1.5,
    fill,
    border,
    0.0,
);
e.border(

    2.0,
    style::EDGE,
)
";
    assert_eq!(lines(&scan_rust(source), &What::SizeCall("")), [1, 4, 11]);
}

/// A size call passes with a token, a zero, arithmetic, or a name: a zero
/// draws no corner and no border, and arithmetic is left to review. A
/// shape's colour arguments are not its sizes, and `Shape::new` is not
/// found inside `ArcShape::new` or another name.
#[test]
fn a_size_call_with_a_token_or_a_zero_passes() {
    let source = "\
e.size(style::SMALL)
e.radius(0.0)
e.border(0, colour)
e.padding(style.chrome.padding * 2.0)
Shape::new(rect, radius, fill, border, 0.0)
Shape::new(rect, 0.0, fill, border, 0.0)
ArcShape::new(centre, KNOB_RADIUS, RING_WIDTH, start, sweep, colour)
my_text_size(4.0)
Segment::new(from, to, colour, area)
Padding::symmetric(style::PAD_Y, style::PAD_X)
Padding::all(0.0)
Quad::filled(rect, colour, 0.0)
Quad::filled(rect, colour, style.canvas.radius)
";
    assert_eq!(lines(&scan_rust(source), &What::SizeCall("")), Vec::<usize>::new());
}

/// A float given whole to a struct literal's field named for a size is
/// refused, as the canvas's typed field writes `Quad { radius: 4.0, .. }`;
/// a padding's sides too.
#[test]
fn a_size_field_with_a_float_is_refused() {
    let source = "\
painter.quad(Quad { radius: 4.0, ..quad });
let q = Quad {
    rect,
    border_width: 1.0,
    radius: 2.5,
};
let p = Padding { top: 5.0, right: 10.0, bottom: 5.0, left: 10.0 };
let h = HintStyle { max_width: 480.0, gap: 2.0, padding: 6.0 };
";
    assert_eq!(
        lines(&scan_rust(source), &What::SizeField),
        [1, 4, 5, 7, 7, 7, 7, 8, 8, 8]
    );
}

/// A size field passes with a whole number (grid units and counts), a
/// zero, arithmetic, a token, or a type in a declaration.
#[test]
fn a_size_field_with_a_whole_number_or_a_token_passes() {
    let source = "\
let w = WidgetView { width: 10, height: 3 };
let q = Quad { radius: 0.0, border_width: 0.0 };
let r = Quad { width: 2.0 * radius, radius: style.canvas.radius };
pub struct Look { radius: f32, width: f32 }
fn place(width: f32, height: f32) {}
let size = rect.size;
";
    assert_eq!(lines(&scan_rust(source), &What::SizeField), Vec::<usize>::new());
}

/// A number constant of type `f32` or `f64` is found by its name, whether it
/// starts with a number or a minus sign and a number, `const` or `static`,
/// public or not.
#[test]
fn a_number_constant_is_found_by_name() {
    let source = "\
const KNOB_RADIUS: f32 = 6.5;
pub(crate) const START: f64 = -2.4;
pub static SPREAD: f32 = 3.0;
const DOUBLED: f32 = 2.0 * KNOB_RADIUS;
const fn helper() -> f32 { 1.0 }
";
    let names: Vec<What> = scan_rust(source).into_iter().map(|f| f.what).collect();
    assert_eq!(
        names,
        [
            What::Constant("KNOB_RADIUS".into()),
            What::Constant("START".into()),
            What::Constant("SPREAD".into()),
            What::Constant("DOUBLED".into()),
        ]
    );
}

/// A constant built from another, a whole-number constant, a duration, and
/// one in a comment are not number constants of style.
#[test]
fn a_constant_built_from_another_passes() {
    let source = "\
const RING: f32 = KNOB_RADIUS + 1.5;
const STEPS: usize = 4;
const DELAY: Duration = Duration::from_millis(500);
// const OLD: f32 = 4.0;
const SIZE: f32 = kudelma_style::DARK.type_scale.small;
";
    assert_eq!(scan_rust(source), Vec::new());
}

/// In a shader, a `vec4<f32>(` of four numbers is a colour written there,
/// and a number constant is found by name; a vector built from values is
/// not a colour.
#[test]
fn a_shader_colour_and_constant_are_found() {
    let source = "\
const GRID_SPACING: f32 = 24.0;
// vec4<f32>(1.0, 1.0, 1.0, 1.0) in a comment
fn fs() -> vec4<f32> {
    let p = vec4<f32>(c.rgb * a, a);
    let q = vec4<f32>(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
    return premultiply(vec4<f32>(1.0, 1.0, 1.0, 0.09), coverage);
}
";
    let found = scan_wgsl(source);
    assert_eq!(found[0].what, What::Constant("GRID_SPACING".into()));
    assert_eq!(lines(&found, &What::Colour), [6]);
}

/// A shader's other ways to write a colour, `vec4f(` and an untyped
/// `vec4(`, and a constant with no type are found too; a typed constant is
/// found once, not twice.
#[test]
fn a_shader_colour_in_any_form_and_an_untyped_constant_are_found() {
    let source = "\
const SPACING = 24.0;
const FADE = -8.0f;
const SCALE: f32 = 0.9;
const NAME = other;
let a = vec4f(1.0, 1.0, 1.0, 0.09);
let b = vec4(0.5, 0.5, 0.5, 1.0);
let c = vec4f(colour.rgb, 1.0);
";
    let found = scan_wgsl(source);
    let constants: Vec<&What> = found
        .iter()
        .map(|f| &f.what)
        .filter(|w| matches!(w, What::Constant(_)))
        .collect();
    assert_eq!(
        constants,
        [
            &What::Constant("SPACING".into()),
            &What::Constant("FADE".into()),
            &What::Constant("SCALE".into()),
        ]
    );
    assert_eq!(lines(&found, &What::Colour), [5, 6]);
}

/// In `style.rs` every number counts, in any call, constant, or expression,
/// but not a tuple field, a name with digits, or a number in a comment.
#[test]
fn every_number_in_style_rs_counts() {
    let source = "\
pub const TOOLBAR_HEIGHT: f32 = 40.0;
pub const PRIMARY: RoleTokens = role(DARK.buttons.primary, 2.0);
let gutter = scroll.width + 2.0 * scroll.inset;
let x = pair.0 + vec2.y;
// 12 px in a comment
pub const SMALL: f32 = DARK.type_scale.small;
let padding = Padding::symmetric(5.0, 10.0);
";
    assert_eq!(lines(&scan_style(source), &What::Number), [1, 2, 3, 7, 7]);
}

/// A number is a whole literal only: a suffix and underscores are allowed,
/// arithmetic and names are not.
#[test]
fn a_number_is_a_whole_literal() {
    assert_eq!(number("4.0"), Some(4.0));
    assert_eq!(number("-2"), Some(-2.0));
    assert_eq!(number("1_000.5f32"), Some(1000.5));
    assert_eq!(number(" 12 "), Some(12.0));
    assert_eq!(number("2.0 * x"), None);
    assert_eq!(number("SMALL"), None);
    assert_eq!(number("x2"), None);
    assert_eq!(number(""), None);
}
