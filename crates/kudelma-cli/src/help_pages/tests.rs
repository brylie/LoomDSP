use super::*;
use kudelma_core::PortDefault;
use kudelma_modules::{filter, route, test_modules};
use kudelma_test::TempDir;

/// The committed folder of help pages.
fn docs_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/modules")
}

/// A fresh, empty folder for one test, in the system's temporary folder,
/// removed when the guard drops, even when the test panics.
fn temp_dir(name: &str) -> TempDir {
    TempDir::new(&format!("help-pages-{name}"))
}

/// The pages in `docs/modules` match the descriptors. When this fails,
/// a descriptor changed and its page was not regenerated.
#[test]
fn committed_pages_are_current() {
    let problems = stale_pages(&kudelma_modules::registry(), &docs_dir()).unwrap();
    assert!(
        problems.is_empty(),
        "The module help pages in docs/modules do not match the module descriptors:\n  {}\n\
             Regenerate them with `{REGENERATE}` (or `cargo run -p kudelma-cli -- modules --markdown docs/modules`), \
             check the diff, and commit the pages.",
        problems.join("\n  ")
    );
}

/// Only a whole line counts as the marker. A page that quotes it inside
/// other text has no marker, so its hand-written text is never cut.
#[test]
fn the_marker_counts_only_as_a_whole_line() {
    assert_eq!(notes_of(&format!("# A\n{MARKER}\nnotes\n")).as_deref(), Some("notes\n"));
    assert_eq!(
        notes_of(&format!("# A\r\n{MARKER}\r\nnotes\r\n")).as_deref(),
        Some("notes\r\n")
    );
    assert_eq!(notes_of(&format!("# A\n{MARKER}")).as_deref(), Some(""));
    assert_eq!(
        notes_of(&format!("Keep the line `{MARKER}` when you edit.\nmine\n")),
        None
    );
    assert_eq!(notes_of("# A\nno marker\n"), None);
}

/// Notes below the marker survive regeneration, and a second run writes
/// nothing.
#[test]
fn regenerating_keeps_notes() {
    let registry = kudelma_modules::registry();
    let temp = temp_dir("notes");
    let dir = temp.path();
    let first = write_pages(&registry, dir).unwrap();
    assert_eq!(
        first.written.len(),
        registry.browsable().count() + registry.roles().count() + 1
    );
    assert!(stale_pages(&registry, dir).unwrap().is_empty());

    let d = registry.iter().next().unwrap();
    let path = dir.join(file_name(d));
    let notes = "## Notes\n\nPlay it slowly.\n";
    let text = std::fs::read_to_string(&path).unwrap();
    let edited = text.replacen(&format!("# {}", d.name), "# Old title", 1) + notes;
    std::fs::write(&path, edited).unwrap();
    assert_eq!(stale_pages(&registry, dir).unwrap().len(), 1);

    let second = write_pages(&registry, dir).unwrap();
    assert_eq!(second.written, vec![path.clone()]);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with(&format!("# {}\n", d.name)));
    assert!(text.ends_with(&format!("{MARKER}\n{notes}")));
    assert!(write_pages(&registry, dir).unwrap().written.is_empty());
}

/// A page without the marker is left alone, and pages of unknown modules
/// are reported, not deleted.
#[test]
fn unmarked_and_unknown_pages_are_kept() {
    let registry = kudelma_modules::registry();
    let temp = temp_dir("unknown");
    let dir = temp.path();
    let d = registry.iter().next().unwrap();
    let page = dir.join(file_name(d));
    std::fs::write(&page, "My own page.\n").unwrap();
    let old = dir.join("core.gone.module.md");
    std::fs::write(&old, "Old notes.\n").unwrap();

    let report = write_pages(&registry, dir).unwrap();
    assert_eq!(report.no_marker, vec![page.clone()]);
    assert_eq!(report.unknown, vec![old.clone()]);
    assert_eq!(std::fs::read_to_string(&page).unwrap(), "My own page.\n");
    assert!(old.exists());
    let problems = stale_pages(&registry, dir).unwrap();
    assert_eq!(problems.len(), 2, "{problems:?}");
}

/// Windows line endings in a checkout do not make pages stale.
#[test]
fn crlf_pages_are_current() {
    let registry = kudelma_modules::registry();
    let temp = temp_dir("crlf");
    let dir = temp.path();
    write_pages(&registry, dir).unwrap();
    let path = dir.join(INDEX);
    let text = std::fs::read_to_string(&path).unwrap().replace('\n', "\r\n");
    std::fs::write(&path, text).unwrap();
    assert!(stale_pages(&registry, dir).unwrap().is_empty());
}

/// A page lists every port and parameter with its label, name, range,
/// and unit.
#[test]
fn page_lists_ports_and_parameters() {
    let registry = kudelma_modules::registry();
    for d in registry.iter() {
        let text = page(d);
        assert!(text.starts_with(&format!("# {}\n", d.name)));
        // An input whose label follows a mode has every label.
        let reference = d.reference();
        for p in reference.inputs.iter().chain(&reference.outputs) {
            assert!(text.contains(&name(&p.label, p.name)), "{} {}", d.id, p.name);
        }
        for (index, p) in d.params.iter().enumerate() {
            let range = cell(&d.range_text_at_defaults(index).unwrap_or_default());
            assert!(text.contains(&format!("| {} | {} |", name(p.label, p.name), range)));
        }
    }
}

/// Helpers that turn descriptor values into words.
#[test]
fn values_read_as_words() {
    assert_eq!(cell("a | b"), "a \\| b");
    assert_eq!(kudelma_core::number_text(-0.0), "0");
    assert_eq!(kudelma_core::number_text(0.25), "0.25");
    assert_eq!(kudelma_core::number_text(20000.0), "20000");
    assert_eq!(PortDefault::BarPhase.text(), "bar phase");
    assert_eq!(PortDefault::BeatPhase.text(), "beat phase");
    assert_eq!(PortDefault::Playing.text(), "play gate");
    assert_eq!(PortDefault::TransportReset.text(), "transport reset");
    assert_eq!(PortDefault::Value(1.0).text(), "1");
    assert_eq!(name("", "x"), "`x`");
    assert_eq!(notes_of("no marker"), None);
    assert_eq!(notes_of(&format!("a\n{MARKER}\nb\n")).as_deref(), Some("b\n"));
}

/// A page's example: the body of its one block marked `ron example`
/// (help-pages.md, rule 8), or why there is none to check.
fn page_example(notes: &str) -> Result<&str, String> {
    match kudelma_core::example_in(notes) {
        Ok(Some(example)) => Ok(example),
        Ok(None) => Err("has no ```ron example block in its notes".to_string()),
        Err(e) => Err(e.to_string()),
    }
}

/// An example without its marker fails the page checks, rather than
/// passing as a page with no example (help-pages.md, rule 8, #451).
#[test]
fn an_unmarked_example_fails_the_page_checks() {
    assert_eq!(page_example("```ron example\nPatch()\n```\n"), Ok("Patch()\n"));
    assert!(
        page_example("```ron\nPatch()\n```\n")
            .unwrap_err()
            .contains("mark the example")
    );
    assert!(page_example("no example").is_err());
    let unmarked =
        "This is the example patch [Drums](../../patch-library/patches/drums.ron).\n\n```ron\nPatch()\n```\n";
    assert!(stale_copy(unmarked, "Patch()\n").is_some());
}

/// Every built-in module has an example patch in its help page (FR-LIB-11).
/// The patch must parse, contain the module, and compile cleanly into a schedule.
#[test]
fn example_patches_in_pages_are_valid() {
    let registry = kudelma_modules::registry();
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/modules"));
    for d in registry.browsable() {
        let path = dir.join(file_name(d));
        let text = read_normalized(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
            .unwrap_or_else(|| panic!("{} is missing", path.display()));
        let notes = notes_of(&text).unwrap_or_else(|| panic!("{} has no marker line", path.display()));
        let ron_snippet = page_example(&notes).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
        let patch = kudelma_patch::Patch::from_ron(ron_snippet)
            .unwrap_or_else(|e| panic!("{} example patch failed to parse: {e}", path.display()));
        let expected_prefix = format!("{}@", d.id);
        let has_module = patch
            .modules
            .iter()
            .any(|m| m.kind.starts_with(&expected_prefix) || m.kind == d.id);
        assert!(
            has_module,
            "{} example patch does not contain module {}",
            path.display(),
            d.id
        );
        let mut parts = kudelma_core::create_engine(registry.clone(), kudelma_core::EngineConfig::default());
        patch
            .load_into(&mut parts.controller)
            .unwrap_or_else(|e| panic!("{} example patch failed to load into controller: {e}", path.display()));
    }
}

/// The words that mark a help page's example as a copy of a shipped patch:
/// "This is the example patch [Name](../../patch-library/patches/name.ron)."
const COPY_OF: &str = "This is the example patch [";

/// The shipped patch a page's example copies, as a path from the
/// repository root, when the notes say "This is the example patch" and
/// link it. None for an example written for the page alone.
fn copied_patch(notes: &str) -> Option<&str> {
    let after = &notes[notes.find(COPY_OF)? + COPY_OF.len()..];
    let link = &after[after.find("](")? + 2..];
    let path = &link[..link.find(')')?];
    path.strip_prefix("../../")
}

/// The first line where a page's example differs from the shipped patch
/// it copies, given that patch's text, or None when it is an exact copy.
/// An example without its marker is never a copy.
fn stale_copy(notes: &str, shipped: &str) -> Option<String> {
    let snippet = match page_example(notes) {
        Ok(snippet) => snippet,
        Err(why) => return Some(why),
    };
    let shipped = shipped.replace("\r\n", "\n");
    (snippet != shipped).then(|| {
        let line = snippet
            .lines()
            .zip(shipped.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(snippet.lines().count().min(shipped.lines().count()));
        format!("line {}", line + 1)
    })
}

/// A page whose example says it is a shipped patch holds an exact copy of
/// that patch, so the page never drifts from the file. The help-page
/// generator keeps the notes as written, so only this test sees a stale
/// copy.
#[test]
fn an_example_that_copies_a_shipped_patch_matches_it() {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let mut copies = 0;
    for d in kudelma_modules::registry().browsable() {
        let path = root.join("docs/modules").join(file_name(d));
        let Some(text) = read_normalized(&path).ok().flatten() else {
            continue;
        };
        let Some(notes) = notes_of(&text) else { continue };
        let Some(patch) = copied_patch(&notes) else { continue };
        let shipped = std::fs::read_to_string(root.join(patch))
            .unwrap_or_else(|e| panic!("{} links {patch}, which cannot be read: {e}", path.display()));
        if let Some(why) = stale_copy(&notes, &shipped) {
            panic!(
                "{}: the example differs from {patch}: {why}. Copy the file into the page again, in a ```ron example block.",
                path.display()
            );
        }
        copies += 1;
    }
    assert!(
        copies > 0,
        "no page copies a shipped patch, so this test checks nothing"
    );
}

/// A copy that differs from its patch by one line is stale, and says where.
#[test]
fn a_stale_copy_of_a_shipped_patch_is_found() {
    let notes = "This is the example patch [Drums](../../patch-library/patches/drums.ron).\n\n```ron example\nPatch(\n  a: 1,\n)\n```\n";
    assert_eq!(copied_patch(notes), Some("patch-library/patches/drums.ron"));
    assert_eq!(stale_copy(notes, "Patch(\n  a: 1,\n)\n"), None);
    assert_eq!(stale_copy(notes, "Patch(\n  a: 2,\n)\n").as_deref(), Some("line 2"));
    assert_eq!(copied_patch("```ron\nPatch()\n```\n"), None);
}

/// Role help names limitations and links in both directions.
#[test]
fn role_help_lists_ports_and_modules_with_reciprocal_links() {
    let registry = kudelma_modules::registry();
    let role = &kudelma_core::roles::FILTER;
    let role_page = role_page(&registry, role);
    assert!(role_page.contains("Cutoff (`cutoff`)"));
    assert!(role_page.contains("| Optional |"));
    assert!(role_page.contains("| Required |"));
    assert!(role_page.contains("[Multimode Filter](core.filter.multimode.md)"));
    let filter = &filter::SVF;
    assert!(page(filter).contains("[Filter](core.role.filter.md)"));
}

/// A step grid reads as its slot and its lanes, in order.
#[test]
fn a_step_grid_names_its_slot_and_lanes() {
    let d = &test_modules::SEQUENCE;
    assert_eq!(
        widget(d, &d.panel.widgets[1]),
        "Step grid: **Steps** (`pattern`), lanes Gate and value, Gate, Value, Chord"
    );
    assert_eq!(
        widget(d, &d.panel.widgets[0]),
        "Attribute picker: what the step grid on **Steps** (`pattern`) shows (Value, Chance, Repeat, Accent)"
    );
}

/// Every saved value in every help page's example patch lies within its
/// parameter's range. The controller clamps a value outside it without a
/// word, so an Amplifier `gain` of -12, written as if in dB, loads as 0 and
/// the example plays silence.
#[test]
fn example_patch_values_are_in_range() {
    let registry = kudelma_modules::registry();
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/modules"));
    let mut wrong = Vec::new();
    for d in registry.browsable() {
        let path = dir.join(file_name(d));
        let Some(text) = read_normalized(&path).ok().flatten() else {
            continue;
        };
        let Some(notes) = notes_of(&text) else { continue };
        let Ok(snippet) = page_example(&notes) else { continue };
        let patch = kudelma_patch::Patch::from_ron(snippet).expect("checked by example_patches_in_pages_are_valid");
        for module in &patch.modules {
            let id = module.kind.split('@').next().unwrap_or(&module.kind);
            let Some(descriptor) = kudelma_modules::ALL.iter().find(|m| m.id == id) else {
                continue;
            };
            for (name, value) in &module.params {
                let Some(spec) = descriptor.params.iter().find(|p| p.name == name) else {
                    continue;
                };
                match spec.read_saved(value) {
                    Err(problem) => wrong.push(format!("{}: {id}: {problem}", path.display())),
                    Ok(value) if !(spec.min..=spec.max).contains(&value) => wrong.push(format!(
                        "{}: {id} `{name}` is {value}, outside {} to {}",
                        path.display(),
                        spec.min,
                        spec.max
                    )),
                    Ok(_) => {}
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A curve reads as its slot, by its label and its name, and its two axis
/// words.
#[test]
fn a_curve_names_its_slot_and_axis_words() {
    let d = &test_modules::SEQUENCE;
    let on = |slot| {
        (d.panel.widgets.iter())
            .find(|w| matches!(w.kind, WidgetKind::Curve { .. }) && w.bind() == slot)
            .unwrap()
    };
    assert_eq!(
        widget(d, on("curve")),
        "Curve: the points of **Curve** (`curve`), read as time and level"
    );
    assert_eq!(
        widget(d, on("shape")),
        "Curve: the points of **Shape** (`shape`), read as phase and level"
    );
}

/// A crossing grid reads as its rows of inputs and its columns of outputs,
/// then a line for each cell with its level and its mute.
#[test]
fn a_crossing_grid_names_its_rows_columns_and_cells() {
    let d = &route::MATRIX;
    let text = widget(d, &d.panel.widgets[0]);
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some(
            "Crossing grid: a row for each input (**In 1** (`in1`), **In 2** (`in2`), **In 3** (`in3`), \
             **In 4** (`in4`)) and a column for each output (**Out 1** (`out1`), **Out 2** (`out2`), \
             **Out 3** (`out3`), **Out 4** (`out4`)). Each cell is one crossing's level and mute:"
        )
    );
    assert_eq!(
        lines.next(),
        Some("  - Level: **In 1 to out 1** (`in1_to_out1`), mute **Mute in 1 to out 1** (`mute_in1_to_out1`)")
    );
    assert_eq!(lines.count(), 15, "a line for each of the 16 cells");
}

/// A module held back keeps its page, which says so, and its place in no
/// list: the index leaves it out, and no page of a module that is offered
/// sends the reader to it (help-pages.md, Modules held back).
#[test]
fn a_module_held_back_has_a_page_and_no_link_to_it() {
    let registry = kudelma_modules::registry();
    let held: Vec<_> = registry.browsable().filter(|d| d.is_held_back()).collect();
    assert!(!held.is_empty());
    let index = index(&registry);
    for d in held {
        assert!(page(d).contains("\n| Held back | "), "{}", d.id);
        let link = format!("({})", file_name(d));
        assert!(!index.contains(&link), "{}", d.id);
        for other in registry.offered() {
            assert!(!page(other).contains("| Held back | "), "{}", other.id);
            let text = std::fs::read_to_string(docs_dir().join(file_name(other))).unwrap();
            assert!(!text.contains(&link), "{} links to {}", other.id, d.id);
        }
    }
}

/// The example on the page of a module that is offered uses no module and no
/// choice held back, as no library patch does (patch-library.md, What is
/// left out).
#[test]
fn no_example_uses_anything_held_back() {
    let registry = kudelma_modules::registry();
    for d in registry.offered() {
        let text = std::fs::read_to_string(docs_dir().join(file_name(d))).unwrap();
        let example = page_example(&text).unwrap_or_else(|why| panic!("{}: {why}", d.id));
        let patch = kudelma_patch::Patch::from_ron(example).unwrap();
        let prepared = patch
            .prepare(kudelma_modules::registry(), Default::default(), None)
            .unwrap();
        for (_, node) in prepared.parts.controller.graph().nodes() {
            assert!(!node.descriptor.is_held_back(), "{}", d.id);
            for (spec, value) in node.descriptor.params.iter().zip(&node.params) {
                let place = (value - spec.min).round() as u32;
                assert!(!spec.options.held_back.contains(&place), "{}: {}", d.id, spec.name);
            }
        }
    }
}
