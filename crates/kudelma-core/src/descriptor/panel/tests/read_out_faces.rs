//! The registry's checks of the faces that draw their module's read-out: a
//! slice face and a stems face (module-faces.md, The slice form, The
//! response curve's stems form).

use super::*;
use crate::{SliceDraw, SliceState, StemsDraw, StemsState, Tone};

/// A slice's length for the registry tests: its parameter.
fn length(params: &[f32], _: crate::Tempo) -> f32 {
    params[0]
}

/// Words for the registry tests.
fn no_word(_: &[f32]) -> &'static str {
    ""
}

/// No tones, for the registry tests.
fn no_tones(_: &[f32], _: f32, _: f32) -> Vec<Tone> {
    Vec::new()
}

/// The one parameter of a module with such a face.
static TIME: [ParamSpec; 1] = [param("time", 0.001, 2.0, 0.5, "s")];

/// A display from 0 to 1 named `name`.
const fn display(name: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label: "Now",
        description: "A value now.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// The displays both faces read.
static NOW: [DisplaySpec; 2] = [display("pitch"), display("moves")];

/// A slice face the registry takes.
static SLICE: FaceSpec = FaceSpec {
    kind: FaceKind::Slice,
    handles: &[Handle::along("time")],
    reads: &["moves"],
    mode: None,
    draws: FaceDraw::Slice(SliceDraw {
        seconds: length,
        spoken: no_word,
        moving: "moves",
    }),
};

/// What the stems face below draws.
const TONES: StemsDraw = StemsDraw {
    tones: no_tones,
    floor_db: -48.0,
    beside: &["time"],
    pitch: "pitch",
    moving: "moves",
};

/// A stems face the registry takes.
static STEMS: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[Handle::level("time")],
    reads: &["pitch", "moves"],
    mode: None,
    draws: FaceDraw::Stems(TONES),
};

/// A module whose panel holds `face` over its parameter's knob.
fn module(face: &'static FaceSpec) -> ModuleDescriptor {
    let widgets: &'static [Widget] = Box::leak(Box::new([Widget::face(0, 0, 9, 5, face), Widget::knob(0, 5, "time")]));
    ModuleDescriptor {
        params: &TIME,
        displays: &NOW,
        panel: Panel::new(9, 8, widgets),
        ..NAMED
    }
}

/// Both faces pass, and each asks for a read-out as long as its state, so
/// the app never reads a short one.
#[test]
fn a_read_out_face_has_room_for_its_state() {
    for (face, words) in [(&SLICE, SliceState::WORDS), (&STEMS, StemsState::WORDS)] {
        let module = module(face);
        assert!(module.check_panel().is_ok(), "{:?}", module.check_panel());
        assert_eq!(module.readout_words(), words);
    }
}

/// The registry refuses each kind of bad slice or stems face, with a
/// message that says what is wrong.
#[test]
fn the_registry_refuses_each_bad_read_out_face() {
    let refused = |face: FaceSpec, expected: &str| {
        let error = module(Box::leak(Box::new(face))).check_panel().unwrap_err();
        assert!(error.contains(expected), "expected {expected:?} in {error}");
    };
    refused(FaceSpec { reads: &[], ..SLICE }, "moves by `moves`");
    const LEVEL: &[Handle] = &[Handle::level("time")];
    refused(
        FaceSpec {
            handles: LEVEL,
            ..SLICE
        },
        "is a time, along the axis",
    );
    refused(
        FaceSpec {
            reads: &["moves"],
            ..STEMS
        },
        "moves by `pitch`",
    );
    refused(FaceSpec { handles: &[], ..STEMS }, "one handle, up and down");
    const ALONG: &[Handle] = &[Handle::along("time")];
    refused(
        FaceSpec {
            handles: ALONG,
            ..STEMS
        },
        "one handle, up and down",
    );
    let beside = FaceDraw::Stems(StemsDraw {
        beside: &["tune"],
        ..TONES
    });
    refused(FaceSpec { draws: beside, ..STEMS }, "no such parameter");
}

/// A slice face may have a handle on a choice, as it places each one by the
/// length its note gives (module-faces.md, A choice as a handle's twin). A
/// stems face may not.
#[test]
fn a_slice_face_takes_a_handle_on_a_choice() {
    static NOTE: [ParamSpec; 1] = [param("note", 0.0, 1.0, 0.0, "").integer().choices(&["1/4", "1/8"])];
    const ALONG: &[Handle] = &[Handle::along("note")];
    const LEVEL: &[Handle] = &[Handle::level("note")];
    let checked = |face: FaceSpec| {
        let face: &'static FaceSpec = Box::leak(Box::new(face));
        let widgets: &'static [Widget] =
            Box::leak(Box::new([Widget::face(0, 0, 9, 5, face), Widget::select(0, 5, "note")]));
        ModuleDescriptor {
            params: &NOTE,
            displays: &NOW,
            panel: Panel::new(9, 8, widgets),
            ..NAMED
        }
        .check_panel()
    };
    let slice = checked(FaceSpec {
        handles: ALONG,
        ..SLICE
    });
    assert!(slice.is_ok(), "{slice:?}");
    let stems = checked(FaceSpec {
        handles: LEVEL,
        ..STEMS
    });
    assert!(stems.unwrap_err().contains("gives each choice a place"));
}
