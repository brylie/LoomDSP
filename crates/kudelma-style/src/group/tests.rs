use crate::{Group, Kind, Path, Value};
use kudelma_ui_core::Color;

crate::group! {
    /// A nested group for the tests.
    pub struct Inner {
        /// A colour.
        colour: Colour,
        /// A radius.
        radius: Radius,
    }
}

crate::group! {
    /// A group with every form a field can take.
    pub struct Outer {
        /// A size.
        size: Size,
        /// A nested group.
        inner: (Inner),
        /// A list of sizes.
        dash: [Size; 2],
        /// A list of groups.
        rows: [(Inner); 2],
        /// A weight.
        weight: Weight,
        /// An icon.
        icon: Icon,
    }
}

crate::group! {
    /// A group with no fields.
    pub struct Empty {}
}

/// An `Outer` with known values.
fn outer() -> Outer {
    let inner = Inner {
        colour: Color::WHITE,
        radius: 2.0,
    };
    Outer {
        size: 1.0,
        inner: inner.clone(),
        dash: [3.0, 4.0],
        rows: [inner.clone(), inner],
        weight: kudelma_ui_core::Weight::Bold,
        icon: ("M0 0", "evenodd"),
    }
}

/// The walk gives every form its path and kind: a nested group adds a
/// part, a list item its index, and the count of tokens matches the
/// macro's count.
#[test]
fn every_form_has_its_path_and_kind() {
    let mut seen = Vec::new();
    let mut path = Path::default();
    outer().visit_in(&mut path, &mut |path: &Path, kind, value| {
        seen.push((path.to_string(), kind, value))
    });
    let paths: Vec<&str> = seen.iter().map(|(p, _, _)| p.as_str()).collect();
    assert_eq!(
        paths,
        [
            "size",
            "inner.colour",
            "inner.radius",
            "dash.0",
            "dash.1",
            "rows.0.colour",
            "rows.0.radius",
            "rows.1.colour",
            "rows.1.radius",
            "weight",
            "icon"
        ]
    );
    assert_eq!(Outer::LEAVES, seen.len());
    assert_eq!(seen[0].1, Kind::Size);
    assert_eq!(seen[1].2.colour(), Some(Color::WHITE));
    assert_eq!(seen[2].1, Kind::Radius);
    assert_eq!(seen[4].2.number(), Some(4.0));
    assert_eq!(seen[9].2, Value::Weight(kudelma_ui_core::Weight::Bold));
    assert_eq!(
        seen[10],
        ("icon".to_owned(), Kind::Icon, Value::Icon(("M0 0", "evenodd")))
    );
    assert_eq!(seen[0].2.colour(), None);
    assert_eq!(seen[1].2.number(), None);
}

/// An empty group holds no token, and its walk meets none.
#[test]
fn an_empty_group_has_no_token() {
    assert_eq!(Empty::LEAVES, 0);
    let mut count = 0;
    Empty {}.visit_in(&mut Path::default(), &mut |_: &Path, _, _| count += 1);
    assert_eq!(count, 0);
}

/// A path names its group, and an empty path has none.
#[test]
fn a_path_names_its_group() {
    let mut path = Path::default();
    assert_eq!(path.group(), None);
    path.push_index(0);
    assert_eq!(path.group(), None, "an index is not a group");
    path.pop();
    path.push("roles");
    path.push("audio");
    assert_eq!(path.group(), Some("roles"));
    assert_eq!(path.to_string(), "roles.audio");
}
