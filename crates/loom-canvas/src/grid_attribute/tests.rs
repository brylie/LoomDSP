use super::*;

/// Each attribute's place in the list finds it again, and Value comes first
/// as the normal view.
#[test]
fn an_attribute_is_found_by_its_place() {
    for attribute in GridAttribute::ALL {
        assert_eq!(GridAttribute::from_index(attribute.index()), Some(attribute));
    }
    assert_eq!(GridAttribute::default(), GridAttribute::Value);
    assert_eq!(GridAttribute::ALL[0], GridAttribute::Value);
    assert_eq!(GridAttribute::from_index(4), None);
    let names: Vec<_> = GridAttribute::ALL.iter().map(|a| a.name()).collect();
    assert_eq!(names, ["Value", "Chance", "Repeat", "Accent"]);
}
