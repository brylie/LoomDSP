//! Chord's switched `root` (p2-modules.md, Chord, The root): with no cable,
//! Note and Octave set the root; a cable leaves them unused, and the
//! inspector, the port's hover text, and the screen reader say so
//! (ADR-0066).

use super::tests::{param_unused, port_said};
use crate::ui_test::Ui;
use kudelma_core::{input, output};
use kudelma_modules::{lfo, pitch};

/// Unplugged, `root` says it plays the note in Octave's octave, and Note
/// and Octave are in use. A cable leaves both unused, in the inspector and
/// to the screen reader, and the port's hover text says it is connected.
#[test]
fn a_root_cable_leaves_note_and_octave_unused() {
    let mut ui = Ui::open("subtractive.ron");
    let (chord, lfo) = {
        let app = ui.app_mut();
        let chord = app.session.controller.add_module(&pitch::CHORD).unwrap();
        let lfo = app.session.controller.add_module(&lfo::LFO).unwrap();
        app.session.positions.insert(chord.0, (900.0, 600.0));
        app.session.positions.insert(lfo.0, (600.0, 600.0));
        app.commit();
        (chord, lfo)
    };
    let plays = "Not connected, plays the note in the octave Octave sets";
    assert_eq!(
        port_said(&mut ui, chord.0, "root"),
        (format!("{plays}."), format!("Pitch input. {plays}."), plays.to_string())
    );
    for param in ["note", "octave"] {
        assert_eq!(param_unused(&mut ui, chord.0, param).0, None, "{param} sets the root");
    }

    ui.app_mut()
        .session
        .controller
        .connect_ports(lfo, output!(lfo::LFO, "out"), chord, input!(pitch::CHORD, "root"))
        .unwrap();
    ui.app_mut().commit();
    let (_, hover, _) = port_said(&mut ui, chord.0, "root");
    assert!(hover.starts_with("Pitch input. Connected"), "{hover}");
    let unused = "Not used while a root cable is connected";
    for param in ["note", "octave"] {
        let (shown, spoken) = param_unused(&mut ui, chord.0, param);
        assert_eq!(shown.as_deref(), Some(unused), "{param}");
        assert!(spoken.ends_with(&format!(", {unused}")), "{spoken}");
    }
    assert_eq!(param_unused(&mut ui, chord.0, "shape").0, None, "the shape still acts");
}
