//! The tile's **Add modulation…** button and the chooser it opens, as the
//! inspector draws them (visual-system.md, The inspector, the assignment
//! chooser; `inspector/chooser.rs` holds what they show and do).
//!
//! The button is a disclosure ([WAI-ARIA APG, Disclosure][d]): it says
//! whether the chooser is open and which lists it controls. Each list is a
//! listbox with one focus stop, which takes the list's keys before
//! anything else and names its highlighted option as its active
//! descendant ([WAI-ARIA APG, Listbox][l]), as the outline's jump list is.
//!
//! [d]: https://www.w3.org/WAI/ARIA/apg/patterns/disclosure/
//! [l]: https://www.w3.org/WAI/ARIA/apg/patterns/listbox/

use super::rows::Looks;
use crate::inspector::chooser::{self, AddModulation};
use crate::style::{self, Role as ButtonRole};
use kudelma_ui::access::{Access, Action, Role, States};
use kudelma_ui::{Element, Length, StateLook};
use kudelma_ui_core::Color;

/// The button, and under it, while open, the parameter list and the source
/// list (`inspector/<t>/modulation/…`, ui-layer.md, section 4).
pub(super) fn view(add: &AddModulation, looks: Looks) -> Element {
    let tile = add.tile;
    let open = add.open.as_ref();
    let (words, name) = if open.is_some() {
        ("Cancel", "Cancel adding modulation")
    } else {
        ("Add modulation…", "Add modulation…")
    };
    let role = ButtonRole::Secondary;
    let mut access = Access::new(Role::Button, name).action(Action::Click).states(States {
        expanded: Some(open.is_some()),
        ..States::default()
    });
    if open.is_some() {
        access = access
            .controlling(chooser::param_list_id(tile))
            .controlling(chooser::source_list_id(tile));
    }
    let button = Element::text(words, style::CONTROL_TEXT)
        .padding(style::BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .key("add")
        .focusable()
        .takes_first([kudelma_ui_core::Key::Escape])
        .access(access);
    let mut parts = vec![Element::row([button])];
    if let Some(open) = open {
        parts.push(params(add, open.param, looks));
        if let Some(empty) = &open.empty {
            parts.push(
                Element::text(empty.clone(), style::SMALL_TEXT)
                    .colour(looks.quiet)
                    .wrap()
                    .width(Length::FILL)
                    .key("empty")
                    .access(Access::label(empty.clone())),
            );
        }
        parts.push(sources(add, open, looks));
    }
    Element::column(parts)
        .spacing(style::SPACE_GAP)
        .width(Length::FILL)
        .key("modulation")
}

/// The parameter list: one option per parameter that takes a new
/// assignment, the chosen one marked (`…/modulation/param/<name>`).
fn params(add: &AddModulation, chosen: usize, looks: Looks) -> Element {
    let tile = add.tile;
    let count = add.params.len();
    let options = add.params.iter().enumerate().map(|(at, option)| {
        let text = option.text();
        row(&text, at == chosen, true, looks).key(option.key.clone()).access(
            Access::new(Role::ListBoxOption, text)
                .action(Action::Click)
                .position_in_set(at)
                .size_of_set(count)
                .states(States {
                    selected: at == chosen,
                    ..States::default()
                }),
        )
    });
    let active = add
        .params
        .get(chosen)
        .map(|option| chooser::param_option_id(tile, &option.key));
    list("param", "Parameter", options, count, active, looks)
}

/// The source list: every output at this level, the highlighted one
/// marked, and one that already drives the parameter greyed, said as
/// unavailable, and described as "Already modulates <Param>"
/// (`…/modulation/source/<module>/<port>`). A greyed option can be the
/// highlighted one, and so is selected, as the APG's Listbox allows for a
/// disabled option.
fn sources(add: &AddModulation, open: &chooser::OpenChooser, looks: Looks) -> Element {
    let tile = add.tile;
    let count = open.sources.len();
    let param = add.params.get(open.param).map_or("", |option| option.label.as_str());
    // One column per source module, keyed by it, so each option is
    // `…/source/<module>/<port>` once.
    let mut modules: Vec<(u32, Vec<Element>)> = Vec::new();
    for (at, source) in open.sources.iter().enumerate() {
        let highlighted = at == open.highlight;
        let access = Access::new(Role::ListBoxOption, format!("Modulate from {}", source.name))
            .position_in_set(at)
            .size_of_set(count)
            .states(States {
                selected: highlighted,
                disabled: !source.enabled,
                ..States::default()
            });
        let access = if source.enabled {
            access.action(Action::Click)
        } else {
            access.description(format!("Already modulates {param}"))
        };
        let option = row(&source.name, highlighted, source.enabled, looks)
            .key(source.source.port as u32)
            .access(access);
        let module = source.source.module.0;
        match modules.iter_mut().find(|(seen, _)| *seen == module) {
            Some((_, options)) => options.push(option),
            None => modules.push((module, vec![option])),
        }
    }
    let columns = modules.into_iter().map(|(module, options)| {
        Element::column(options)
            .spacing(style::SPACE_HAIR)
            .width(Length::FILL)
            .key(module)
    });
    let active = open
        .sources
        .get(open.highlight)
        .map(|source| chooser::source_option_id(tile, source.source));
    list("source", "Source", columns, count, active, looks)
}

/// A list keyed `key` under its caption `name`: one focus stop that takes
/// the list's keys first, a listbox named `name`, as its caption says, of
/// `count` options, its highlighted one `active`.
fn list(
    key: &'static str,
    name: &'static str,
    options: impl IntoIterator<Item = Element>,
    count: usize,
    active: Option<kudelma_ui_core::UiId>,
    looks: Looks,
) -> Element {
    let mut access = Access::new(Role::ListBox, name).size_of_set(count);
    if let Some(active) = active {
        access = access.active_descendant(active);
    }
    let caption = Element::text(name, style::SMALL_TEXT)
        .colour(looks.quiet)
        .key(format!("{key}_caption"));
    let list = Element::column(options)
        .spacing(style::SPACE_HAIR)
        .width(Length::FILL)
        .key(key)
        .focusable()
        .takes_first(chooser::LIST_KEYS)
        .access(access);
    Element::column([caption, list])
        .spacing(style::SPACE_TIGHT)
        .width(Length::FILL)
}

/// One option's row: its words, filled and outlined while it is the
/// chosen or highlighted one, as a highlighted row is, and in the quiet
/// colour while it cannot be picked.
fn row(words: &str, on: bool, enabled: bool, looks: Looks) -> Element {
    let text = if enabled { looks.text } else { looks.quiet };
    let resting = StateLook {
        shadow: None,
        relief: Default::default(),
        background: on.then_some(style::HIGHLIGHTED_ROW.fill),
        text: Some(text),
        quiet: None,
    };
    let lit = StateLook {
        shadow: None,
        relief: Default::default(),
        background: Some(style::HIGHLIGHTED_ROW.fill),
        text: Some(text),
        quiet: None,
    };
    Element::text(words.to_string(), style::SMALL_TEXT)
        .colour(text)
        .padding(kudelma_ui::Padding::symmetric(style::SPACE_TIGHT, style::SPACE_ROW))
        .width(Length::FILL)
        .radius(style::HIGHLIGHTED_ROW.radius)
        .border(
            style::HIGHLIGHTED_ROW.border_width,
            if on {
                style::HIGHLIGHTED_ROW.border
            } else {
                Color::TRANSPARENT
            },
        )
        .looks(kudelma_ui::Looks {
            normal: resting,
            hovered: lit,
            pressed: lit,
            off: resting,
        })
}
