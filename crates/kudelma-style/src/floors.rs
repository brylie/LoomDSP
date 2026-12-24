//! The accessibility floors (NFR-UX-08; visual-system.md, The floors): what
//! no theme may break, as data and as checks over a [`Style`].
//!
//! No theme holds a floor, so no restyle can lower one: each bound is a
//! number of its own here, never read from a token. Each check walks the
//! definition and returns what breaks it, so the tests run it over
//! [`DARK`](crate::DARK) and over broken copies, and the token export
//! (#949) can report it. A floor's check lands with the issue that first
//! makes it true ([`FLOORS`]).

use crate::measure::{Vision, contrast_ratio};
use crate::{Style, Value};
use kudelma_ui_core::Color;

/// Text against what it is drawn on (WCAG 2.2, SC 1.4.3).
pub const TEXT_CONTRAST: f32 = 4.5;
/// A mark against what it is drawn on (WCAG 2.2, SC 1.4.11).
pub const MARK_CONTRAST: f32 = 3.0;
/// ΔE (CIE76) between every pair of role colours, in every vision.
pub const ROLES_APART: f32 = 14.0;
/// A pair of role colours under this luminance ratio is told apart by a
/// shape or a line, which [`PAIRS`] names.
pub const CLOSE_PAIR: f32 = 1.5;
/// The smallest text, in logical pixels at 100% zoom: the `small` token.
pub const TEXT_SIZE: f32 = 12.0;
/// The narrowest line that is a mark.
pub const MARK_WIDTH: f32 = 1.5;
/// The focus ring's width.
pub const FOCUS_WIDTH: f32 = 2.0;
/// The room between the focus ring and what it marks.
pub const FOCUS_GAP: f32 = 2.0;
/// A port row's height, the port's pointer target.
pub const PORT_ROW: f32 = 26.0;
/// A handle's pointer target.
pub const HANDLE_TARGET: f32 = 24.0;
/// The room between a jack and its activity ring, where it is smallest.
pub const RING_GAP: f32 = 2.0;
/// A response curve face's smallest size, width and height
/// (module-faces.md, A face on a tile).
pub const FACE_RESPONSE_CURVE: (f32, f32) = (120.0, 48.0);
/// A number line face's smallest size, width and height.
pub const FACE_NUMBER_LINE: (f32, f32) = (120.0, 32.0);
/// A phase ring face's smallest size across, with one ring.
pub const FACE_PHASE_RING_ONE: f32 = 48.0;
/// A phase ring face's smallest size across, with two rings.
pub const FACE_PHASE_RING_TWO: f32 = 72.0;
/// A taps face's smallest size, width and height (module-faces.md, The
/// taps face, open point 14).
pub const FACE_TAPS: (f32, f32) = (120.0, 56.0);
/// A taps face's smallest size with its readouts, width and height.
pub const FACE_TAPS_READOUTS: (f32, f32) = (120.0, 64.0);
/// A chain face's smallest size with its readout, width and height
/// (module-faces.md, The chain form).
pub const FACE_CHAIN: (f32, f32) = (120.0, 64.0);
/// The least plot height under a face's title band.
pub const FACE_BAND_PLOT: f32 = 32.0;
/// The circle jack, across its outside edge.
pub const JACK_CIRCLE: f32 = 12.0;
/// The diamond jack, tip to tip.
pub const JACK_DIAMOND: f32 = 13.0;
/// The pill jack, width and height.
pub const JACK_PILL: (f32, f32) = (8.0, 14.0);
/// The square jack, on a side.
pub const JACK_SQUARE: f32 = 11.0;

/// One floor: what it binds, its bound, why, and the issue whose test
/// makes it hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Floor {
    /// The floor's name, as the visual system's table gives it.
    pub name: &'static str,
    /// The tokens it binds, by path or by kind.
    pub binds: &'static str,
    /// Its bound, in words: the constants above hold the numbers.
    pub bound: &'static str,
    /// Why it is a floor.
    pub reason: &'static str,
    /// The issue whose test first makes it true.
    pub lands_with: u32,
}

/// Every floor of the visual system's table.
pub const FLOORS: [Floor; 11] = [
    Floor {
        name: "Text size",
        binds: "type_scale sizes; the canvas's text sizes (canvas.text)",
        bound: "12 px at 100% zoom",
        reason: "The smallest size of the type scale (ADR-0053)",
        lands_with: 942,
    },
    Floor {
        name: "Text contrast",
        binds: "the text roles in TEXT_ROLES",
        bound: "4.5:1 against what it is drawn on",
        reason: "WCAG 2.2, SC 1.4.3",
        lands_with: 942,
    },
    Floor {
        name: "Mark contrast",
        binds: "the twelve role colours on the canvas, the tile, and the face well",
        bound: "3:1 against what it is drawn on",
        reason: "WCAG 2.2, SC 1.4.11",
        lands_with: 942,
    },
    Floor {
        name: "Role colours apart",
        binds: "every pair of the twelve role colours",
        bound: "ΔE 14 (CIE76) in normal vision, protanopia, deuteranopia, and tritanopia",
        reason: "Signal colours and shapes, rule 7",
        lands_with: 942,
    },
    Floor {
        name: "Focus ring",
        binds: "chrome.focus.width, chrome.focus.gap",
        bound: "2 px wide, with a 2 px gap",
        reason: "UI layer, section 6",
        lands_with: 942,
    },
    Floor {
        name: "Mark width",
        binds: "every token of kind Stroke",
        bound: "1.5 px",
        reason: "A thinner line is hard to see for a player with low vision",
        lands_with: 943,
    },
    Floor {
        name: "Jack",
        binds: "the jack size tokens",
        bound: "circle 12 px, diamond 13 px, pill 8 x 14 px, square 11 px, at the outside edge",
        reason: "Jacks",
        lands_with: 943,
    },
    Floor {
        name: "Activity ring gap",
        binds: "the activity ring tokens",
        bound: "2 px between a jack and its ring",
        reason: "The ring reads as a mark of its own, not as the jack's edge",
        lands_with: 943,
    },
    Floor {
        name: "Port row",
        binds: "the port row height",
        bound: "26 px",
        reason: "WCAG 2.2, SC 2.5.8, asks for 24 px",
        lands_with: 945,
    },
    Floor {
        name: "Handle target",
        binds: "a face handle's target",
        bound: "24 px",
        reason: "WCAG 2.2, SC 2.5.8",
        lands_with: 946,
    },
    Floor {
        name: "A face's size",
        binds: "each face kind's minimum size",
        bound: "each kind's minimum (module-faces.md)",
        reason: "Smaller, the picture cannot be read",
        lands_with: 946,
    },
];

/// Where a text role's text is drawn, and so what it is checked on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextOn {
    /// On the canvas, a tile, and a face well.
    Canvas,
    /// On the canvas, a tile, a face well, and a panel's raised fill: a
    /// warning's line in a raised inspector row.
    CanvasAndRaised,
    /// On the app's panels only.
    Panels,
}

/// A role drawn as text, with the token its text takes.
#[derive(Debug, Clone, Copy)]
pub struct TextRole {
    /// The role.
    pub role: &'static str,
    /// The path of the token its text takes.
    pub token: &'static str,
    /// Reads that token.
    pub colour: fn(&Style) -> Color,
    /// What it is drawn on.
    pub on: TextOn,
}

/// The roles drawn as text (visual-system.md, Which roles are text). A role
/// joins in the change that first draws it as text, with its tint where it
/// is under 4.5:1. Light off is never text.
pub const TEXT_ROLES: [TextRole; 4] = [
    TextRole {
        role: "value",
        token: "roles.value",
        colour: |s| s.roles.value,
        on: TextOn::Canvas,
    },
    TextRole {
        role: "phase",
        token: "roles.phase_text",
        colour: |s| s.roles.phase_text,
        on: TextOn::Canvas,
    },
    TextRole {
        role: "warning",
        token: "roles.warning_text",
        colour: |s| s.roles.warning_text,
        on: TextOn::CanvasAndRaised,
    },
    TextRole {
        role: "warning",
        token: "chrome.error_text",
        colour: |s| s.chrome.error_text,
        on: TextOn::Panels,
    },
];

/// Two role colours drawn side by side that are close in lightness, with
/// where they meet and the cue that is not hue (visual-system.md, Pairs
/// drawn side by side; the designer's F9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    /// One role, by name.
    pub a: &'static str,
    /// The other.
    pub b: &'static str,
    /// Where the two meet.
    pub meet: &'static str,
    /// What tells them apart there, other than hue.
    pub cue: &'static str,
}

/// A row of the pairs table.
const fn pair(a: &'static str, b: &'static str, meet: &'static str, cue: &'static str) -> Pair {
    Pair { a, b, meet, cue }
}

/// Jacks of two types, or crossing cables.
const JACKS_MEET: &str = "Jacks in one tile, cables that cross";
/// The jack's shape at each end.
const JACKS_CUE: &str = "The jack's shape (rule 2) at each end of a cable; a port's hover text names its type";
/// A jack beside its activity ring.
const RING_MEET: &str = "A patched jack and its activity ring";
/// The ring is a line outside the jack.
const RING_CUE: &str = "The ring is a line 2 px outside the jack, the jack a fill or an outline of its own shape";
/// A signal beside a value.
const VALUE_MEET: &str = "A jack or a cable beside a knob; the response curve with its orange handle";
/// A value is an arc, a pointer, or a handle.
const VALUE_CUE: &str = "The value is a knob's arc and pointer, or a face's handle; a signal is a jack of its own shape, a cable's strip, or a curve's line";
/// A focused port row beside its jack.
const FOCUS_MEET: &str = "A focused port row beside its jack; a focused tile among cables";
/// The focus ring is a box with a gap.
const FOCUS_CUE: &str = "The focus ring is a box with corners and a gap round what it marks, and stops 2 px short of the jack's activity ring";
/// An assignment beside a modulation jack, cable, or preview line.
const ASSIGN_MEET: &str = "A modulation badge beside an output's jack; an assignment's line over cables; a preview's live shape over its line";
/// An assignment is a pill, an arc, a band, or a dashed line.
const ASSIGN_CUE: &str = "An assignment is the badge's pill with its count, a knob's outer arc, a face's band, or a thin dashed line; a jack is its own shape, a cable a solid strip, a preview's own line solid";
/// A warning beside jacks and cables.
const WARNING_MEET: &str = "A warning on a tile beside its jacks and cables";
/// A warning has its icon and word.
const WARNING_CUE: &str = "The warning's icon and word";
/// A selection beside a cable or jack.
const SELECTION_MEET: &str = "A selected cable inside its white edge; a selected tile's edge beside its jacks";
/// A selection is an outline.
const SELECTION_CUE: &str = "The selection is an outline on both sides of the cable or round the tile; the cable is the strip inside it, and a jack is a shape of its own on the edge";

/// Every pair of the twelve role colours under [`CLOSE_PAIR`] with the dark
/// theme's values, each with its cue. [`close_pairs`] works out every pair,
/// so one that is not here is at least 1.5:1 apart. A new pair under 1.5:1 joins here, in
/// the change that brings it under.
pub const PAIRS: [Pair; 27] = [
    pair("modulation", "pitch", JACKS_MEET, JACKS_CUE),
    pair("audio", "gate", JACKS_MEET, JACKS_CUE),
    pair("audio", "light_on", RING_MEET, RING_CUE),
    pair("gate", "light_on", RING_MEET, RING_CUE),
    pair(
        "phase",
        "light_off",
        "A Phase jack beside an unlit lamp",
        "The lamp is a plain round ring; the Phase jack has its hand",
    ),
    pair("pitch", "value", VALUE_MEET, VALUE_CUE),
    pair("modulation", "value", VALUE_MEET, VALUE_CUE),
    pair("audio", "value", VALUE_MEET, VALUE_CUE),
    pair("gate", "value", VALUE_MEET, VALUE_CUE),
    pair("pitch", "focus", FOCUS_MEET, FOCUS_CUE),
    pair("modulation", "focus", FOCUS_MEET, FOCUS_CUE),
    pair("audio", "focus", FOCUS_MEET, FOCUS_CUE),
    pair("modulation", "assignment", ASSIGN_MEET, ASSIGN_CUE),
    pair("pitch", "assignment", ASSIGN_MEET, ASSIGN_CUE),
    pair("phase", "warning", WARNING_MEET, WARNING_CUE),
    pair("modulation", "warning", WARNING_MEET, WARNING_CUE),
    pair("pitch", "warning", WARNING_MEET, WARNING_CUE),
    pair("gate", "selection", SELECTION_MEET, SELECTION_CUE),
    pair("audio", "selection", SELECTION_MEET, SELECTION_CUE),
    pair(
        "value",
        "focus",
        "The picked part of a range beside its other handle; a focused knob",
        "The picked part's 1.5 px ring; the focus ring is a ring with a gap, the value a fill or an arc",
    ),
    pair(
        "value",
        "light_on",
        "A knob beside a lit lamp",
        "The lamp is a filled circle; the value is an arc and a pointer",
    ),
    pair(
        "value",
        "assignment",
        "A knob's value arc and its assignment arc",
        "The assignment arc sits outside the value arc (rule 4)",
    ),
    pair(
        "assignment",
        "focus",
        "A focused knob with an assignment",
        "The focus ring is a closed box with a gap round the whole control; the assignment is an arc over its depth only, outside the value arc",
    ),
    pair(
        "assignment",
        "warning",
        "A modulated knob whose value field refuses its text; an inspector row with a warning beside a modulation line",
        "The warning's word, its border round the field or the row, and in the inspector its icon; the assignment is an arc or a line",
    ),
    pair(
        "assignment",
        "light_off",
        "A modulated knob beside an unlit lamp",
        "The lamp is a closed ring; the assignment is an arc over the depth only",
    ),
    pair(
        "focus",
        "light_on",
        "A focused port row beside its jack's activity ring",
        "The focus ring is a box with corners round the label, 2 px clear of the activity ring, which is a circle round the jack",
    ),
    pair("warning", "light_off", "A warning beside an unlit lamp", WARNING_CUE),
];

/// The surfaces a role colour is drawn on: the canvas, the tile, and the
/// face well.
pub fn canvas_surfaces(style: &Style) -> [(&'static str, Color); 3] {
    [
        ("surfaces.canvas", style.surfaces.canvas),
        ("surfaces.tile", style.surfaces.tile),
        ("surfaces.face_well", style.surfaces.face_well),
    ]
}

/// The app's panels a chrome colour is drawn on, as the panels' pair test
/// lists them.
pub fn panel_surfaces(style: &Style) -> [(&'static str, Color); 1] {
    [("chrome.panel_fill", style.chrome.panel_fill)]
}

/// The twelve role colours, read through the walk ([`Style::visit`]) as the
/// token export reads them: each token the uses table calls a role, with
/// its name, such as `audio`.
pub fn role_colours(style: &Style) -> Vec<(&'static str, Color)> {
    let list = crate::export::tokens(style);
    crate::uses::COLOUR_USES
        .iter()
        .filter(|entry| entry.what == crate::uses::Use::Role)
        .filter_map(|entry| {
            let colour = list.iter().find(|t| t.path == entry.path)?.value.colour()?;
            Some((entry.path.trim_start_matches("roles."), colour))
        })
        .collect()
}

/// Every colour of the uses table at least its floor on each surface it is
/// checked on, both read through the walk. Returns what breaks it, each
/// `<token> on <surface>: <ratio>:1, under <floor>`.
pub fn uses_hold(style: &Style) -> Vec<String> {
    uses_hold_where(style, |_| true)
}

/// [`uses_hold`] over the entries `keep` passes.
fn uses_hold_where(style: &Style, keep: impl Fn(&crate::uses::ColourUse) -> bool) -> Vec<String> {
    let list = crate::export::tokens(style);
    let colour = |path: &str| list.iter().find(|t| t.path == path).and_then(|t| t.value.colour());
    let mut broken = Vec::new();
    for entry in crate::uses::COLOUR_USES.iter().filter(|entry| keep(entry)) {
        let Some(fore) = colour(entry.path) else {
            broken.push(format!("{}: no such colour token", entry.path));
            continue;
        };
        for (surface, floor) in entry.on {
            let Some(ground) = crate::uses::surface(style, &list, surface) else {
                broken.push(format!("{} on {surface}: no such surface", entry.path));
                continue;
            };
            let ratio = contrast_ratio(fore, ground);
            if ratio < floor.ratio() {
                broken.push(format!(
                    "{} on {surface}: {ratio:.2}:1, under {}",
                    entry.path,
                    floor.word()
                ));
            }
        }
    }
    broken
}

/// Every pair of the twelve role colours at least [`ROLES_APART`] in every
/// vision. Returns what breaks it.
pub fn roles_apart(style: &Style) -> Vec<String> {
    let roles = role_colours(style);
    let mut broken = Vec::new();
    for (i, (a_name, a)) in roles.iter().enumerate() {
        for (b_name, b) in &roles[i + 1..] {
            for vision in Vision::ALL {
                let d = vision.delta_e(*a, *b);
                if d < ROLES_APART {
                    broken.push(format!("roles.{a_name} and roles.{b_name} in {vision:?}: ΔE {d:.1}"));
                }
            }
        }
    }
    broken
}

/// Every role colour at least its floor on the canvas, the tile, and the
/// face well, as the uses table checks it: [`MARK_CONTRAST`], or
/// [`TEXT_CONTRAST`] for the value, which is text too. Returns what breaks
/// it.
pub fn mark_contrast(style: &Style) -> Vec<String> {
    uses_hold_where(style, |entry| entry.what == crate::uses::Use::Role)
}

/// Every text role's token at least [`TEXT_CONTRAST`] on what it is drawn
/// on. Returns what breaks it.
pub fn text_contrast(style: &Style) -> Vec<String> {
    uses_hold_where(style, |entry| TEXT_ROLES.iter().any(|text| text.token == entry.path))
}

/// Every pair of the twelve role colours under [`CLOSE_PAIR`] is named in
/// [`PAIRS`]. Returns each pair that is not.
pub fn close_pairs(style: &Style) -> Vec<String> {
    let roles = role_colours(style);
    let named = |a: &str, b: &str| PAIRS.iter().any(|p| (p.a, p.b) == (a, b) || (p.a, p.b) == (b, a));
    let mut missing = Vec::new();
    for (i, (a_name, a)) in roles.iter().enumerate() {
        for (b_name, b) in &roles[i + 1..] {
            let ratio = contrast_ratio(*a, *b);
            if ratio < CLOSE_PAIR && !named(a_name, b_name) {
                missing.push(format!(
                    "roles.{a_name} and roles.{b_name}: {ratio:.3}:1, with no row in PAIRS"
                ));
            }
        }
    }
    missing
}

/// The floor that binds the number token at `path` of `kind`, if one does:
/// its name and its bound. One table, which the checks below and the token
/// export both read.
pub fn number_floor(path: &str, kind: crate::Kind) -> Option<(&'static str, f32)> {
    path_floor(path).or_else(|| kind_floor(path, kind))
}

/// The floor a kind of token meets wherever it is: a text size, or a
/// stroke, which is a mark.
fn kind_floor(path: &str, kind: crate::Kind) -> Option<(&'static str, f32)> {
    use crate::Kind;
    let text = path.starts_with("type_scale.") || path.starts_with("canvas.text.");
    match kind {
        Kind::Size if text => Some(("text size", TEXT_SIZE)),
        Kind::Stroke => Some(("mark width", MARK_WIDTH)),
        _ => None,
    }
}

/// The floor that binds one token by its path.
fn path_floor(path: &str) -> Option<(&'static str, f32)> {
    Some(match path {
        "chrome.focus.width" => ("focus width", FOCUS_WIDTH),
        "chrome.focus.gap" => ("focus gap", FOCUS_GAP),
        "canvas.tile.row" => ("port row", PORT_ROW),
        "canvas.jack.circle" => ("jack", JACK_CIRCLE),
        "canvas.jack.diamond" => ("jack", JACK_DIAMOND),
        "canvas.jack.pill.0" => ("jack", JACK_PILL.0),
        "canvas.jack.pill.1" => ("jack", JACK_PILL.1),
        "canvas.jack.square" => ("jack", JACK_SQUARE),
        "canvas.ring.gap" => ("ring gap", RING_GAP),
        "faces.handle.target" => ("handle target", HANDLE_TARGET),
        "faces.min.response_curve.0" => ("face size", FACE_RESPONSE_CURVE.0),
        "faces.min.response_curve.1" => ("face size", FACE_RESPONSE_CURVE.1),
        "faces.min.number_line.0" => ("face size", FACE_NUMBER_LINE.0),
        "faces.min.number_line.1" => ("face size", FACE_NUMBER_LINE.1),
        "faces.min.phase_ring_one" => ("face size", FACE_PHASE_RING_ONE),
        "faces.min.phase_ring_two" => ("face size", FACE_PHASE_RING_TWO),
        "faces.min.taps.0" => ("face size", FACE_TAPS.0),
        "faces.min.taps.1" => ("face size", FACE_TAPS.1),
        "faces.min.taps_readouts.0" => ("face size", FACE_TAPS_READOUTS.0),
        "faces.min.taps_readouts.1" => ("face size", FACE_TAPS_READOUTS.1),
        "faces.min.chain.0" => ("face size", FACE_CHAIN.0),
        "faces.min.chain.1" => ("face size", FACE_CHAIN.1),
        "faces.min.band_plot" => ("face size", FACE_BAND_PLOT),
        _ => return None,
    })
}

/// Every number token that a floor in `names` binds, read through the
/// walk, at least its bound. Returns what breaks it, each
/// `<path>: <value> px, under <bound>`.
fn numbers_hold(style: &Style, names: &[&str]) -> Vec<String> {
    let mut broken = Vec::new();
    style.visit(|path, kind, value| {
        let path = path.to_string();
        let Value::Number(n) = value else {
            return;
        };
        // A token may meet two floors, as the focus ring's width is a ring
        // and a mark.
        for (name, bound) in [path_floor(&path), kind_floor(&path, kind)].into_iter().flatten() {
            if names.contains(&name) && n < bound {
                broken.push(format!("{path}: {n} px, under {bound}"));
            }
        }
    });
    broken
}

/// The focus ring at least [`FOCUS_WIDTH`] wide with a [`FOCUS_GAP`] gap.
/// Returns what breaks it.
pub fn focus_ring(style: &Style) -> Vec<String> {
    numbers_hold(style, &["focus width", "focus gap"])
}

/// Every text size of the type scale and of the canvas's text at least
/// [`TEXT_SIZE`]. Returns what breaks it.
pub fn text_size(style: &Style) -> Vec<String> {
    numbers_hold(style, &["text size"])
}

/// A port row at least [`PORT_ROW`] high at 100% zoom: the port's pointer
/// target. Returns what breaks it.
pub fn port_row(style: &Style) -> Vec<String> {
    numbers_hold(style, &["port row"])
}

/// Every jack at least its floor at its outside edge. Returns what breaks
/// it.
pub fn jacks(style: &Style) -> Vec<String> {
    numbers_hold(style, &["jack"])
}

/// The activity ring at least [`RING_GAP`] from every jack where the gap is
/// smallest (`Style::activity_ring` keeps the gap the token says). Returns
/// what breaks it.
pub fn ring_gap(style: &Style) -> Vec<String> {
    numbers_hold(style, &["ring gap"])
}

/// A face handle's pointer target at least [`HANDLE_TARGET`] across. Returns
/// what breaks it.
pub fn handle_target(style: &Style) -> Vec<String> {
    numbers_hold(style, &["handle target"])
}

/// Each face kind's smallest size at least its floor, so no restyle lets a
/// face draw a picture too small to read. Returns what breaks it.
pub fn face_size(style: &Style) -> Vec<String> {
    numbers_hold(style, &["face size"])
}

/// Every token of kind Stroke, a line that is a mark, at least
/// [`MARK_WIDTH`] wide. Returns what breaks it.
pub fn mark_width(style: &Style) -> Vec<String> {
    numbers_hold(style, &["mark width"])
}

/// Every floor whose check has landed, over `style`: what breaks any.
pub fn check(style: &Style) -> Vec<String> {
    // The uses table's check covers the role colours' marks and the text
    // roles' text (`mark_contrast` and `text_contrast` are views of it), so
    // a broken contrast is reported once.
    [
        roles_apart(style),
        close_pairs(style),
        focus_ring(style),
        text_size(style),
        jacks(style),
        ring_gap(style),
        mark_width(style),
        port_row(style),
        handle_target(style),
        face_size(style),
        uses_hold(style),
    ]
    .concat()
}

#[cfg(test)]
mod tests;
