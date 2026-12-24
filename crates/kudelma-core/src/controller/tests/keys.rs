//! The controller refuses a descriptor it does not hold and a key of
//! another module type (ADR-0080).

use super::*;
use crate::{DisplayKind, DisplaySpec, display, output};

/// A copy of `test.gate` with the same ID but its own address: the
/// registry holds `GATE`, not this.
static GATE_COPY: ModuleDescriptor = ModuleDescriptor { ..GATE };

/// `test.lit`: a module with one display value and no registry entry of
/// its own, for the display key tests.
static LIT: ModuleDescriptor = ModuleDescriptor {
    id: "test.lit",
    displays: &[DisplaySpec {
        name: "lit",
        label: "Lit",
        description: "A test light.",
        kind: DisplayKind::Level,
        range: crate::descriptor::DisplayRange::UNIT,
        text: None,
    }],
    ..SETTING
};

/// A controller whose registry also holds `LIT`.
fn with_lit() -> Controller {
    let mut registry = Registry::new();
    for descriptor in [&GATE, &SETTING, &LIT] {
        registry.register(descriptor).expect("test module is valid");
    }
    create_engine(Arc::new(registry), EngineConfig::default()).controller
}

/// A descriptor is found by its address, not its ID: a copy with the
/// registered ID is refused.
#[test]
fn a_descriptor_the_registry_does_not_hold_is_refused() {
    let mut c = controller(32);
    let error = c.add_module(&GATE_COPY).unwrap_err();
    assert!(
        matches!(error, KudelmaError::UnregisteredDescriptor("test.gate")),
        "{error}"
    );
}

/// A parameter key of one module type, used on a module of another, is
/// an error, not a write to whatever parameter has that index.
#[test]
fn a_parameter_key_of_another_module_is_refused() {
    let mut c = controller(32);
    let gate = c.add_module(&GATE).unwrap();
    let error = c.set(gate, param!(SETTING, "level"), 1.0).unwrap_err();
    assert!(
        matches!(
            error,
            KudelmaError::WrongModuleType {
                module_kind: "test.gate",
                key: "test.setting",
                what: "parameter",
                ..
            }
        ),
        "{error}"
    );
    assert!(c.param(gate, param!(SETTING, "level")).is_err());
    assert_eq!(c.param(gate, param!(GATE, "on")).unwrap(), 1);
}

/// An output key of another module type is refused when a cable is made.
#[test]
fn an_output_key_of_another_module_is_refused() {
    let mut c = with_lit();
    let gate = c.add_module(&GATE).unwrap();
    let error = c.output(gate, output!(SETTING, "out")).unwrap_err();
    assert!(
        matches!(error, KudelmaError::WrongModuleType { what: "output", .. }),
        "{error}"
    );
}

/// A display key of another module type is refused; one of the module's
/// own gives its index.
#[test]
fn a_display_key_of_another_module_is_refused() {
    let mut c = with_lit();
    let setting = c.add_module(&SETTING).unwrap();
    let lit = c.add_module(&LIT).unwrap();
    let error = c.display_slot(setting, display!(LIT, "lit")).unwrap_err();
    assert!(
        matches!(error, KudelmaError::WrongModuleType { what: "display", .. }),
        "{error}"
    );
    assert_eq!(c.display_slot(lit, display!(LIT, "lit")).unwrap(), 0);
}
