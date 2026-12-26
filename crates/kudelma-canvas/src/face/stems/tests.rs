use super::*;
use crate::HandlePlace;
use crate::face::FaceValue;
use crate::face::{Archetype, FacePicture, FaceView};
use kudelma_ui::paint::packed;

/// The Resonant Body's face, 16 by 5 units, with its row of readouts.
fn layout() -> FaceLayout {
    let grid = DARK.canvas.tile.grid;
    let view = FaceView {
        bars_below: 0,
        archetype: Archetype::Stems,
        width: 16,
        height: 5,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    FaceLayout::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(16.0 * grid, 5.0 * grid)),
        &view,
    )
}

/// A value whose handle stands at the ring time `ring`.
fn value(ring: f32) -> FaceValue {
    FaceValue {
        handles: vec![HandlePlace {
            x: 0.0,
            y: ring_height(ring),
            shown: true,
            lifted: None,
        }],
        picture: FacePicture::Stems(StemsPicture::default()),
        ..FaceValue::default()
    }
}

/// `count` tones, evenly spread, each as loud as a strike makes it.
fn live(count: usize) -> StemsLive {
    let tone = |at: usize| StemTone {
        at: 0.1 + 0.8 * at as f32 / count as f32,
        strike: 1.0,
        now: 0.5,
        ring: 0.6,
    };
    StemsLive {
        tones: (0..count).map(tone).collect(),
    }
}

/// The shapes of `colour`, as their left, top, width, and height.
fn coloured(shapes: &[Shape], colour: Color) -> Vec<[f32; 4]> {
    let of = shapes.iter().filter(|shape| shape.fill() == packed(colour));
    of.map(|shape| shape.rect()).collect()
}

/// The stems and the bars each have about half of the plot, so a pixel of
/// either still says something.
#[test]
fn the_stems_and_the_bars_share_the_plot() {
    let layout = layout();
    let y = |share| layout.at(0.0, share).y;
    assert!(layout.fits);
    let (stems, bars) = (y(FOOT) - y(1.0), y(0.0) - y(HANG));
    assert!(stems >= 24.0, "the stems: {stems} px");
    assert!(bars >= 24.0, "the bars: {bars} px");
}

/// Up is how loud and down is how long: the bright stem is the part that
/// rings now, the faint one goes on from it to the strike's level, and the
/// bar hangs under the floor, as wide as the stem.
#[test]
fn a_tone_stands_on_the_floor_and_hangs_under_it() {
    let layout = layout();
    let shapes = marks(&layout, &live(1), &DARK);
    let audio = DARK.signal(SignalRole::Audio);
    let bright = coloured(&shapes, audio)[0];
    let faint = coloured(&shapes, audio.faded(DARK.faces.trace.faint_audio))[0];
    let bar = coloured(&shapes, DARK.surfaces.text_dim)[0];
    assert!(
        (faint[1] + faint[3] - bright[1]).abs() < 0.01,
        "the faint part ends at the bright"
    );
    assert!(
        (faint[1] - layout.plot.y).abs() < 0.01,
        "the loudest strike reaches the top"
    );
    let floor = layout.at(0.0, FLOOR).y;
    assert!(bright[1] + bright[3] < floor && bar[1] > floor);
    assert_eq!((bar[0], bar[2]), (bright[0], bright[2]));
}

/// The first tone's bar ends on the dashed line, where the handle stands, at
/// any ring time, and a tone that dies at once still has a bar.
#[test]
fn the_first_bar_ends_at_the_handle() {
    let layout = layout();
    for ring in [0.2, 0.6, 1.0] {
        let mut state = live(1);
        state.tones[0].ring = ring;
        let [_, y, _, height] = coloured(&marks(&layout, &state, &DARK), DARK.surfaces.text_dim)[0];
        let handle = layout.handle_point(value(ring).handles[0]);
        assert!(
            (y + height - handle.y).abs() < 0.01,
            "{ring}: {} and {}",
            y + height,
            handle.y
        );
    }
    let mut short = live(1);
    short.tones[0].ring = 0.0;
    let bar = coloured(&marks(&layout, &short, &DARK), DARK.surfaces.text_dim)[0];
    assert_eq!(bar[3], DARK.faces.stems.bar_min);
}

/// Where two tones stand too close, the one a strike makes louder is drawn,
/// whatever rings now, with its own bar. Stems far apart all stay.
#[test]
fn close_tones_draw_the_louder() {
    let layout = layout();
    let tone = |at, strike, now, ring| StemTone { at, strike, now, ring };
    let state = StemsLive {
        tones: vec![
            tone(0.5, 0.4, 0.4, 0.9),
            tone(0.505, 0.8, 0.1, 0.3),
            tone(0.6, 0.2, 0.0, 0.2),
        ],
    };
    let kept: Vec<f32> = drawn(&layout, &state, &DARK)
        .iter()
        .map(|(_, tone)| tone.strike)
        .collect();
    assert_eq!(kept, [0.8, 0.2]);
}

/// A tone under the floor draws nothing, unless a sound at the input makes
/// it ring, and one louder than a strike stops at the top.
#[test]
fn the_level_axis_holds_every_tone() {
    let layout = layout();
    let mut state = live(1);
    (state.tones[0].strike, state.tones[0].now) = (0.0, 0.0);
    assert!(marks(&layout, &state, &DARK).is_empty());
    state.tones[0].now = 1.7;
    let [_, y, ..] = coloured(&marks(&layout, &state, &DARK), DARK.signal(SignalRole::Audio))[0];
    assert!((y - layout.plot.y).abs() < 0.01, "{y}");
}

/// Up to 16 tones have wide stems, and more have thin ones.
#[test]
fn many_tones_have_thin_stems() {
    let width = |count| marks(&layout(), &live(count), &DARK)[0].rect()[2];
    assert_eq!(width(16), DARK.faces.stems.wide);
    assert_eq!(width(17), DARK.faces.stems.thin);
}

/// The handle is the short bar of one that moves up and down, clear of the
/// stems and inside the well at both ends of its way.
#[test]
fn the_handle_has_its_own_margin() {
    let layout = layout();
    let gap = DARK.faces.handle.gap;
    for ring in [0.0, 1.0] {
        let value = value(ring);
        let outline = crate::face::handle::outline(&layout, &value, 0, value.handles[0], &DARK).rect;
        assert_eq!([outline.width, outline.height], DARK.faces.handle.bar);
        assert!(outline.x - gap >= layout.well().x, "{outline:?}");
        assert!(
            outline.x + outline.width + gap <= across(&layout, 0.0),
            "clear of the lowest tone"
        );
        let row = layout.readouts.unwrap();
        assert!(outline.y + outline.height + gap <= row.y + 0.01, "clear of the readout");
    }
}

/// The Reduced step draws the floor alone, with no grid. The dashed line at the
/// first tone's ring time belongs to the handle, so no step draws it.
#[test]
fn the_reduced_step_keeps_the_floor() {
    let layout = layout();
    let count = |full| {
        let mut shapes = Vec::new();
        build(&layout, full, &DARK, &mut shapes);
        shapes
    };
    assert_eq!(count(false).len(), 1);
    let shapes = count(true);
    assert_eq!(shapes.len(), 1 + DECADES.len());
    let dashes = level_line(&layout, value(0.5).handles[0], &DARK);
    assert!(dashes.len() > 1 && !coloured(&dashes, DARK.surfaces.text_dim).is_empty());
    assert!(
        coloured(&shapes, DARK.surfaces.text_dim).is_empty(),
        "no dashes at rest"
    );
}
