//! Item keys in the file.

use super::*;

/// An item called `name` of module 3.
fn exposed(name: &str, item: ItemRef, range: Option<(f32, f32)>) -> Exposed {
    Exposed {
        hover: None,
        name: name.into(),
        module: 3,
        item,
        range,
        grid: None,
    }
}

/// Each kind is written with its own key, as a plain string, and reads back
/// the same.
#[test]
fn each_kind_has_its_own_key_in_the_file() {
    let cases = [
        (
            exposed("Cutoff", ItemRef::param("cutoff"), Some((20.0, 8000.0))),
            r#"(name:"Cutoff",module:3,param:"cutoff",range:Some((20.0,8000.0)))"#,
        ),
        (
            exposed("Level", ItemRef::display("level"), None),
            r#"(name:"Level",module:3,display:"level")"#,
        ),
        (
            exposed("Out", ItemRef::output("out"), None),
            r#"(name:"Out",module:3,output:"out")"#,
        ),
    ];
    for (item, text) in cases {
        assert_eq!(ron::to_string(&item).unwrap(), text);
        assert_eq!(ron::from_str::<Exposed>(text).unwrap(), item);
        // The example files write the name of the struct.
        assert_eq!(ron::from_str::<Exposed>(&format!("Exposed{text}")).unwrap(), item);
    }
}

/// An entry with no key, with two keys, with the old `grid` key, or with a
/// range on a display is refused, and the message names the item.
#[test]
fn a_bad_entry_is_refused_by_name() {
    let cases = [
        (
            r#"(name: "Level", module: 3)"#,
            "exposed item `Level` needs one of `param`, `display`, `output`, and `control`",
        ),
        (
            r#"(name: "Level", module: 3, param: "gain", display: "level")"#,
            "exposed item `Level` has more than one of `param`, `display`, `output`, and `control`",
        ),
        (
            r#"(name: "Level", module: 3, display: "level", output: "out")"#,
            "exposed item `Level` has more than one of `param`, `display`, `output`, and `control`",
        ),
        (
            r#"(name: "Level", module: 3, display: "level", range: Some((0.0, 1.0)))"#,
            "exposed item `Level` is not a parameter, and only a parameter has a range",
        ),
        (
            r#"(name: "Level", module: 3, output: "out", range: Some((0.0, 1.0)))"#,
            "exposed item `Level` is not a parameter, and only a parameter has a range",
        ),
        (
            r#"(name: "Routing", module: 3, grid: "crossings")"#,
            "exposed item `Routing` uses `grid`, which is now `control`: write `control: \"crossings\"`",
        ),
    ];
    for (text, words) in cases {
        let error = ron::from_str::<Exposed>(text).unwrap_err().to_string();
        assert!(error.contains(words), "{error} lacks {words}");
    }
}

/// A hover text is written as a plain string after the range, reads back
/// the same, and is absent from the file when unset.
#[test]
fn a_hover_text_is_kept_in_the_file() {
    let item = Exposed {
        hover: Some("Higher notes die sooner.".into()),
        ..exposed("Ring", ItemRef::param("value"), Some((0.8, 0.99)))
    };
    let text = r#"(name:"Ring",module:3,param:"value",range:Some((0.8,0.99)),hover:"Higher notes die sooner.")"#;
    assert_eq!(ron::to_string(&item).unwrap(), text);
    assert_eq!(ron::from_str::<Exposed>(text).unwrap(), item);
}
