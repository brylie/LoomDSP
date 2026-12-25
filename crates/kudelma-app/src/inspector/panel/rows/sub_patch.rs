//! A sub-patch tile's inspector: its name, ports, Open and mode rows, the
//! rows of its surface items, with a crossing grid's parts under the grid's
//! heading, and its Authors box (sub-patches.md, Editor model).

use super::*;

/// A sub-patch tile's inspector (sub-patches.md, Editor model): its name
/// field, what it is, its ports, Open, its mode rows, each exposed item's
/// row, and its Authors box, `authors` as typed while it has focus.
pub(in crate::inspector::panel) fn sub_patch(
    s: &crate::inspector::SubPatchRows,
    authors: &str,
    shown: Shown,
) -> Element {
    let looks = shown.looks;
    let mut parts = vec![
        Element::field(s.name.clone(), style::HEADING_TEXT, style::CARET_MARGIN)
            .placeholder("Sub-patch name", looks.quiet)
            .padding(style::FIELD_PADDING)
            .sunk_field()
            .width(Length::FILL)
            .key("name")
            .takes_first(ESCAPE)
            .access(Access::new(Role::TextInput, "Sub-patch name")),
        body("Sub-patch", looks.quiet)
            .key("kind")
            .access(Access::label("Sub-patch")),
    ];
    let ports: Vec<Element> = [("Inputs", &s.inputs), ("Outputs", &s.outputs)]
        .into_iter()
        .filter(|(_, ports)| !ports.is_empty())
        .map(|(label, ports)| {
            let words = format!("{label}: {}", ports.join(", "));
            body(&words, looks.text).key(label).access(Access::label(words))
        })
        .collect();
    if !ports.is_empty() {
        parts.push(col(ports).spacing(style::SPACE_GAP).width(Length::FILL).key("ports"));
    }
    parts.push(button_named(
        "open",
        "Open",
        format!("Open {}", s.name),
        ButtonRole::Secondary,
        true,
    ));
    if s.resets_clip {
        parts.push(button("reset_clip", "Reset clip", "Reset clip", ButtonRole::Secondary));
    }
    parts.extend(mode_rows(s, looks));
    parts.extend(super::notes::surface_notes(s, looks));
    if !s.params.is_empty() {
        let pins = s
            .params
            .iter()
            .map(|exposed| usize::from(!exposed.member) + usize::from(exposed.row.exposure.is_some()));
        let shown = Shown {
            pins: pins.max().unwrap_or(0),
            ..shown
        };
        parts.push(rows_column(exposed_runs(&s.params, shown), "exposed"));
        if let Some(add) = &s.add {
            parts.push(super::super::chooser::view(add, looks));
        }
    }
    parts.extend(displays(&s.displays, looks));
    parts.push(Element::text("Authors, one per line", style::BODY_TEXT).colour(looks.quiet));
    parts.push(
        Element::text_area(authors, style::CONTROL_TEXT, style::CARET_MARGIN)
            .placeholder("Author name", looks.quiet)
            .padding(style::FIELD_PADDING)
            .sunk_field()
            .width(Length::FILL)
            .key("authors")
            .takes_first(ESCAPE)
            .access(Access::new(Role::TextInput, "Authors, one per line")),
    );
    col(parts).spacing(style::SPACE_GAP).width(Length::FILL)
}

/// A sub-patch tile's rows for its surface items, in order. The parts of
/// one crossing grid go together under its name, in the heading style, in a
/// group a screen reader hears by that name; each row shows only its
/// crossing ("In 2 to out 1") and keeps the whole name ("Routing: In 2 to
/// out 1") for a screen reader and in its hover text. The rows after a
/// grid start a section's room below it, so they do not read as part of it
/// (visual-system.md, The inspector, A crossing grid's rows).
fn exposed_runs(params: &[crate::inspector::ExposedRow], shown: Shown) -> Vec<Element> {
    let row = |exposed: &crate::inspector::ExposedRow| {
        // The Member control is the select's own: no Unexpose.
        let own = (!exposed.member).then_some(&exposed.own);
        let seen = match &exposed.grid {
            Some(grid) => exposed
                .label
                .strip_prefix(grid.as_str())
                .and_then(|rest| rest.strip_prefix(": ")),
            None => None,
        };
        let seen = seen.unwrap_or(&exposed.label);
        param_row(exposed.module, &exposed.label, seen, &exposed.row, own, shown)
    };
    let mut out = Vec::new();
    let mut after_grid = false;
    let mut at = 0;
    while at < params.len() {
        let grid = params[at].grid.as_ref();
        let end = (at..params.len())
            .find(|&i| params[i].grid.as_ref() != grid)
            .unwrap_or(params.len());
        let run = &params[at..end];
        match grid {
            Some(name) => {
                let heading = Element::text(name.clone(), style::HEADING_TEXT)
                    .colour(shown.looks.quiet)
                    .key("heading");
                let rows = std::iter::once(heading).chain(run.iter().map(row));
                out.push(
                    col(rows)
                        .spacing(style::SIDEBAR_ROW_GAP)
                        .width(Length::FILL)
                        .padding(section_room())
                        .key(crate::inspector::ids::grid_group(name))
                        .access(Access::new(Role::Group, name.clone())),
                );
                after_grid = true;
            }
            None => {
                for (i, exposed) in run.iter().enumerate() {
                    let element = row(exposed);
                    out.push(match (i, after_grid) {
                        (0, true) => element.padding(section_room()),
                        _ => element,
                    });
                }
            }
        }
        at = end;
    }
    out
}

/// The room above a section of the inspector, less the gap between rows
/// that the column adds anyway, as `section` keeps.
fn section_room() -> Padding {
    Padding {
        top: style::SIDEBAR_SECTION_ABOVE - style::SIDEBAR_ROW_GAP,
        ..Padding::all(0.0)
    }
}
