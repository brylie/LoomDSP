//! The one form an icon file has, written and read (visual-system.md,
//! Module icons). The build script reads the files with this too, so it
//! uses the standard library alone.

/// The file's first line.
const HEAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">"#;
/// What is before and after the path data of the stroke.
const STROKE: (&str, &str) = (
    r#"  <path id="stroke" d=""#,
    r#"" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/>"#,
);
/// What is before and after the path data of the fill.
const FILL: (&str, &str) = (
    r#"  <path id="fill" d=""#,
    r#"" fill="currentColor" fill-rule="evenodd"/>"#,
);
/// The file's last line.
const TAIL: &str = "</svg>";

/// The stroke and the fill path of an icon file, either empty when the file
/// has none, or what is wrong with it.
pub fn read(file: &str) -> Result<(&str, &str), String> {
    let mut lines = file.lines();
    if lines.next() != Some(HEAD) {
        return Err(format!("the first line is not {HEAD}"));
    }
    let (mut stroke, mut fill) = ("", "");
    for line in lines.by_ref() {
        if line == TAIL {
            break;
        }
        if let Some(data) = between(line, STROKE).filter(|_| stroke.is_empty() && fill.is_empty()) {
            stroke = path(data)?;
        } else if let Some(data) = between(line, FILL).filter(|_| fill.is_empty()) {
            fill = path(data)?;
        } else {
            return Err(format!(
                "this line is not one stroke path, then one fill path, then {TAIL}: {line}"
            ));
        }
    }
    if !file.ends_with("</svg>\n") || lines.next().is_some() {
        return Err(format!("the file does not end with one line {TAIL}"));
    }
    if stroke.is_empty() && fill.is_empty() {
        return Err("the file has no path".into());
    }
    Ok((stroke, fill))
}

/// The text between a line's fixed start and end.
fn between<'a>(line: &'a str, (start, end): (&str, &str)) -> Option<&'a str> {
    line.strip_prefix(start)?.strip_suffix(end)
}

/// Path data of lines, cubic curves, and arcs, starting with a move, as the
/// app's own rasteriser reads it.
fn path(data: &str) -> Result<&str, String> {
    if !data.starts_with('M') {
        return Err(format!("the path does not start with M: {data}"));
    }
    match data.chars().find(|c| !"MLHVCSAZmlhvcsaz0123456789.- ".contains(*c)) {
        Some(c) => Err(format!(
            "the path has `{c}`, which is no line, curve, arc, or number: {data}"
        )),
        None => Ok(data),
    }
}
