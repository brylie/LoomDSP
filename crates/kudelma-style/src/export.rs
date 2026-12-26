//! The token export (visual-system.md, Token export and gallery;
//! NFR-OSS-10): every token, written as one JSON file a design tool reads,
//! in the W3C Design Tokens Community Group's format, its first stable
//! release ([`FORMAT`]).
//!
//! - **One list.** [`tokens`] reads every token through [`Style::visit`].
//!   The floors read the same list, so the figures the file gives are the
//!   figures CI checks.
//! - **One fixed path,** [`PATH`]. Only a test writes it, and only with
//!   `KUDELMA_UPDATE_TOKENS=1`; another test builds the file in memory and
//!   compares it with the committed one, byte for byte.
//! - **The same bytes on every platform.** Keys follow the walk's order,
//!   and numbers have one fixed format. The JSON is written here by hand:
//!   the crate keeps its one dependency (ADR-0054).
//!
//! Each token gives its `$type` and `$value` as the format says, its doc
//! comment as `$description`, and Kudelma's own data under
//! `$extensions."org.kudelma"`: its kind, its use, each surface it is
//! checked on with its floor and measured contrast, its nearest role
//! colour, and the floor a number meets. The file's own `$extensions` give
//! the level-of-detail edges, each signal type's jack, the selection and
//! focus tokens, the motion limits, and the icons, which the format has no
//! type for.

use crate::measure::{Vision, contrast_ratio};
use crate::uses::colour_use;
use crate::{Kind, SignalRole, Style, Value};
use kudelma_ui_core::Color;

/// Where the file lives, from the repository's root. Nothing else names
/// where it is written.
pub const PATH: &str = "docs/design/style-tokens.json";

/// The format the file follows.
pub const FORMAT: &str = "W3C Design Tokens Format Module 2025.10";

/// The key Kudelma's own data sits under in `$extensions`.
const VENDOR: &str = "org.kudelma";

/// One token, as the walk gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// Its path, such as `roles.audio`.
    pub path: String,
    /// Its kind.
    pub kind: Kind,
    /// Its value.
    pub value: Value,
}

/// Every token of `style`, in the walk's order.
pub fn tokens(style: &Style) -> Vec<Token> {
    let mut list = Vec::new();
    style.visit(|path, kind, value| {
        list.push(Token {
            path: path.to_string(),
            kind,
            value,
        });
    });
    list
}

/// The kind's word in the file.
const fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Colour => "colour",
        Kind::Size => "size",
        Kind::Spacing => "spacing",
        Kind::Radius => "radius",
        Kind::Stroke => "stroke",
        Kind::Rule => "rule",
        Kind::Ratio => "ratio",
        Kind::Angle => "angle",
        Kind::Duration => "duration",
        Kind::Weight => "weight",
        Kind::Icon => "icon",
        Kind::FontFamily => "font family",
    }
}

/// The format's `$type` for a kind. An icon has none: the file lists the
/// icons under its own `$extensions`.
const fn dtcg_type(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Colour => Some("color"),
        Kind::Size | Kind::Spacing | Kind::Radius | Kind::Stroke | Kind::Rule => Some("dimension"),
        Kind::Ratio | Kind::Angle => Some("number"),
        Kind::Weight => Some("fontWeight"),
        Kind::Duration => Some("duration"),
        Kind::FontFamily => Some("fontFamily"),
        Kind::Icon => None,
    }
}

/// A token's number, in the one fixed format: Rust's shortest form that
/// reads back to the same `f32`, which never uses an exponent.
fn number(value: f32) -> String {
    format!("{value}")
}

/// A colour channel as its 8-bit step.
fn byte(channel: f32) -> u8 {
    (channel.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A colour as the format writes one: sRGB components from 0 to 1, its
/// alpha, and its six-digit hex.
fn colour_value(colour: Color) -> String {
    let [r, g, b] = [colour.r, colour.g, colour.b].map(byte);
    let component = |c: u8| format!("{:.4}", f32::from(c) / 255.0);
    format!(
        "{{ \"colorSpace\": \"srgb\", \"components\": [{}, {}, {}], \"alpha\": {:.4}, \"hex\": \"#{r:02x}{g:02x}{b:02x}\" }}",
        component(r),
        component(g),
        component(b),
        f32::from(byte(colour.a)) / 255.0
    )
}

/// A string as a JSON string.
fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A doc comment as one line: each line trimmed, joined by spaces.
fn description(doc: &str) -> String {
    doc.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The nearest of the twelve role colours to `colour`, other than the
/// token at `path`: the role's path, the ΔE, and the vision in which that
/// distance is smallest.
fn nearest_role(style: &Style, path: &str, colour: Color) -> Option<(String, f32, Vision)> {
    let mut best: Option<(String, f32, Vision)> = None;
    for (name, role) in crate::floors::role_colours(style) {
        let role_path = format!("roles.{name}");
        if role_path == path {
            continue;
        }
        for vision in Vision::ALL {
            let distance = vision.delta_e(colour, role);
            if best.as_ref().is_none_or(|(_, d, _)| distance < *d) {
                best = Some((role_path.clone(), distance, vision));
            }
        }
    }
    best
}

/// A vision's word in the file.
const fn vision_word(vision: Vision) -> &'static str {
    match vision {
        Vision::Normal => "normal",
        Vision::Protanopia => "protanopia",
        Vision::Deuteranopia => "deuteranopia",
        Vision::Tritanopia => "tritanopia",
    }
}

/// A JSON writer that keeps the walk's order and one indent of two spaces.
struct Writer {
    /// The text so far.
    out: String,
    /// For each open object, whether it has a member yet.
    open: Vec<bool>,
}

impl Writer {
    /// Starts the file's object.
    fn new() -> Self {
        Self {
            out: "{".to_string(),
            open: vec![false],
        }
    }

    /// Starts a member `key` of the open object: the comma before it, a
    /// new line, the indent, and the key.
    fn key(&mut self, key: &str) {
        if let Some(has) = self.open.last_mut() {
            if *has {
                self.out.push(',');
            }
            *has = true;
        }
        self.out.push('\n');
        self.out.push_str(&"  ".repeat(self.open.len()));
        self.out.push_str(&string(key));
        self.out.push_str(": ");
    }

    /// A member whose value is already JSON.
    fn raw(&mut self, key: &str, json: &str) {
        self.key(key);
        self.out.push_str(json);
    }

    /// Opens an object member.
    fn open(&mut self, key: &str) {
        self.key(key);
        self.out.push('{');
        self.open.push(false);
    }

    /// Closes the open object.
    fn close(&mut self) {
        let had = self.open.pop().unwrap_or(false);
        if had {
            self.out.push('\n');
            self.out.push_str(&"  ".repeat(self.open.len()));
        }
        self.out.push('}');
    }

    /// Closes every object and ends the file with one newline.
    fn finish(mut self) -> String {
        while !self.open.is_empty() {
            self.close();
        }
        self.out.push('\n');
        self.out
    }
}

/// The floor a number token meets, with its bound, if one binds it.
fn number_floor(path: &str, kind: Kind) -> Option<(&'static str, f32)> {
    crate::floors::number_floor(path, kind)
}

/// The file, built in memory from `style`.
pub fn json(style: &Style) -> String {
    let list = tokens(style);
    let mut docs: Vec<(String, &'static str)> = Vec::new();
    style.describe(|path, doc| docs.push((path.to_string(), doc)));
    let doc = |path: &str| {
        docs.iter()
            .find(|(p, _)| p == path)
            .map(|(_, d)| description(d))
            .filter(|d| !d.is_empty())
    };
    let mut w = Writer::new();
    w.raw(
        "$description",
        &string(&format!(
            "Kudelma's style tokens, the dark theme, in the {FORMAT}. Written from crates/kudelma-style by `KUDELMA_UPDATE_TOKENS=1 cargo test -p kudelma-style`; do not edit it by hand. Its rules: docs/design/visual-system.md."
        )),
    );
    file_extensions(&mut w, style, &list);

    // The tokens, in nested groups that follow each path.
    let mut current: Vec<String> = Vec::new();
    for token in &list {
        if token.kind == Kind::Icon {
            continue;
        }
        let parts: Vec<String> = token.path.split('.').map(str::to_string).collect();
        let (groups, name) = parts.split_at(parts.len() - 1);
        let shared = current.iter().zip(groups).take_while(|(a, b)| a == b).count();
        for _ in shared..current.len() {
            w.close();
        }
        current.truncate(shared);
        for part in &groups[shared..] {
            current.push(part.clone());
            w.open(part);
            let here = current.join(".");
            // A list's item has no doc of its own; its field has.
            if part.parse::<usize>().is_err()
                && let Some(text) = doc(&here)
            {
                w.raw("$description", &string(&text));
            }
        }
        w.open(&name[0]);
        let Some(kind_type) = dtcg_type(token.kind) else {
            w.close();
            continue;
        };
        w.raw("$type", &string(kind_type));
        let value = match (token.kind, token.value) {
            (_, Value::Colour(c)) => colour_value(c),
            (Kind::Ratio | Kind::Angle, Value::Number(n)) => number(n),
            (Kind::Duration, Value::Number(n)) => format!("{{ \"value\": {}, \"unit\": \"ms\" }}", number(n)),
            (_, Value::Number(n)) => format!("{{ \"value\": {}, \"unit\": \"px\" }}", number(n)),
            (_, Value::Weight(weight)) => number(weight.value()),
            (_, Value::Icon(_)) => "null".to_string(),
            (_, Value::FontFamily(name)) => string(name),
        };
        w.raw("$value", &value);
        let own = doc(&token.path).or_else(|| {
            // A list's item takes its list's doc.
            let parent = token.path.rsplit_once('.').map(|(p, _)| p)?;
            doc(parent)
        });
        if let Some(text) = own {
            w.raw("$description", &string(&text));
        }
        w.open("$extensions");
        w.open(VENDOR);
        w.raw("kind", &string(kind_word(token.kind)));
        if token.kind == Kind::Angle {
            w.raw("unit", &string("radian"));
        }
        if let Value::Colour(c) = token.value {
            if let Some(entry) = colour_use(&token.path) {
                w.raw("use", &string(entry.what.word()));
                let checks: Vec<String> = entry
                    .on
                    .iter()
                    .filter_map(|(surface, floor)| {
                        let ground = crate::uses::surface(style, &list, surface)?;
                        Some(format!(
                            "{{ \"surface\": {}, \"floor\": {}, \"contrast\": {:.2} }}",
                            string(surface),
                            string(floor.word()),
                            contrast_ratio(c, ground)
                        ))
                    })
                    .collect();
                w.raw("checked_on", &format!("[{}]", checks.join(", ")));
            }
            if let Some((role, distance, vision)) = nearest_role(style, &token.path, c) {
                w.raw(
                    "nearest_role",
                    &format!(
                        "{{ \"role\": {}, \"delta_e\": {:.1}, \"vision\": {} }}",
                        string(&role),
                        distance,
                        string(vision_word(vision))
                    ),
                );
            }
        }
        if let (Some((name, bound)), Value::Number(_)) = (number_floor(&token.path, token.kind), token.value) {
            w.raw(
                "floor",
                &format!("{{ \"name\": {}, \"at_least\": {} }}", string(name), number(bound)),
            );
        }
        w.close();
        w.close();
        w.close();
    }
    w.finish()
}

/// The file's own `$extensions`: the format, the theme, the
/// level-of-detail edges, each signal type's jack, the selection and focus
/// tokens, the motion limits, and the icons.
fn file_extensions(w: &mut Writer, style: &Style, list: &[Token]) {
    w.open("$extensions");
    w.open(VENDOR);
    w.raw("format", &string(FORMAT));
    w.raw("theme", &string("dark"));

    let zooms = style.detail_zooms();
    w.open("detail");
    w.raw(
        "$description",
        &string("The zoom at which each level-of-detail step begins (visual-system.md, Level of detail)."),
    );
    w.raw("full", &number(zooms.full));
    w.raw("reduced", &number(zooms.reduced));
    w.raw("title", &number(zooms.title));
    w.raw("icon", &number(zooms.icon));
    w.close();

    w.open("jacks");
    w.raw(
        "$description",
        &string("Each signal type's jack at 100% zoom, in px: its shape, its outside size, how far its farthest point reaches, and its activity and hover rings' outer diameters (visual-system.md, How a jack is drawn)."),
    );
    for role in SignalRole::ALL {
        let shape = role.jack();
        let (width, height) = style.jack_size(shape);
        w.open(role.name());
        w.raw("shape", &string(&format!("{shape:?}").to_lowercase()));
        w.raw("size", &format!("[{}, {}]", number(width), number(height)));
        w.raw("reach", &number(style.jack_reach(shape)));
        w.raw("activity_ring", &number(style.activity_ring(shape)));
        w.raw("hover_ring", &number(style.hover_ring(shape, 1.0)));
        w.close();
    }
    w.close();

    w.open("selection_and_focus");
    w.raw(
        "$description",
        &string("The groups of tokens that size the selection edge and the focus ring (visual-system.md, Selection and focus)."),
    );
    w.raw(
        "groups",
        "[\"canvas.selection\", \"chrome.focus\", \"canvas.ring\", \"canvas.hover_ring\"]",
    );
    w.close();

    w.open("motion");
    w.raw(
        "$description",
        &string("How faces move, how reduced motion steps (module-faces.md, rule 5 and Reduced motion), and how long a tile that grew takes to slide (free-places.md)."),
    );
    w.raw(
        "face_tick",
        &format!(
            "{{ \"value\": {}, \"unit\": \"ms\" }}",
            number(crate::limits::FACE_TICK.as_secs_f32() * 1000.0)
        ),
    );
    w.raw(
        "reduced_step",
        &format!(
            "{{ \"value\": {}, \"unit\": \"ms\" }}",
            number(crate::limits::REDUCED_STEP.as_secs_f32() * 1000.0)
        ),
    );
    w.raw(
        "snapshot",
        &format!(
            "{{ \"value\": {}, \"unit\": \"ms\" }}",
            number(crate::limits::SNAPSHOT.as_secs_f32() * 1000.0)
        ),
    );
    w.raw(
        "tile_slide",
        &format!(
            "{{ \"value\": {}, \"unit\": \"ms\" }}",
            number(crate::limits::TILE_SLIDE.as_secs_f32() * 1000.0)
        ),
    );
    w.raw(
        "driven_ring",
        &string("With reduced motion, a ring the transport drives steps once per beat, at the first reading after the beat phase wraps."),
    );
    w.close();

    w.open("icons");
    w.raw(
        "$description",
        &string("Each icon's path data, which the format has no type for (visual-system.md, Family icons)."),
    );
    for token in list.iter().filter(|t| t.kind == Kind::Icon) {
        if let Value::Icon((a, b)) = token.value {
            w.raw(&token.path, &format!("[{}, {}]", string(a), string(b)));
        }
    }
    w.close();

    w.close();
    w.close();
}

#[cfg(test)]
mod tests;
