//! What a parameter's Set to now may read (p1-modules.md, LFO).

use super::*;

/// Set to now names a display value of the module, not a trigger, which
/// reading would take, and stands on a smooth parameter only: a whole number
/// has no place to copy.
#[test]
fn set_to_now_needs_a_display_value_and_a_smooth_parameter() {
    macro_rules! with {
        ($param:expr) => {{
            static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
                id: "test.now",
                version: 1,
                name: "Now",
                category: "Test",
                family: crate::Family::Interface,
                description: "",
                inputs: &[],
                outputs: &[],
                params: &[$param],
                role: ModuleRole::Dsp(|_| unreachable!("never created")),
                panel: crate::Panel::EMPTY,
                displays: &[
                    display("place"),
                    crate::DisplaySpec {
                        kind: crate::DisplayKind::Trigger,
                        ..display("fired")
                    },
                ],
                data: &[],
                roles: &[],
            };
            Registry::new().register(&DESCRIPTOR).map_err(|error| error.to_string())
        }};
    }
    assert_eq!(with!(param("start", 0.0, 1.0, 0.0, "").set_to_now("place")), Ok(()));
    let missing = with!(param("start", 0.0, 1.0, 0.0, "").set_to_now("other")).unwrap_err();
    assert!(missing.contains("no such display value"), "{missing}");
    let taken = with!(param("start", 0.0, 1.0, 0.0, "").set_to_now("fired")).unwrap_err();
    assert!(taken.contains("trigger or gate"), "{taken}");
    let whole = with!(param("start", 0.0, 4.0, 0.0, "").integer().set_to_now("place")).unwrap_err();
    assert!(whole.contains("not a whole number"), "{whole}");
}
