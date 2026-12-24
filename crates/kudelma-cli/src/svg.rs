//! A drawing written as an SVG file.

use kudelma_picture::{Drawing, Step};
use kudelma_style::{Icons, Style};
use kudelma_ui_core::Color;
use std::fmt::Write;

/// The fonts a name is drawn in: the app's own where the reader has it.
const FONTS: &str = "Inter, system-ui, sans-serif";

/// Writes `drawing` as an SVG file titled `title`, with `description` as
/// its text alternative. The same drawing always gives the same bytes.
pub fn svg(drawing: &Drawing, style: &Style, title: &str, description: &str) -> String {
    let mut out = String::new();
    // Writing to a `String` never fails.
    let _ = write(&mut out, drawing, style, title, description);
    out
}

/// Writes the parts in the order they are drawn.
fn write(out: &mut String, drawing: &Drawing, style: &Style, title: &str, description: &str) -> std::fmt::Result {
    let (width, height) = (drawing.size.width, drawing.size.height);
    writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.1}" height="{height:.1}" viewBox="0 0 {width:.1} {height:.1}" role="img" aria-labelledby="title description">"#
    )?;
    writeln!(out, r#"<title id="title">{}</title>"#, escape(title))?;
    writeln!(out, r#"<desc id="description">{}</desc>"#, escape(description))?;
    let surfaces = &style.surfaces;
    let map = &style.canvas.map;
    // No edge and no round corners: where the picture is shown decides those.
    writeln!(
        out,
        r#"<rect id="background" width="{width:.1}" height="{height:.1}" fill="{}"/>"#,
        hex(surfaces.canvas),
    )?;
    writeln!(out, r#"<g id="lines" fill="none">"#)?;
    for line in &drawing.lines {
        write!(out, r#"<path d="M{:.1} {:.1}"#, line.start.x, line.start.y)?;
        for step in &line.steps {
            match step {
                Step::Line(to) => write!(out, "L{:.1} {:.1}", to.x, to.y)?,
                Step::Curve([a, b, to]) => write!(
                    out,
                    "C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
                    a.x, a.y, b.x, b.y, to.x, to.y
                )?,
            }
        }
        write!(
            out,
            r#"" stroke="{}" stroke-width="{:.2}""#,
            hex(line.colour),
            line.width
        )?;
        if let Some(dash) = line.dash {
            write!(out, r#" stroke-dasharray="{dash:.1}""#)?;
        }
        writeln!(out, "/>")?;
    }
    writeln!(out, "</g>")?;
    let picture = &style.picture;
    writeln!(
        out,
        r#"<g fill="{}" stroke="{}" stroke-width="{:.1}">"#,
        hex(surfaces.tile),
        hex(surfaces.tile_edge),
        map.tile_edge
    )?;
    for tile in &drawing.tiles {
        // An edge of one pixel is sharp when it is half a pixel in.
        let (rect, inset) = (tile.square, map.tile_edge / 2.0);
        let empty = match tile.icon {
            Some(_) => "",
            None => r#" fill="none" stroke-dasharray="4""#,
        };
        writeln!(
            out,
            r#"<g><title>{}</title><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}"{empty}/></g>"#,
            escape(&tile.title),
            rect.x + inset,
            rect.y + inset,
            rect.width - 2.0 * inset,
            rect.height - 2.0 * inset,
            picture.radius,
        )?;
    }
    writeln!(out, "</g>")?;
    let halo = hex(surfaces.canvas);
    writeln!(
        out,
        r#"<g font-family="{FONTS}" font-size="{:.1}" fill="{}" stroke="{halo}" stroke-width="3" stroke-linejoin="round" paint-order="stroke" text-anchor="middle">"#,
        drawing.text_size,
        hex(surfaces.text)
    )?;
    for tile in &drawing.tiles {
        for (at, text) in &tile.lines {
            writeln!(out, r#"<text x="{:.1}" y="{:.1}">{}</text>"#, at.x, at.y, escape(text))?;
        }
    }
    writeln!(out, "</g>")?;
    let colour = hex(style.icons.colour);
    for (rect, (stroke, fill)) in drawing.tiles.iter().filter_map(|tile| tile.icon) {
        let scale = rect.width / Icons::GRID;
        write!(
            out,
            r#"<g transform="translate({:.1} {:.1}) scale({scale:.4})">"#,
            rect.x, rect.y
        )?;
        if !stroke.is_empty() {
            let width = picture.icon_stroke / scale;
            write!(
                out,
                r#"<path d="{stroke}" fill="none" stroke="{colour}" stroke-width="{width:.2}" stroke-linecap="round" stroke-linejoin="round"/>"#
            )?;
        }
        if !fill.is_empty() {
            write!(out, r#"<path d="{fill}" fill="{colour}" fill-rule="evenodd"/>"#)?;
        }
        writeln!(out, "</g>")?;
    }
    writeln!(out, "</svg>")
}

/// A colour as SVG writes it. Every colour here is opaque.
fn hex(colour: Color) -> String {
    let part = |value: f32| (value * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", part(colour.r), part(colour.g), part(colour.b))
}

/// Text made safe for XML, which has no way to write most control
/// characters: each becomes a space.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if c.is_control() || matches!(c, '\u{FFFE}' | '\u{FFFF}') => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests;
