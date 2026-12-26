//! Gathers the modules' icons, one SVG file each in `icons/`, into a table
//! sorted by module ID (ADR-0088), and the icons of a module's choices into
//! a second one (ADR-0110). No list names the files, so a new module adds
//! its file and edits nothing here.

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
    // A file is a choice's when what stands before its last dot is a module
    // with an icon of its own, as `core.osc.oscillator.shape-saw` is. The
    // hyphen alone does not say so: `core.io.audio-out` is a module.
    let modules: Vec<String> = icons.iter().map(|(id, _)| id.clone()).collect();
    let mut choices: Vec<(String, String, String, (String, String))> = Vec::new();
    icons.retain(|(name, icon)| {
        let Some((id, rest)) = name.rsplit_once('.') else {
            return true;
        };
        if modules.binary_search_by(|module| module.as_str().cmp(id)).is_err() {
            return true;
        }
        let (param, choice) = rest
            .split_once('-')
            .unwrap_or_else(|| panic!("{name}.svg: a choice's icon is named <module ID>.<parameter>-<choice>.svg"));
        if let Some((_, other, ..)) = choices.iter().find(|(module, ..)| module == id) {
            assert_eq!(other, param, "{name}.svg: one parameter picks a module's icon");
        }
        choices.push((id.to_owned(), param.to_owned(), choice.to_owned(), icon.clone()));
        false
    });
    let table = format!(
        "/// Every module's icon, by its ID.\nstatic MODULE_ICONS: &[(&str, Icon)] = &{icons:?};\n\
         /// The icons of modules' choices: the module, the parameter, the choice, and the icon.\n\
         static CHOICE_ICONS: &[(&str, &str, &str, Icon)] = &{choices:?};\n"
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("output directory"));
    fs::write(out.join("module_icons.rs"), table).expect("write the icon table");
}
