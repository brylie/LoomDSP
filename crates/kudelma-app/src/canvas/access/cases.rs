//! What a screen reader meets on rule squares: a toolbar of toggle buttons,
//! one for each case of the rule (panel-widgets.md, Rule squares).

use super::{Access, Action, Detail, Role, Value, Widget};

/// The whole widget: "Rule 30, 8 cases".
pub(super) fn toolbar(widget: &Widget, detail: &Detail) -> Access {
    let rule = kudelma_canvas::rule_at(widget.position);
    let name = format!("{} {rule}, {} cases", detail.name, kudelma_canvas::CASES);
    Access::new(Role::Toolbar, name)
}

/// The square at `place`. Its name stays when it flips; its description
/// says what its case gives now.
pub(super) fn square(widget: &Widget, place: usize) -> Access {
    let rule = kudelma_canvas::rule_at(widget.position);
    Access::new(Role::Button, kudelma_canvas::case_name(place).to_owned())
        .value(Value::On(kudelma_canvas::case_live(rule, place)))
        .description(kudelma_canvas::case_gives(rule, place).to_owned())
        .action(Action::Click)
}
