//! `kudelma modules --markdown DIR`: one Markdown help page per module, made
//! from its `ModuleDescriptor` (FR-LIB-11). Spec: `docs/design/help-pages.md`.
//!
//! The descriptor is the one source of truth for names, ports, parameters,
//! and ranges, so the generated part of a page is never edited by hand.
//! Longer notes and an example patch go below [`MARKER`]; regenerating keeps
//! everything after it.

use kudelma_core::{CrossingSpec, ModuleDescriptor, PortSpec, Registry, RoleDescriptor, Widget, WidgetKind};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

/// The line that ends the generated part of a page. Everything below it is
/// hand-written and kept when the page is generated again.
pub const MARKER: &str = "<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->";

/// The note at the top of every generated page.
const GENERATED: &str = "<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->";

/// File name of the index page.
pub const INDEX: &str = "README.md";

/// How to regenerate the pages, for messages.
pub const REGENERATE: &str = "mise run help-pages";

/// File name of a module's page: its ID, such as `core.osc.oscillator.md`.
pub fn file_name(d: &ModuleDescriptor) -> String {
    format!("{}.md", d.id)
}

/// Writes every page and the index into `dir`, keeping the hand-written
/// notes of existing pages. Returns what it did, for the user.
///
/// A page without the marker line is not touched, so hand-written text is
/// never lost. Pages of modules that no longer exist are reported, not
/// deleted, because they may hold notes worth moving.
pub fn write_pages(registry: &Registry, dir: &Path) -> io::Result<Report> {
    std::fs::create_dir_all(dir)?;
    let mut report = Report::default();
    for (path, wanted) in expected(registry, dir)? {
        match wanted {
            Expected::Content(text) => {
                if read_normalized(&path)?.as_deref() != Some(text.as_str()) {
                    std::fs::write(&path, text)?;
                    report.written.push(path);
                }
            }
            Expected::NoMarker => report.no_marker.push(path),
        }
    }
    report.unknown = unknown_pages(registry, dir)?;
    Ok(report)
}

/// Lists every way the pages in `dir` differ from what [`write_pages`]
/// would write. Empty when they are current. Writes nothing.
pub fn stale_pages(registry: &Registry, dir: &Path) -> io::Result<Vec<String>> {
    let mut problems = Vec::new();
    for (path, wanted) in expected(registry, dir)? {
        let name = display_name(&path);
        match wanted {
            Expected::Content(text) => match read_normalized(&path)? {
                None => problems.push(format!("{name} is missing")),
                Some(found) if found != text => problems.push(format!("{name} is out of date")),
                Some(_) => {}
            },
            Expected::NoMarker => problems.push(format!("{name} has no marker line, so it cannot be regenerated")),
        }
    }
    for path in unknown_pages(registry, dir)? {
        problems.push(format!("{} is for a module that does not exist", display_name(&path)));
    }
    Ok(problems)
}

/// What [`write_pages`] did.
#[derive(Debug, Default)]
pub struct Report {
    /// Pages and index written because they were missing or out of date.
    pub written: Vec<PathBuf>,
    /// Existing pages left alone because they have no marker line.
    pub no_marker: Vec<PathBuf>,
    /// Pages whose module is not in the registry.
    pub unknown: Vec<PathBuf>,
}

/// What a file in the help folder should hold.
enum Expected {
    /// This exact text.
    Content(String),
    /// Nothing can be generated: the existing page has no marker line.
    NoMarker,
}

/// Every file the generator owns in `dir`, with what it should hold.
fn expected(registry: &Registry, dir: &Path) -> io::Result<Vec<(PathBuf, Expected)>> {
    let mut files = vec![(dir.join(INDEX), Expected::Content(index(registry)))];
    let modules = registry.browsable().map(|d| (file_name(d), page(d)));
    let roles = registry
        .roles()
        .map(|role| (role_file(role), role_page(registry, role)));
    for (name, generated) in modules.chain(roles) {
        let path = dir.join(name);
        let notes = match read_normalized(&path)? {
            None => Some(String::new()),
            Some(existing) => notes_of(&existing),
        };
        let wanted = match notes {
            Some(notes) => Expected::Content(format!("{generated}{MARKER}\n{notes}")),
            None => Expected::NoMarker,
        };
        files.push((path, wanted));
    }
    Ok(files)
}

/// The text after the marker line, or `None` if the page has no marker.
///
/// Only a line that is exactly the marker counts. A page that quotes the
/// marker inside other text has no marker, so rule 3 keeps it as it is.
fn notes_of(page: &str) -> Option<String> {
    let mut start = 0;
    for line in page.split_inclusive('\n') {
        start += line.len();
        if line.trim_end_matches(['\r', '\n']) == MARKER {
            return Some(page[start..].to_string());
        }
    }
    None
}

/// Reads a file with Windows line endings turned into `\n`, so a checkout
/// that converts line endings does not look stale. `None` if it is missing.
fn read_normalized(path: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text.replace("\r\n", "\n"))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Markdown pages in `dir` that belong to no registered module.
fn unknown_pages(registry: &Registry, dir: &Path) -> io::Result<Vec<PathBuf>> {
    let known: Vec<String> = registry
        .browsable()
        .map(file_name)
        .chain(registry.roles().map(role_file))
        .collect();
    let mut unknown = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // No folder yet: no pages, so none unknown.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(unknown),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.ends_with(".md") && name != INDEX && !known.iter().any(|k| k == name) {
            unknown.push(path);
        }
    }
    unknown.sort();
    Ok(unknown)
}

/// The file name of `path`, for messages.
fn display_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// The index page: every module the browser offers, by family, in browser
/// order, with a link to its page (ADR-0029). A module held back has a page,
/// for the patches that use it, and no row here (help-pages.md).
pub fn index(registry: &Registry) -> String {
    let mut families: BTreeMap<kudelma_core::Family, Vec<&ModuleDescriptor>> = BTreeMap::new();
    for d in registry.offered() {
        families.entry(d.family).or_default().push(d);
    }
    let mut out = String::new();
    out.push_str("# Module help pages\n\n");
    out.push_str(GENERATED);
    out.push_str("\n\n");
    let _ = writeln!(
        out,
        "One page for each built-in module and slot role, made from its descriptor. After you change a descriptor, run `{REGENERATE}` and commit the pages. Longer notes and example patches go below the marker line at the end of a page. See the [help pages specification](../design/help-pages.md)."
    );
    for (family, mut modules) in families {
        modules.sort_by(|a, b| a.name.cmp(b.name).then(a.id.cmp(b.id)));
        let _ = writeln!(out, "\n## {}\n", family.label());
        out.push_str("| Module | ID | Description |\n|---|---|---|\n");
        for d in modules {
            let _ = writeln!(
                out,
                "| [{}]({}) | `{}` | {} |",
                cell(d.name),
                file_name(d),
                d.id,
                cell(d.description)
            );
        }
    }
    out.push_str("\n## Slot roles\n\n| Role | ID | Description |\n|---|---|---|\n");
    for role in registry.roles() {
        let _ = writeln!(
            out,
            "| [{}]({}) | `{}` | {} |",
            role.name,
            role_file(role),
            role.id,
            cell(role.description)
        );
    }
    out
}

/// The generated part of a module's page, up to the marker line.
pub fn page(d: &ModuleDescriptor) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# {}\n\n{GENERATED}\n\n{}\n", d.name, d.description);
    out.push_str("| | |\n|---|---|\n");
    let _ = writeln!(out, "| ID | `{}` |", d.id);
    let _ = writeln!(out, "| Version | {} |", d.version);
    let _ = writeln!(out, "| Family | {} |", d.family.label());
    let _ = writeln!(out, "| Category | {} |", cell(d.category));
    if d.is_held_back() {
        // The website leaves out a page with this row (site/src/lib/help-files.js).
        out.push_str("| Held back | Yes: only patches that already use it have it |\n");
    }
    if !d.roles.is_empty() {
        let links = d
            .roles
            .iter()
            .map(|fills| format!("[{}]({})", fills.role.name, role_file(fills.role)))
            .collect::<Vec<_>>();
        let _ = writeln!(out, "| Fills roles | {} |", links.join(", "));
    }
    // The same reference the app's help view shows (help-pages.md, #451).
    let reference = d.reference();
    out.push_str("\n## Inputs\n\n");
    if reference.inputs.is_empty() {
        out.push_str("None.\n");
    } else {
        out.push_str("| Port | Signal | Unconnected | Description |\n|---|---|---|---|\n");
        for p in &reference.inputs {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                name(&p.label, p.name),
                p.signal_text(),
                p.unconnected,
                cell(p.description)
            );
        }
    }
    out.push_str("\n## Outputs\n\n");
    if reference.outputs.is_empty() {
        out.push_str("None.\n");
    } else {
        out.push_str("| Port | Signal | Polarity | Description |\n|---|---|---|---|\n");
        for p in &reference.outputs {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                name(&p.label, p.name),
                p.signal_text(),
                p.polarity_text(),
                cell(p.description)
            );
        }
    }
    out.push_str("\n## Parameters\n\n");
    if reference.params.is_empty() {
        out.push_str("None.\n");
    } else {
        out.push_str("| Parameter | Range | Default | Description |\n|---|---|---|---|\n");
        for p in &reference.params {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                name(p.label, p.name),
                cell(&p.range),
                cell(&p.default),
                cell(p.description)
            );
        }
    }
    if !d.panel.widgets.is_empty() {
        let _ = writeln!(out, "\n## Panel\n");
        // Audio Out's one widget lies in its port row, so its panel has no
        // size to give.
        if d.panel.width > 0 {
            let _ = writeln!(out, "{} by {} grid units.\n", d.panel.width, d.panel.height);
        }
        for w in d.panel.widgets {
            let _ = writeln!(out, "- {}", widget(d, w));
        }
    }
    out.push('\n');
    out
}

/// The file name shared by the index and links from modules filling the role.
fn role_file(role: &RoleDescriptor) -> String {
    format!("{}.md", role.id)
}

/// The role's contract and the registered modules that fill it.
fn role_page(registry: &Registry, role: &RoleDescriptor) -> String {
    let mut out = format!(
        "# {} slot role\n\n<!-- Generated by `kudelma modules --markdown` from the role descriptor. -->\n\n{}\n\nID `{}` · Version {}\n",
        role.name, role.description, role.id, role.version
    );
    let requirement = |required| if required { "Required" } else { "Optional" };
    for (title, ports) in [("Inputs", role.inputs), ("Outputs", role.outputs)] {
        let _ = writeln!(out, "\n## {title}\n");
        if ports.is_empty() {
            out.push_str("None.\n");
        } else {
            out.push_str("| Port | Signal | Requirement | Description |\n|---|---|---|---|\n");
            for port in ports {
                let _ = writeln!(
                    out,
                    "| {} (`{}`) | {} | {} | {} |",
                    cell(port.label),
                    port.name,
                    port.signal.name(),
                    requirement(port.required),
                    cell(port.description)
                );
            }
        }
    }
    out.push_str("\n## Parameters\n\n");
    if role.params.is_empty() {
        out.push_str("None.\n");
    } else {
        out.push_str("| Parameter | Unit | Values | Requirement | Description |\n|---|---|---|---|---|\n");
        for p in role.params {
            let values = if p.whole { "Whole numbers" } else { "Continuous" };
            let _ = writeln!(
                out,
                "| {} (`{}`) | {} | {values} | {} | {} |",
                cell(p.label),
                p.name,
                cell(p.unit),
                requirement(p.required),
                cell(p.description)
            );
        }
    }
    out.push_str("\n## Modules that fill this role\n\n");
    let parts = registry.parts_by_name(role.id);
    if parts.is_empty() {
        out.push_str("No registered modules fill this role yet.\n");
    }
    for descriptor in parts {
        let _ = writeln!(out, "- [{}]({})", descriptor.name, file_name(descriptor));
    }
    out.push('\n');
    out
}

/// `**Label** (`name`)`, or just the name when there is no label.
fn name(label: &str, name: &str) -> String {
    if label.trim().is_empty() {
        format!("`{name}`")
    } else {
        format!("**{}** (`{name}`)", cell(label))
    }
}

/// A port's label and stable name.
fn port_name(p: &PortSpec) -> String {
    name(p.label, p.name)
}

/// A data slot's label and stable name, or the bare name when the module
/// has no slot by that name.
fn slot(d: &ModuleDescriptor, bound: &str) -> String {
    d.data
        .iter()
        .find(|s| s.name == bound)
        .map_or_else(|| format!("`{bound}`"), |s| name(s.label, s.name))
}

/// A crossing grid, in words: a row for each input and a column for each
/// output, then a line for each cell with its level and its mute, named by
/// `param`. The site reads the "Level" lines to give the module's live
/// example a slider for each level (`site/src/lib/guide.js`).
fn crossings(d: &ModuleDescriptor, spec: &CrossingSpec, param: &dyn Fn(&str) -> String) -> String {
    let ports = |ports: &[PortSpec], names: &[&str]| -> String {
        let labels: Vec<String> = names
            .iter()
            .map(|&bound| {
                ports
                    .iter()
                    .find(|p| p.name == bound)
                    .map_or_else(|| format!("`{bound}`"), port_name)
            })
            .collect();
        labels.join(", ")
    };
    let cells: String = spec
        .cells
        .iter()
        .map(|cell| format!("\n  - Level: {}, mute {}", param(cell.level), param(cell.mute)))
        .collect();
    format!(
        "Crossing grid: a row for each input ({}) and a column for each output ({}). \
         Each cell is one crossing's level and mute:{cells}",
        ports(d.inputs, spec.rows),
        ports(d.outputs, spec.columns),
    )
}

/// One panel widget, in words.
fn widget(d: &ModuleDescriptor, w: &Widget) -> String {
    let param = |bind: &str| {
        d.params
            .iter()
            .find(|p| p.name == bind)
            .map_or_else(|| format!("`{bind}`"), |p| name(p.label, p.name))
    };
    match w.kind {
        WidgetKind::Knob => format!("Knob: {}", param(w.bind())),
        WidgetKind::Fader { .. } => format!("Fader: {}", param(w.bind())),
        WidgetKind::Number { .. } => format!("Number: {}", param(w.bind())),
        WidgetKind::XyPad { y, .. } => format!("XY pad: {}, {}", param(w.bind()), param(y)),
        WidgetKind::Range { high, .. } => format!("Range: {} to {}", param(w.bind()), param(high)),
        WidgetKind::Toggle => format!("Toggle: {}", param(w.bind())),
        WidgetKind::Select => format!("Select: {}", param(w.bind())),
        WidgetKind::TwoWay => format!("Two-way box: {}", param(w.bind())),
        WidgetKind::Button { mode: "", hold } => format!("Button: {} (momentary)", param(hold)),
        WidgetKind::Button { mode, hold } => format!(
            "Button: {} (toggle), {} (momentary), chosen by {}",
            param(w.bind()),
            param(hold),
            param(mode)
        ),
        // The keys: one octave, the octave it plays, and the holds that are
        // never saved (panel-widgets.md, Keys).
        WidgetKind::Keys { octave } => format!(
            "Keys: one octave, C to B, at {}; each key holds one of 12 parameters that are never saved",
            param(octave)
        ),
        WidgetKind::Cases => format!("Rule squares: the 8 cases of {}, each on or off", param(w.bind())),
        WidgetKind::Light => {
            let light = d.displays.iter().find(|v| v.name == w.bind()).map_or_else(
                || format!("`{}`", w.bind()),
                |v| format!("{}: {}", name(v.label, v.name), cell(v.description)),
            );
            format!("Light: {light}")
        }
        WidgetKind::Readout { .. } => {
            let display = d.displays.iter().find(|v| v.name == w.bind()).map_or_else(
                || format!("`{}`", w.bind()),
                |v| format!("{}: {}", name(v.label, v.name), cell(v.description)),
            );
            format!("Readout: {display}")
        }
        WidgetKind::Ring { steps } => {
            // The length goes with the name, as the description is a whole
            // sentence.
            let of = param(steps);
            let display = d.displays.iter().find(|v| v.name == w.bind()).map_or_else(
                || format!("`{}`, out of {of}", w.bind()),
                |v| format!("{}, out of {of}: {}", name(v.label, v.name), cell(v.description)),
            );
            format!("Ring: {display}")
        }
        WidgetKind::Meter if d.meter_display(w).is_some() => {
            let display = d.displays.iter().find(|v| v.name == w.bind()).map_or_else(
                || format!("`{}`", w.bind()),
                |v| format!("{}: {}", name(v.label, v.name), cell(v.description)),
            );
            format!("Meter: {display}")
        }
        WidgetKind::Meter => {
            // Audio Out's is on its input (module-faces.md, The meter in a
            // port row).
            let output = d
                .outputs
                .iter()
                .chain(d.inputs)
                .find(|p| p.name == w.bind())
                .map_or_else(|| format!("`{}`", w.bind()), port_name);
            format!("Level meter: {output}")
        }
        WidgetKind::Scope | WidgetKind::LevelHistory | WidgetKind::Spectrum => {
            let output = d
                .outputs
                .iter()
                .find(|p| p.name == w.bind())
                .map_or_else(|| format!("`{}`", w.bind()), port_name);
            let display = match w.kind {
                WidgetKind::Scope => "Scope",
                WidgetKind::LevelHistory => "Level history",
                _ => "Spectrum",
            };
            format!("{display}: {output}")
        }
        WidgetKind::XyScope { state: true, .. } => "XY scope: the system's own state".to_string(),
        WidgetKind::XyScope { y, .. } => {
            let output = |bound: &str| {
                d.outputs
                    .iter()
                    .find(|p| p.name == bound)
                    .map_or_else(|| format!("`{bound}`"), port_name)
            };
            format!("XY scope: {} across, {} up", output(w.bind()), output(y))
        }
        WidgetKind::Shape { label, .. } => format!("Shape preview: {} (read-only)", name(label, w.bind())),
        // A step grid: its slot, and its lanes in order.
        WidgetKind::Grid { spec } => {
            let slot = slot(d, w.bind());
            if matches!(spec.layout, kudelma_core::GridLayout::Bars { .. }) {
                let one = match spec.unit {
                    kudelma_core::GridUnit::Step => "step",
                    kudelma_core::GridUnit::Partial => "partial",
                };
                return format!("Level bars: {slot}, a bar for each {one}, drawn with a drag");
            }
            let lanes: Vec<&str> = spec.lanes.iter().map(|lane| lane.label).collect();
            format!("Step grid: {slot}, lanes {}", cell(&lanes.join(", ")))
        }
        // A crossing grid: its rows of inputs, its columns of outputs, and
        // each cell's level and mute, which the parameter table lists.
        WidgetKind::Crossings { spec } => crossings(d, spec, &param),
        // A curve: its slot, and what its axes mean.
        WidgetKind::Curve { spec } => {
            let slot = slot(d, w.bind());
            format!(
                "Curve: the points of {slot}, read as {} and {}",
                spec.x_word, spec.y_word
            )
        }
        // An attribute picker: the grid it serves, by its slot.
        WidgetKind::GridShow => {
            let slot = slot(d, w.bind());
            format!("Attribute picker: what the step grid on {slot} shows (Value, Chance, Repeat, Accent)")
        }
        // A chord list: the field it edits, of the chord in its grid's
        // current cell.
        WidgetKind::ChordField { field } => {
            let slot = slot(d, w.bind());
            format!(
                "{} list: the {} of the chord in the current cell of the step grid on {slot}",
                field.label(),
                field.label().to_lowercase()
            )
        }
        // A face: its kind, and what its handles move or what it measures
        // (module-faces.md).
        WidgetKind::Face { face, .. } => {
            let kind = face.kind.words();
            let kind = format!("{}{}", kind[..1].to_uppercase(), &kind[1..]);
            match face.measured_output() {
                Some(output) => {
                    let output = d
                        .outputs
                        .iter()
                        .find(|p| p.name == output)
                        .map_or_else(|| format!("`{output}`"), port_name);
                    // A face that measures draws what its output carries,
                    // not a response the parameters set.
                    format!(
                        "Face: the spectrum measured at {output}, drawn as a {}",
                        face.kind.words()
                    )
                }
                None => {
                    let handles: Vec<String> = face
                        .handle_params()
                        .filter_map(|param| d.params.iter().find(|p| p.name == param))
                        .map(|p| name(p.label, p.name))
                        .collect();
                    if handles.is_empty() {
                        format!("{kind} face")
                    } else {
                        format!("{kind} face, with handles on {}", handles.join(", "))
                    }
                }
            }
        }
        _ => format!("Widget: `{}`", w.bind()),
    }
}

/// Text made safe for a Markdown table cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

#[cfg(test)]
mod tests;
