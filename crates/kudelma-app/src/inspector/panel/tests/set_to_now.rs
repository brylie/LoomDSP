//! **Set to now** on a parameter's row (p1-modules.md, LFO).

use super::*;
use kudelma_core::ModuleId;

/// The LFO of `modulation.ron`, which runs in Hertz with no cable in its
/// phase input.
const LFO: u32 = 5;

/// The set value of the LFO's Start.
fn start(ui: &Ui) -> f32 {
    let start = param!(lfo::LFO, "start").index();
    ui.app().session.controller.graph().node(ModuleId(LFO)).unwrap().params[start]
}

/// Whether the button is drawn for the selected LFO.
fn offered(ui: &mut Ui) -> bool {
    ui.send(Message::Tick);
    let _ = ui.redraw();
    ui.lay_out_panels();
    let button = ids::part(&ids::row(LFO, ids::Kind::Param, "start"), "now");
    ui.runtime().bounds(&button).is_some()
}

/// A press copies the place the wave is in into Start, as one undo step,
/// and the status line says it. The button goes in Notes and with a cable in
/// Phase, where Start does nothing.
#[test]
fn set_to_now_copies_the_waves_place_into_start() {
    let mut ui = Ui::open("modulation.ron");
    ui.resize(1200.0, 2400.0);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![LFO])));
    ui.app_mut().run_engine(4800);
    assert!(offered(&mut ui));
    assert_eq!(start(&ui), 0.0);
    let button = ids::part(&ids::row(LFO, ids::Kind::Param, "start"), "now");
    let at = centre(&mut ui, &button);
    click(&mut ui, at);
    let now = lfo::LFO.displays.iter().position(|d| d.name == "phase_now").unwrap();
    let place = ui.app().session.controller.display(ModuleId(LFO), now).unwrap();
    assert!(place > 0.0, "the wave runs");
    assert_eq!(start(&ui), place);
    let said = format!("Start set to {:.0}%", place * 100.0);
    assert_eq!(ui.app().alerts.status(), said);
    ui.app_mut().undo();
    assert_eq!(start(&ui), 0.0, "one undo step");

    let rate_mode = param!(lfo::LFO, "rate_mode").index();
    ui.app_mut().turn_param(LFO, rate_mode, 2.0);
    assert!(!offered(&mut ui), "in Notes");
    ui.app_mut().turn_param(LFO, rate_mode, 0.0);
    assert!(offered(&mut ui));
    ui.app_mut()
        .session
        .controller
        .connect_ports(
            ModuleId(LFO),
            output!(lfo::LFO, "phase"),
            ModuleId(LFO),
            input!(lfo::LFO, "phase"),
        )
        .unwrap();
    assert!(!offered(&mut ui), "with a cable in Phase");
}
