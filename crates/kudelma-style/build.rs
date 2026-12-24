//! Gathers the modules' icons, one SVG file each in `icons/`, into a table
//! sorted by module ID (ADR-0088). No list names the files, so a new module
//! adds its file and edits nothing here.

use std::{env, fs, path::PathBuf};

#[path = "src/module_icons/form.rs"]
mod form;

fn main() {
    let folder = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory")).join("icons");
    println!("cargo:rerun-if-changed={}", folder.display());
    println!("cargo:rerun-if-changed=src/module_icons/form.rs");
    let mut icons = Vec::new();
    for entry in fs::read_dir(&folder).expect("the icons folder") {
        let path = entry.expect("an icon file").path();
        let name = path.file_name().expect("a file name").to_string_lossy().into_owned();
        // Hidden files are the system's, such as the .DS_Store that macOS
        // leaves in a folder someone opens.
        if name.starts_with('.') {
            continue;
        }
        let id = name
            .strip_suffix(".svg")
            .unwrap_or_else(|| panic!("{}: not an SVG file", path.display()));
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let (stroke, fill) = form::read(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        icons.push((id.to_owned(), (stroke.to_owned(), fill.to_owned())));
    }
    icons.sort();
    let table = format!("/// Every module's icon, by its ID.\nstatic MODULE_ICONS: &[(&str, Icon)] = &{icons:?};\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("output directory"));
    fs::write(out.join("module_icons.rs"), table).expect("write the icon table");
}
