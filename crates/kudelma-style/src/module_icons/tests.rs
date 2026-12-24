use super::form::read;
use super::{module_icon, module_icon_ids};

/// An icon file with these lines between its first and last.
fn file(lines: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 16 16\">\n{lines}</svg>\n")
}

/// A stroke line.
fn stroke(data: &str) -> String {
    format!(
        "  <path id=\"stroke\" d=\"{data}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.2\" \
         stroke-linecap=\"round\" stroke-linejoin=\"round\"/>\n"
    )
}

/// A fill line.
fn fill(data: &str) -> String {
    format!("  <path id=\"fill\" d=\"{data}\" fill=\"currentColor\" fill-rule=\"evenodd\"/>\n")
}

/// A module finds its icon by its ID, and an ID with no file finds none.
#[test]
fn an_icon_is_found_by_its_module() {
    assert!(module_icon_ids().count() > 0);
    assert_eq!(module_icon("no.such.module"), None);
    assert_eq!(module_icon(""), None);
    for id in module_icon_ids() {
        let (stroke, fill) = module_icon(id).unwrap();
        assert!(stroke.starts_with('M') || fill.starts_with('M'), "{id}");
    }
}

/// A file holds a stroke, a fill, or both, and nothing else.
#[test]
fn a_file_in_another_form_is_refused() {
    let (s, f) = (stroke("M2 8H14"), fill("M7 7H9V9H7Z"));
    assert_eq!(read(&file(&s)), Ok(("M2 8H14", "")));
    assert_eq!(read(&file(&f)), Ok(("", "M7 7H9V9H7Z")));
    assert_eq!(read(&file(&format!("{s}{f}"))), Ok(("M2 8H14", "M7 7H9V9H7Z")));
    let refused = [
        String::new(),
        file(""),
        file(&format!("{f}{s}")),
        file(&format!("{s}{s}")),
        file(&format!("{f}{f}")),
        file(&format!("{s}  <script>alert(1)</script>\n")),
        file(&s.replace("currentColor", "#FFFFFF")),
        file(&stroke("M2 8H14\" onload=\"x")),
        file(&stroke("M2 8Q8 2 14 8")),
        file(&stroke("2 8H14")),
        file(&stroke("")),
        file(&s).replace("0 0 16 16", "0 0 24 24"),
        format!("{}more\n", file(&s)),
        file(&s).trim_end().to_owned(),
    ];
    for text in refused {
        assert!(read(&text).is_err(), "{text}");
    }
}
