//! A row's MIDI mapping line (midi-learn.md).

use super::*;

/// In learn mode, a parameter's Learn button is on its mapping line,
/// `<row>/midi/line/learn`, with no mapping yet and once mapped, so its ID
/// does not move when a mapping is made; Options and × join it there.
#[test]
fn learn_stays_on_the_mapping_line_with_and_without_a_mapping() {
    let mut ui = Ui::open("modulation.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.send(Message::Learn(crate::learn::Message::Toggle));
    let _ = ui.redraw();
    assert!(ui.app().inspector_ours(), "a module's inspector is the runtime's");
    let row = ids::row(4, ids::Kind::Param, "cutoff");
    let line = ids::part(&row, "midi/line");
    let learn = ids::part(&row, "midi/line/learn");
    ui.lay_out_panels();
    assert!(ui.runtime().bounds(&learn).is_some(), "Learn with no mapping");
    assert!(ui.runtime().bounds(&ids::part(&row, "midi/line/remove")).is_none());

    ui.app_mut()
        .session
        .controller
        .map_midi_named(
            kudelma_core::MidiControl {
                channel: 0,
                controller: 74,
            },
            kudelma_core::ModuleId(4),
            "cutoff",
        )
        .unwrap();
    ui.send(Message::Tick);
    let _ = ui.redraw();
    ui.lay_out_panels();
    for part in [
        learn,
        ids::part(&row, "midi/line/options"),
        ids::part(&row, "midi/line/remove"),
    ] {
        let at = ui.runtime().bounds(&part).unwrap_or_else(|| panic!("{part} is drawn"));
        let on_line = ui.runtime().bounds(&line).expect("the line");
        assert!(
            at.y >= on_line.y - 0.5 && at.y + at.height <= on_line.y + on_line.height + 0.5,
            "{part} is on the line"
        );
    }
}
