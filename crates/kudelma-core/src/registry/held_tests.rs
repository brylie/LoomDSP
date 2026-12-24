//! The registry with modules held back (panels.md, Choices held back).

use super::Registry;
use crate::descriptor::{ModuleDescriptor, ModuleRole, ParamOptions, ParamSpec};
use crate::role::{FillsRole, RoleDescriptor};

/// The role both test modules fill.
static ROLE: RoleDescriptor = RoleDescriptor {
    id: "core.role.held-test",
    version: 1,
    name: "Held test",
    description: "",
    inputs: &[],
    outputs: &[],
    params: &[],
    thru: false,
};

/// What both test modules fill.
static ROLES: [FillsRole; 1] = [FillsRole::of(&ROLE)];

/// A choice of two, with the places in `held` held back.
const fn pick(held: &'static [u32]) -> ParamSpec {
    ParamSpec {
        name: "pick",
        label: "Pick",
        description: "",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["A", "B"])
    .held_back(held)
}

/// A module that fills [`ROLE`], with one parameter.
const fn module(id: &'static str, params: &'static [ParamSpec]) -> ModuleDescriptor {
    ModuleDescriptor {
        id,
        version: 1,
        name: id,
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[],
        outputs: &[],
        params,
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &ROLES,
    }
}

/// A module with every choice held back stays registered and browsable, so a
/// patch opens and its help is found, but no list offers it. One with a
/// choice left is offered.
#[test]
fn a_held_module_is_known_but_not_offered() {
    static HELD: ModuleDescriptor = module("test.held", &[pick(&[0, 1])]);
    static PART: ModuleDescriptor = module("test.part", &[pick(&[1])]);
    let mut registry = Registry::new();
    registry.register(&HELD).unwrap();
    registry.register(&PART).unwrap();
    let ids = |modules: Vec<&ModuleDescriptor>| modules.iter().map(|d| d.id).collect::<Vec<_>>();
    assert_eq!(ids(registry.browsable().collect()), ["test.held", "test.part"]);
    assert_eq!(ids(registry.offered().collect()), ["test.part"]);
    assert_eq!(ids(registry.parts_of(ROLE.id)), ["test.held", "test.part"]);
    assert_eq!(ids(registry.parts_by_name(ROLE.id)), ["test.part"]);
    let with_held = registry.parts_by_name_with(ROLE.id, Some(&HELD));
    assert_eq!(ids(with_held), ["test.held", "test.part"], "a slot that has it");
    let with_part = registry.parts_by_name_with(ROLE.id, Some(&PART));
    assert_eq!(ids(with_part), ["test.part"]);
}

/// The registry refuses a hold that hides the default.
#[test]
fn a_held_default_is_refused() {
    static BAD: ModuleDescriptor = module("test.bad", &[pick(&[0])]);
    let refused = Registry::new().register(&BAD).unwrap_err().to_string();
    assert!(refused.contains("the default is held back"), "{refused}");
}
