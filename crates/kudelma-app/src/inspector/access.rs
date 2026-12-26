//! The inspector's parts as the app acts on them: [`Item`]s built from the
//! same [`Inspector`] model the view draws (`inspector.rs`), part for part,
//! with the same UI IDs (`ids.rs`) and the messages each action sends: a
//! click the runtime reports, a screen reader's SetValue on a slider, and
//! the Outline's way into the inspector. What each part is to a screen
//! reader, its role, name, and value, its element in `panel/rows.rs` gives
//! the runtime (`docs/design/ui-layer.md`, section 7).

use super::{
    AssignmentRow, DisplayRow, DrivesGroup, ExposureRow, Inspector, MappingRow, Message, ModuleRows, ParamControl,
    ParamMode, ParamRow, SubPatchRows, UnknownLink, encoding_of, ids,
};
use crate::Message as AppMessage;
use crate::pane::edit::Message as PanelEdit;
use crate::pane::edit::inspect::ItemRow;
use crate::panel_actions::{Item, SetNumber, SetText};
use kudelma_core::{MidiEncoding, MidiMappingOptions, MidiMode};
use kudelma_ui_core::UiId;

/// Every part the inspector shows for `model`, under one group per panel. Empty when it shows nothing.
pub(crate) fn items(model: &Inspector) -> Vec<Item> {
    match model {
        Inspector::Patch(rows) => vec![patch(rows)],
        Inspector::Several(_) | Inspector::PanelItems(_) => Vec::new(),
        Inspector::PanelItem(rows) => {
            let item = |row: &ItemRow| match row {
                ItemRow::Field(typed) => {
                    field(rows.row_id(typed.row), SetText::PanelText(rows.part.clone(), typed.row))
                }
                ItemRow::Choice(list) => {
                    let choose = |index: usize| AppMessage::PanelEdit(PanelEdit::Chose(list.row, index));
                    let (next, back) = list.beside();
                    Item {
                        step: (next.map(choose), back.map(choose)),
                        ..Item::new(rows.row_id(list.row))
                    }
                }
            };
            rows.rows.iter().map(item).collect()
        }
        Inspector::Empty => Vec::new(),
        Inspector::Unknown(m) => {
            let panel = ids::panel(m.id);
            let mut parts = vec![
                field(ids::part(&panel, "label"), SetText::UnknownLabel(m.id)),
                Item::button(
                    ids::part(&panel, "apply"),
                    Some(AppMessage::Inspector(Message::UnknownLabelApply { module: m.id })),
                ),
            ];
            for link in &m.links {
                let (key, message) = match link {
                    UnknownLink::Assignment { id, .. } => (
                        ids::part(&panel, "link/assignment").with(*id),
                        AppMessage::Modulation(crate::modulation::Message::Unassign(kudelma_core::AssignmentId(*id))),
                    ),
                    UnknownLink::Midi { index, .. } => (
                        ids::part(&panel, "link/midi").with(*index as u32),
                        AppMessage::Learn(crate::learn::Message::Unmap {
                            module: m.id,
                            index: *index,
                        }),
                    ),
                };
                parts.push(Item::group(
                    key.clone(),
                    vec![Item::button(ids::part(&key, "remove"), Some(message))],
                ));
            }
            vec![Item::group(panel, parts)]
        }
        Inspector::Module(m) => vec![module(m)],
        Inspector::SubPatch(s) => vec![sub_patch(s)],
        Inspector::Slot(s) => {
            let panel = ids::panel(s.id);
            let mut parts = vec![];
            let current = s.choices.iter().position(|c| c.current);
            let swap = |at: Option<usize>| {
                at.and_then(|at| s.choices.get(at)).map(|choice| AppMessage::SwapSlot {
                    slot: s.id,
                    to: choice.to.clone(),
                })
            };
            parts.push(Item {
                // The list starts with No part. A part the list does not
                // name steps up to the first part listed, or down to none.
                step: match current {
                    Some(at) => (swap(Some(at + 1)), swap(at.checked_sub(1))),
                    None => (swap(Some(1)), swap(Some(0))),
                },
                ..Item::new(ids::part(&panel, "part"))
            });
            for (_, module, row) in &s.role_params {
                parts.push(param_row(*module, row, None));
            }
            for (_, module, row) in &s.other_params {
                parts.push(param_row(*module, row, None));
            }
            if let Some(under) = &s.rows_id {
                parts.extend(displays(under, &s.displays));
            }
            if s.resets_clip {
                parts.push(Item::button(
                    ids::part(&panel, "reset_clip"),
                    Some(AppMessage::ResetClip(s.id)),
                ));
            }
            // An empty slot has no part to put in its place.
            if let Some(add) = &s.add {
                parts.extend(super::chooser::items(add));
            }
            if s.part.is_some() {
                parts.push(Item::button(
                    ids::part(&panel, "dissolve"),
                    Some(AppMessage::DissolveSlot(s.id)),
                ));
            }
            vec![Item::group(panel, parts)]
        }
        Inspector::Port(p) => {
            let panel = ids::panel(p.id);
            vec![Item::group(panel.clone(), vec![])]
        }
    }
}

/// A text field: what typing sets, and the part that takes focus.
fn field(id: UiId, set: SetText) -> Item {
    Item {
        set_text: Some(set),
        focus: Some(id.clone()),
        ..Item::new(id)
    }
}

/// The patch's own inspector, shown while nothing is selected.
fn patch(rows: &crate::patch_info::PatchRows) -> Item {
    use crate::patch_info::Message as Info;
    let panel = ids::patch();
    let mut parts = vec![
        // Read only until the multi-line editor comes (phase 3): its name
        // and its text, and focus, but no SetValue.
        authors(crate::patch_info::authors_part()),
    ];
    for credit in &rows.credits {
        use crate::patch_info::credits::{Field, card_id, field_id, remove_id};
        let key = credit.key;
        let mut inside: Vec<Item> = Field::ALL
            .into_iter()
            .map(|one| field(field_id(key, one), SetText::Credit(key, one)))
            .collect();
        inside.push(Item::button(
            remove_id(key),
            Some(AppMessage::PatchInfo(Info::RemoveCredit(key))),
        ));
        parts.push(Item::group(card_id(key), inside));
    }
    parts.push(Item::button(
        crate::patch_info::credits::add_id(),
        Some(AppMessage::PatchInfo(Info::AddCredit)),
    ));
    for (index, tag) in rows.tags.iter().enumerate() {
        let key = ids::part(&panel, "tag").with(tag.as_str());
        parts.push(Item::group(
            key.clone(),
            vec![Item::button(
                ids::part(&key, "remove"),
                Some(AppMessage::PatchInfo(Info::RemoveTag(index))),
            )],
        ));
    }
    parts.push(Item {
        focus: Some(crate::patch_info::tags_part()),
        ..field(ids::part(&panel, "tags"), SetText::Tag)
    });
    parts.push(Item::button(
        ids::part(&panel, "choose_licence"),
        Some(AppMessage::PatchInfo(Info::ChooseLicence)),
    ));
    parts.push(Item::button(
        ids::part(&panel, "shortcuts"),
        Some(AppMessage::ShowShortcuts),
    ));
    Item::group(panel, parts)
}

/// The multi-line authors field, which takes the focus.
fn authors(id: UiId) -> Item {
    Item {
        focus: Some(id.clone()),
        ..Item::new(id)
    }
}

/// One module's inspector.
fn module(m: &ModuleRows) -> Item {
    let panel = ids::panel(m.id);
    let mut parts = vec![Item::button(
        ids::part(&panel, "help"),
        Some(AppMessage::ShowModuleHelp(m.id)),
    )];
    if m.resets_clip {
        parts.push(Item::button(
            ids::part(&panel, "reset_clip"),
            Some(AppMessage::ResetClip(m.id)),
        ));
    }
    if m.resets_counts {
        parts.push(Item::button(
            ids::part(&panel, "reset_counts"),
            Some(AppMessage::ResetCounts(m.id)),
        ));
    }
    if !m.grids.is_empty() {
        let grids = m.grids.iter().map(display_item).collect();
        parts.push(Item::group(ids::part(&panel, ids::GRIDS), grids));
    }
    for row in &m.params {
        parts.push(param_row(m.id, row, None));
    }
    parts.extend(displays(&panel, &m.displays));
    for row in &m.buffers {
        if let Some(table) = &row.table {
            parts.extend(table_lists(m.id, &panel, row, table));
        }
        let choose = crate::audio_data::Message::Choose {
            module: m.id,
            index: row.index,
        };
        parts.push(Item::button(
            ids::load_audio(&panel, row.name),
            Some(AppMessage::AudioData(choose)),
        ));
    }
    for row in &m.text_slots {
        let (module, index) = (m.id, row.index);
        parts.push(field(
            ids::text_field(&panel, row.name),
            SetText::Text { module, index },
        ));
        parts.push(Item::button(
            ids::apply_text(&panel, row.name),
            Some(AppMessage::Inspector(Message::TextApply { module, index })),
        ));
    }
    for row in &m.tunings {
        let (module, index) = (m.id, row.index);
        parts.push(Item::button(
            ids::import_tuning(&panel, row.name),
            Some(AppMessage::Tuning(crate::tuning_import::Message::Import {
                module,
                index,
            })),
        ));
        if row.holds {
            parts.push(Item::button(
                ids::clear_tuning(&panel, row.name),
                Some(AppMessage::Tuning(crate::tuning_import::Message::Clear {
                    module,
                    index,
                })),
            ));
        }
    }
    if let Some(add) = &m.add {
        parts.extend(super::chooser::items(add));
    }
    if !m.drives.is_empty() {
        parts.push(drives(&panel, &m.drives));
    }
    Item::group(panel, parts)
}

/// The **Drives** list: each line selects the module it drives.
fn drives(panel: &UiId, groups: &[DrivesGroup]) -> Item {
    let mut lines = Vec::new();
    for group in groups {
        for line in &group.lines {
            let id = ids::drives_line(panel, group.output, line.id);
            lines.push(Item::button(
                id,
                Some(AppMessage::Inspector(Message::SelectModule(line.target))),
            ));
        }
    }
    Item::group(ids::part(panel, "drives"), lines)
}

/// A sub-patch tile's inspector: its name, ports, mode, and surface.
fn sub_patch(s: &SubPatchRows) -> Item {
    use crate::modes::Message as Mode;
    let panel = ids::panel(s.id);
    let mut parts = vec![field(ids::part(&panel, "name"), SetText::SubPatchName(s.id))];
    parts.push(Item::button(
        ids::part(&panel, "open"),
        Some(AppMessage::OpenTile(s.id)),
    ));
    if s.resets_clip {
        parts.push(Item::button(
            ids::part(&panel, "reset_clip"),
            Some(AppMessage::ResetClip(s.id)),
        ));
    }
    let modes = kudelma_patch::Mode::ALL;
    let at = modes.iter().position(|mode| *mode == s.mode).unwrap_or(0);
    let set_mode = |at: Option<usize>| {
        at.and_then(|at| modes.get(at)).map(|mode| {
            AppMessage::Mode(Mode::SetMode {
                tile: s.id,
                mode: *mode,
            })
        })
    };
    parts.push(Item {
        step: (set_mode(Some(at + 1)), set_mode(at.checked_sub(1))),
        ..Item::new(ids::part(&panel, "mode"))
    });
    if s.mode.has_members() {
        let last = s.members.len().saturating_sub(1);
        let mut members = Vec::new();
        for (n, member) in s.members.iter().enumerate() {
            let key = ids::part(&panel, "members").with(member.id);
            members.push(Item::group(
                key.clone(),
                vec![
                    Item::button(ids::part(&key, "open"), Some(AppMessage::OpenTile(member.id))),
                    Item::button(
                        ids::part(&key, "up"),
                        (n > 0).then_some(AppMessage::Mode(Mode::MoveMember {
                            member: member.id,
                            up: true,
                        })),
                    ),
                    Item::button(
                        ids::part(&key, "down"),
                        (n < last).then_some(AppMessage::Mode(Mode::MoveMember {
                            member: member.id,
                            up: false,
                        })),
                    ),
                    Item::button(
                        ids::part(&key, "remove"),
                        Some(AppMessage::Mode(Mode::RemoveMember(member.id))),
                    ),
                ],
            ));
        }
        parts.push(Item::group(ids::part(&panel, "members"), members));
        parts.push(Item::button(
            ids::part(&panel, "add_member"),
            Some(AppMessage::Mode(Mode::AddMember(s.id))),
        ));
    }
    if s.mode == kudelma_patch::Mode::Stack {
        let most = kudelma_patch::MOST_MEMBERS as u32;
        let copies = |n: u32| {
            (1..=most)
                .contains(&n)
                .then_some(AppMessage::Mode(Mode::SetCopies { tile: s.id, copies: n }))
        };
        parts.push(Item {
            step: (copies(s.copies + 1), copies(s.copies.wrapping_sub(1))),
            ..Item::new(ids::part(&panel, "copies"))
        });
        parts.push(Item {
            click: Some(AppMessage::Mode(Mode::SetStereoSpread {
                tile: s.id,
                on: !s.stereo_spread,
            })),
            ..Item::new(ids::part(&panel, "stereo_spread"))
        });
        for spread in &s.spread {
            let set = |amount: f32| {
                AppMessage::Mode(Mode::SetSpread {
                    tile: s.id,
                    name: spread.name.clone(),
                    amount,
                })
            };
            parts.push(Item {
                step: (
                    (spread.amount < 1.0).then(|| set((spread.amount + 0.01).min(1.0))),
                    (spread.amount > 0.0).then(|| set((spread.amount - 0.01).max(0.0))),
                ),
                set_number: Some(SetNumber::Spread {
                    tile: s.id,
                    name: spread.name.clone(),
                }),
                groups: true,
                ..Item::new(ids::part(&panel, "spread").with(spread.name.as_str()))
            });
        }
    }
    for exposed in &s.params {
        let own = (!exposed.member).then_some(&exposed.own);
        parts.push(param_row(exposed.module, &exposed.row, own));
    }
    parts.extend(displays(&panel, &s.displays));
    parts.push(authors(crate::patch_info::part_authors_id(s.id)));
    if let Some(add) = &s.add {
        parts.extend(super::chooser::items(add));
    }
    Item::group(panel, parts)
}

/// One parameter's row: a group holding its value control, its typed
/// value, its range, its Expose buttons, its MIDI mapping, and its
/// modulation. `module` is the module whose parameter it
/// edits, as the row's messages name it.
fn param_row(module: u32, p: &ParamRow, own: Option<&ExposureRow>) -> Item {
    let index = p.index;
    let ui = &p.ui;
    let mut parts = Vec::new();
    for (exposure, own) in own
        .map(|e| (e, true))
        .into_iter()
        .chain(p.exposure.as_ref().map(|e| (e, false)))
    {
        parts.push(expose(exposure, &ids::expose(ui, own)));
    }
    match &p.mode {
        ParamMode::MidiClock => {}
        ParamMode::Learn { .. } => {
            parts.push(Item {
                click: Some(AppMessage::Learn(crate::learn::Message::Arm((module, index)))),
                ..Item::new(ids::part(ui, "midi/line/learn"))
            });
            mapping(module, index, p, ui, &mut parts);
        }
        ParamMode::Edit {
            position,
            step,
            control,
            assignments,
            reach: _,
        } => {
            // A number's value box takes its field's place while a draft is
            // typed, under the same UI ID (panel-widgets.md, Typing a value).
            match &p.field {
                Some(typed) if typed.editing => {
                    parts.push(field(ids::part(ui, "value"), SetText::Value { module, index }));
                }
                _ => parts.push(value_control(module, p, *position, *step, control)),
            }
            if let Some(range) = &p.range {
                let set = |at: usize| {
                    let &range = range.places.get(at)?;
                    Some(AppMessage::Inspector(Message::Range { module, index, range }))
                };
                parts.push(Item {
                    // "Full" is shown while no listed range holds the value;
                    // a step up picks the first, as a pointer can pick any.
                    step: match range.selected {
                        Some(at) => (set(at + 1), at.checked_sub(1).and_then(set)),
                        None => (set(0), None),
                    },
                    ..Item::new(ids::part(ui, "range"))
                });
            }
            if p.to_now {
                parts.push(Item::button(
                    ids::part(ui, "now"),
                    Some(AppMessage::Inspector(Message::SetToNow { module, index })),
                ));
            }
            mapping(module, index, p, ui, &mut parts);
            modulation(assignments, ui, &mut parts);
        }
    }
    Item::group(ui.clone(), parts)
}

/// A row's value control: a slider in the parameter's own range, a set of
/// options, or a list.
fn value_control(module: u32, p: &ParamRow, position: f32, step: f32, control: &ParamControl) -> Item {
    let index = p.index;
    let id = ids::part(&p.ui, "value");
    let choose = |choice: usize| AppMessage::Inspector(Message::Choice { module, index, choice });
    match control {
        ParamControl::Slider => {
            let spec = p.spec;
            let to = |position: f32| {
                AppMessage::Inspector(Message::Param {
                    module,
                    index,
                    position,
                })
            };
            // One of its own arrow-key steps (section 7, rule 5), as the
            // toolkit slider takes it: to the next step on its grid.
            let steps = (position / step).round();
            let up = (step * (steps + 1.0)).min(1.0);
            let down = (step * (steps - 1.0)).max(0.0);
            Item {
                step: ((up != position).then(|| to(up)), (down != position).then(|| to(down))),
                set_number: Some(SetNumber::Param {
                    module,
                    index,
                    spec: Box::new(spec),
                }),
                // A value box takes a value as text too, as a typed one
                // commits, in one undo step (panel-widgets.md, Typing a
                // value).
                set_text: p.field.is_some().then_some(SetText::Value { module, index }),
                groups: true,
                ..Item::new(id)
            }
        }
        ParamControl::Switch { on } => Item {
            click: Some(choose(usize::from(!*on))),
            ..Item::new(id)
        },
        ParamControl::PickList(list) => {
            let (next, back) = list.beside();
            Item {
                step: (next.map(choose), back.map(choose)),
                ..Item::new(id)
            }
        }
    }
}

/// The Expose or Unexpose button on a row, for the surface it acts on.
fn expose(exposure: &ExposureRow, id: &UiId) -> Item {
    let message = AppMessage::Inspector(exposure.message());
    Item::button(id.clone(), exposure.off.is_none().then_some(message))
}

/// The **Displays** rows: each a group with its Expose buttons.
fn displays(parent: &UiId, rows: &[DisplayRow]) -> Option<Item> {
    let items = rows.iter().map(display_item).collect::<Vec<_>>();
    (!items.is_empty()).then(|| Item::group(ids::part(parent, ids::DISPLAYS), items))
}

/// One row of display kind: a group with its Expose buttons.
fn display_item(row: &DisplayRow) -> Item {
    let own = row.own.iter().map(|e| (e, true));
    let buttons = own
        .chain(row.exposure.iter().map(|e| (e, false)))
        .map(|(exposure, own)| expose(exposure, &ids::expose(&row.ui, own)))
        .collect();
    Item::group(row.ui.clone(), buttons)
}

/// A row's MIDI mapping: the control it is mapped to, its Options and ×
/// buttons, and the options rows while they are open.
fn mapping(module: u32, index: usize, p: &ParamRow, ui: &UiId, parts: &mut Vec<Item>) {
    use crate::learn::Message as Learn;
    if p.mapping.is_some() {
        parts.push(Item::button(
            ids::part(ui, "midi/line/options"),
            Some(AppMessage::Learn(Learn::MidiOptionsRows { module, index })),
        ));
        parts.push(Item::button(
            ids::part(ui, "midi/line/remove"),
            Some(AppMessage::Learn(Learn::Unmap { module, index })),
        ));
    }
    let Some(row) = p.mapping_options.as_ref().filter(|row| row.open) else {
        return;
    };
    parts.extend(mapping_options(module, index, row, ui));
}

/// A mapping's options rows: mode, then range and invert, or the encoding
/// for Relative (midi-learn.md, Mapping modes).
fn mapping_options(module: u32, index: usize, row: &MappingRow, ui: &UiId) -> Vec<Item> {
    use crate::learn::Message as Learn;
    let options = row.options;
    let set = |options: MidiMappingOptions| AppMessage::Learn(Learn::MidiOptions { module, index, options });
    let modes = [
        MidiMode::Absolute,
        MidiMode::Pickup,
        MidiMode::Relative(encoding_of(options.mode).unwrap_or_default()),
    ];
    let at = modes
        .iter()
        .position(|mode| std::mem::discriminant(mode) == std::mem::discriminant(&options.mode))
        .unwrap_or(0);
    let pick_mode = |at: Option<usize>| {
        at.and_then(|at| modes.get(at))
            .map(|mode| set(options.with_mode(*mode)))
    };
    let mut parts = vec![Item {
        step: (pick_mode(Some(at + 1)), pick_mode(at.checked_sub(1))),
        ..Item::new(ids::part(ui, "midi/settings/mode"))
    }];
    if let Some(encoding) = encoding_of(options.mode) {
        let encodings = [
            MidiEncoding::Offset64,
            MidiEncoding::TwosComplement,
            MidiEncoding::SignBit,
        ];
        let at = encodings.iter().position(|e| *e == encoding).unwrap_or(0);
        let pick = |at: Option<usize>| {
            at.and_then(|at| encodings.get(at))
                .map(|e| set(options.with_mode(MidiMode::Relative(*e))))
        };
        parts.push(Item {
            step: (pick(Some(at + 1)), pick(at.checked_sub(1))),
            ..Item::new(ids::part(ui, "midi/settings/encoding"))
        });
    } else {
        parts.push(Item {
            ..field(
                ids::part(ui, "midi/settings/low"),
                SetText::MidiLow {
                    module,
                    index,
                    high: row.high.clone(),
                },
            )
        });
        parts.push(Item {
            ..field(
                ids::part(ui, "midi/settings/high"),
                SetText::MidiHigh {
                    module,
                    index,
                    low: row.low.clone(),
                },
            )
        });
        parts.push(Item {
            click: Some(set(MidiMappingOptions {
                invert: !options.invert,
                ..options
            })),
            ..Item::new(ids::part(ui, "midi/settings/invert"))
        });
    }
    parts
}

/// Existing assignments stay readable and removable on every row. New ones
/// come from the tile's one **Add modulation…** chooser
/// ([`super::chooser::items`]).
fn modulation(assignments: &[AssignmentRow], ui: &UiId, parts: &mut Vec<Item>) {
    use crate::modulation::Message as Modulation;
    for a in assignments {
        let id = a.id;
        let key = ids::assignment(ui, id.0);
        let at = a
            .polarities
            .iter()
            .position(|choice| *choice == a.polarity)
            .unwrap_or(0);
        let polarity = |at: Option<usize>| {
            at.and_then(|at| a.polarities.get(at))
                .map(|choice| AppMessage::Modulation(Modulation::Polarity { id, choice: *choice }))
        };
        let depth = |depth: f32| AppMessage::Modulation(Modulation::Depth { id, depth });
        // One step lands on the percent grid, so from a depth a drag left
        // between two percents the first step is shorter, and steps never
        // drift from what is heard.
        let percent = (a.depth * 100.0).round();
        parts.push(Item::group(
            key.clone(),
            vec![
                Item {
                    click: Some(AppMessage::Modulation(Modulation::Enabled {
                        id,
                        enabled: !a.enabled,
                    })),
                    ..Item::new(ids::part(&key, "on"))
                },
                Item {
                    step: (polarity(Some(at + 1)), polarity(at.checked_sub(1))),
                    ..Item::new(ids::part(&key, "polarity"))
                },
                // In percent, as the card says it, so the number is what
                // is heard. Its text field takes the box's place while a
                // draft is typed, under the same UI ID.
                if a.typing.is_some() {
                    field(ids::part(&key, "depth"), SetText::Depth(id))
                } else {
                    Item {
                        step: (
                            (a.depth < 1.0).then(|| depth(((percent + 1.0) / 100.0).min(1.0))),
                            (a.depth > -1.0).then(|| depth(((percent - 1.0) / 100.0).max(-1.0))),
                        ),
                        set_number: Some(SetNumber::Depth(id)),
                        set_text: Some(SetText::Depth(id)),
                        groups: true,
                        ..Item::new(ids::part(&key, "depth"))
                    }
                },
                Item::button(
                    ids::part(&key, "remove"),
                    Some(AppMessage::Modulation(Modulation::Unassign(id))),
                ),
            ],
        ));
    }
}

#[cfg(test)]
mod tests;

/// A wavetable slot's Table list and, while a file is loaded, its Frame
/// length list: a step moves to the next or the last choice, as on any
/// select (`docs/design/wavetables.md`, Accessibility).
fn table_lists(module: u32, panel: &UiId, row: &super::BufferRow, table: &crate::audio_data::TableRow) -> Vec<Item> {
    use crate::audio_data::Message as Audio;
    let index = row.index;
    let pick = |choice: usize| AppMessage::AudioData(Audio::Table { module, index, choice });
    // From file is only shown: a step never lands on it.
    let tables = kudelma_core::Builtin::ALL.len();
    let up = (table.selected + 1 < tables).then(|| pick(table.selected + 1));
    let down = table.selected.checked_sub(1).map(pick);
    let mut items = vec![Item {
        step: (up, down),
        ..Item::new(ids::table_list(panel, row.name))
    }];
    if let Some(lengths) = &table.lengths {
        let set = |at: usize| {
            let &length = lengths.lengths.get(at)?;
            Some(AppMessage::AudioData(Audio::FrameLength { module, index, length }))
        };
        items.push(Item {
            step: (set(lengths.selected + 1), lengths.selected.checked_sub(1).and_then(set)),
            ..Item::new(ids::frame_length_list(panel, row.name))
        });
    }
    items
}
