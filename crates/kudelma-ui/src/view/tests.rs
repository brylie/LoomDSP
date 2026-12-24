use super::*;

/// A view with the given panels, all in the panels layer.
fn view(panels: &[(&str, u32)]) -> View {
    let mut view = View::new();
    for (key, model) in panels {
        view.panel(UiId::panel(*key), Layer::Panels, *model);
    }
    view
}

/// Section 3, rule 2: an equal model is compared and not changed; a
/// different one is changed.
#[test]
fn an_equal_model_is_not_a_change_and_a_different_one_is() {
    let last = view(&[("toolbar", 1), ("inspector", 2)]);
    assert_eq!(
        view(&[("toolbar", 1), ("inspector", 2)]).changes(Some(&last)).count(),
        0
    );
    assert_eq!(
        view(&[("toolbar", 1), ("inspector", 3)]).changes(Some(&last)).count(),
        1
    );
}

/// A panel added, removed, or moved to another layer is a change, and the
/// order panels are added in is not.
#[test]
fn adding_removing_or_moving_a_panel_is_a_change() {
    let last = view(&[("toolbar", 1), ("inspector", 2)]);
    assert_eq!(
        view(&[("inspector", 2), ("toolbar", 1)]).changes(Some(&last)).count(),
        0
    );
    assert_eq!(view(&[("toolbar", 1)]).changes(Some(&last)).count(), 1);
    assert_eq!(
        view(&[("toolbar", 1), ("inspector", 2), ("browser", 0)])
            .changes(Some(&last))
            .count(),
        1
    );

    let mut moved = View::new();
    moved.panel(UiId::panel("toolbar"), Layer::Overlays, 1u32);
    moved.panel(UiId::panel("inspector"), Layer::Panels, 2u32);
    assert_eq!(moved.changes(Some(&last)).count(), 1);
}

/// A model of another type under the same key is a change.
#[test]
fn a_model_of_another_type_is_a_change() {
    let last = view(&[("toolbar", 1)]);
    let mut other = View::new();
    other.panel(UiId::panel("toolbar"), Layer::Panels, "1");
    assert_eq!(other.changes(Some(&last)).count(), 1);
}

/// A view lists its panels in order and reports its size.
#[test]
fn a_view_lists_its_panels() {
    let built = view(&[("toolbar", 1), ("inspector", 2)]);
    let keys: Vec<_> = built.panels().map(|(key, layer)| (key.to_string(), layer)).collect();
    assert_eq!(
        keys,
        [
            ("toolbar".to_string(), Layer::Panels),
            ("inspector".to_string(), Layer::Panels)
        ]
    );
    assert_eq!(built.len(), 2);
    assert!(!built.is_empty());
    assert!(View::new().is_empty());
    assert!(format!("{built:?}").contains("inspector"));
}

/// Two panels with one key in one view is a mistake, caught in debug
/// builds.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "panel key toolbar is used twice in one view")]
fn a_key_used_twice_panics() {
    view(&[("toolbar", 1), ("toolbar", 2)]);
}

/// A panel with a builder is built when it is new or its model or layer
/// changed, and not when it is the same; a panel with no builder is never
/// built.
#[test]
fn a_panel_is_built_only_when_it_changed() {
    /// One space per unit of the model.
    fn build(count: &u32) -> crate::Element {
        crate::Element::row((0..*count).map(|_| crate::Element::space(crate::Length::Shrink, crate::Length::Shrink)))
    }
    let view = |count: u32, layer: Layer| {
        let mut view = View::new();
        view.panel_with(UiId::panel("list"), layer, count, build);
        view.panel(UiId::panel("drawn elsewhere"), Layer::Panels, count);
        view
    };
    let built = |now: &View, last: Option<&View>| -> Vec<bool> {
        now.built(&now.changes(last))
            .into_iter()
            .map(|(_, _, element)| element.is_some())
            .collect()
    };
    let first = view(2, Layer::Panels);
    assert_eq!(built(&first, None), [true]);
    assert_eq!(built(&view(2, Layer::Panels), Some(&first)), [false]);
    assert_eq!(built(&view(3, Layer::Panels), Some(&first)), [true]);
    assert_eq!(built(&view(2, Layer::Overlays), Some(&first)), [true]);
    let element = first.built(&first.changes(None)).remove(0).2.expect("built");
    assert_eq!(element.children.len(), 2);
}

thread_local! {
    /// How many times a [`Counted`] model was compared, on this thread.
    static COMPARED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A model that counts how often it is compared.
struct Counted(u32);

impl PartialEq for Counted {
    fn eq(&self, other: &Self) -> bool {
        COMPARED.with(|count| count.set(count.get() + 1));
        self.0 == other.0
    }
}

/// A turn compares each panel's model with its last once, however many
/// readers its change set has: the count of changes and the panels to
/// build come from one comparison.
#[test]
fn each_model_is_compared_once_a_turn() {
    /// Nothing to build from the model.
    fn build(_: &Counted) -> crate::Element {
        crate::Element::space(crate::Length::Shrink, crate::Length::Shrink)
    }
    let make = |models: [u32; 3]| {
        let mut view = View::new();
        for (index, model) in models.into_iter().enumerate() {
            view.panel_with(
                UiId::panel("panel").with(index as u64),
                Layer::Panels,
                Counted(model),
                build,
            );
        }
        view
    };
    let last = make([1, 2, 3]);
    let now = make([1, 2, 4]);
    COMPARED.with(|count| count.set(0));
    let changes = now.changes(Some(&last));
    assert_eq!(changes.count(), 1);
    let built: Vec<bool> = now
        .built(&changes)
        .into_iter()
        .map(|(_, _, element)| element.is_some())
        .collect();
    assert_eq!(built, [false, false, true]);
    assert_eq!(COMPARED.with(std::cell::Cell::get), 3, "one comparison for each panel");
}
