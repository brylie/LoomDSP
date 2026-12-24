use super::*;
use crate::{Exposed, ItemRef, Patch, PatchModule, SubPatch};
use kudelma_core::ModuleDescriptor;
use kudelma_modules::{env, filter};

/// What a test puts on a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum What {
    /// A filter's cutoff: a knob, 3 by 3.
    Knob,
    /// An envelope's level: a light, 3 by 2.
    Light,
    /// A filter's output: a meter, 3 by 6, that grows.
    Meter,
}

impl What {
    /// The module and the item it is of.
    fn item(self) -> (&'static ModuleDescriptor, ItemRef) {
        match self {
            Self::Knob => (&filter::SVF, ItemRef::param("cutoff")),
            Self::Light => (&env::ENVELOPE, ItemRef::display("level")),
            Self::Meter => (&filter::SVF, ItemRef::output("low_pass")),
        }
    }
}

/// The facts of `items`, as a surface that exposes them has them.
pub(super) fn facts(items: &[(String, What)]) -> Vec<PanelItem> {
    let mut definition = SubPatch::new("Voice");
    for (index, (name, what)) in items.iter().enumerate() {
        let id = index as u32 + 1;
        let (kind, item) = what.item();
        definition.modules.push(PatchModule::new(id, kind.kind()));
        definition.exposed.push(Exposed {
            hover: None,
            name: name.clone(),
            module: id,
            item,
            range: None,
            grid: None,
        });
    }
    let mut patch = Patch::new("P");
    patch.subpatches.insert("voice".to_string(), definition);
    patch.item_facts(&kudelma_modules::registry(), "voice")
}

/// The panel `text`, which is settled, of a surface with `items`.
pub(super) fn arranging(items: &[(&str, What)], text: &str) -> Arranging {
    let items: Vec<(String, What)> = items.iter().map(|(name, what)| ((*name).into(), *what)).collect();
    let panel: DesignedPanel = ron::from_str(text).expect("the panel reads");
    let items = facts(&items);
    assert_eq!(panel.clone().settle(&items), [], "the panel is settled");
    Arranging::new(Some(&panel), items)
}

/// A panel of knobs, called `a`, `b`, `c`, and on, with their corners here.
pub(super) fn knobs(places: &[(i64, i64)]) -> Arranging {
    let names = "abcdefghijklmnopqrstuvwxyz";
    let items: Vec<(&str, What)> = (0..places.len()).map(|i| (&names[i..=i], What::Knob)).collect();
    let widgets = places.iter().zip(&items);
    let widgets: String = widgets
        .map(|((x, y), (name, _))| format!("Widget(kind: Knob, at: ({x}, {y}), bind: \"{name}\"),"))
        .collect();
    arranging(&items, &format!("Panel(size: (64, 64), widgets: [{widgets}])"))
}

/// The widget called `name`.
pub(super) fn widget(name: &str) -> PanelPart {
    PanelPart::Widget(name.to_string())
}

/// The widgets called `names`.
pub(super) fn widgets(names: &[&str]) -> Vec<PanelPart> {
    names.iter().map(|name| widget(name)).collect()
}

/// The first frame with this title.
pub(super) fn frame(panel: &DesignedPanel, title: &str) -> PanelPart {
    let titled = |f: &&PanelFrame| f.title.as_deref().unwrap_or_default() == title;
    PanelPart::Frame(panel.frames.iter().find(titled).expect("a frame with this title").key)
}

/// The first label with this text.
pub(super) fn label(panel: &DesignedPanel, text: &str) -> PanelPart {
    let says = |l: &&PanelLabel| l.text == text;
    PanelPart::Label(panel.labels.iter().find(says).expect("a label with this text").key)
}

/// The corner of the widget `name`.
pub(super) fn at(panel: &DesignedPanel, name: &str) -> (i64, i64) {
    panel.widget(name).expect("a widget of this name").at
}

/// What `change` leaves. Settling it again changes nothing.
pub(super) fn done(arranging: &Arranging, selection: &[PanelPart], change: Change) -> Arranged {
    let arranged = arranging.change(selection, &change).expect("the change is made");
    let mut again = arranged.panel.clone();
    assert_eq!(again.settle(arranging.items()), []);
    assert_eq!(again, arranged.panel);
    arranged
}

/// Why `change` is refused, as the player reads it.
pub(super) fn refused(arranging: &Arranging, selection: &[PanelPart], change: Change) -> String {
    let refusal = arranging.change(selection, &change).expect_err("the change is refused");
    refusal.to_string()
}

/// Show as keeps the corner where there is room, else takes the nearest free
/// place, and refuses a widget from another group.
#[test]
fn show_as_keeps_the_corner_where_there_is_room() {
    let panel = knobs(&[(0, 0), (10, 10), (10, 14)]);
    let show = |name: &str, kind| Change::ShowAs(name.to_string(), kind);
    let there = done(&panel, &[], show("a", PanelKind::Fader)).panel;
    assert_eq!(
        (at(&there, "a"), there.widget("a").unwrap().kind),
        ((0, 0), PanelKind::Fader)
    );
    // A fader is 3 by 8, and c is four rows below b, so b goes beside it.
    let beside = done(&panel, &[], show("b", PanelKind::Fader)).panel;
    assert_eq!(at(&beside, "b"), (7, 10));
    assert_eq!(at(&beside, "c"), (10, 14), "the other stays");
    assert_eq!(
        refused(&panel, &[], show("a", PanelKind::Meter)),
        "a has no such widget."
    );
    let same = done(&panel, &[], show("a", PanelKind::Knob)).panel;
    assert_eq!(same, *panel.panel());
}

/// A meter that was made larger takes the own size of what it becomes.
#[test]
fn show_as_takes_the_new_widgets_own_size() {
    let panel = arranging(
        &[("m", What::Meter)],
        r#"Panel(size: (64, 64), widgets: [Widget(kind: Meter, at: (2, 2), bind: "m", size: Some((20, 20)))])"#,
    );
    let scope = done(&panel, &[], Change::ShowAs("m".to_string(), PanelKind::Scope)).panel;
    assert_eq!(scope.widget("m").unwrap().size, None);
    assert_eq!(at(&scope, "m"), (2, 2));
}

/// The palette puts a label at the first free place, and a frame at the first
/// place clear of everything, and says which item that is.
#[test]
fn the_palette_adds_at_the_first_free_place() {
    let panel = arranging(
        &[("a", What::Knob)],
        r#"Panel(size: (12, 12), widgets: [Widget(kind: Knob, at: (0, 0), bind: "a")],
            labels: [Label(at: (3, 0), text: "Hi")])"#,
    );
    let label = done(&panel, &[], Change::AddLabel);
    let added = label.added.expect("the label");
    let place = |panel: &DesignedPanel, part| panel.area_of(part, &[]).unwrap();
    assert_eq!(place(&label.panel, &added), Area::new((4, 0), (3, 1)));
    assert_eq!(label.panel.part_name(&added).as_deref(), Some("Label"));
    let frame = done(&panel, &[], Change::AddFrame);
    let added = frame.added.expect("the frame");
    assert_eq!(place(&frame.panel, &added), Area::new((4, 0), (8, 6)));
    assert_eq!(frame.panel.part_name(&added).as_deref(), Some("Group"));
}

/// With no place, or with as many as there can be, nothing is added.
#[test]
fn the_palette_refuses_with_no_room() {
    let full = arranging(
        &[("m", What::Meter)],
        r#"Panel(size: (64, 64), widgets: [Widget(kind: Meter, at: (0, 0), bind: "m", size: Some((64, 64)))])"#,
    );
    let refuses = |change| refused(&full, &[], change);
    assert_eq!(refuses(Change::AddFrame), "No room for a frame. Move something first.");
    assert_eq!(refuses(Change::AddLabel), "No room for a label. Move something first.");
    let labels: String = (0..256)
        .map(|i| format!("Label(at: ({}, 0), text: \"x\"),", i % 64))
        .collect();
    let many = arranging(&[], &format!("Panel(size: (64, 1), labels: [{labels}])"));
    assert_eq!(
        refused(&many, &[], Change::AddLabel),
        "The panel has 256 labels, the most it can have."
    );
    let frames: String = (0..256)
        .map(|i| format!("Frame(at: ({}, {}), size: (2, 2)),", 2 * (i % 32), 2 * (i / 32)))
        .collect();
    let many = arranging(&[], &format!("Panel(size: (64, 16), frames: [{frames}])"));
    assert_eq!(
        refused(&many, &[], Change::AddFrame),
        "The panel has 256 frames, the most it can have."
    );
}

/// A label keeps its text when it is emptied, and a frame loses its title.
#[test]
fn a_label_needs_text_and_a_frame_needs_no_title() {
    let panel = arranging(
        &[],
        r#"Panel(size: (12, 12), labels: [Label(at: (0, 0), text: "Reverb")],
            frames: [Frame(at: (2, 2), size: (4, 4), title: Some("Filter"))])"#,
    );
    let PanelPart::Label(text) = label(panel.panel(), "Reverb") else {
        unreachable!()
    };
    let PanelPart::Frame(title) = frame(panel.panel(), "Filter") else {
        unreachable!()
    };
    let says = |text_now: &str| Change::Text(text, text_now.to_string());
    let called = |now: &str| Change::Title(title, now.to_string());
    assert_eq!(refused(&panel, &[], says("  ")), "A label needs text. Kept \"Reverb\".");
    assert_eq!(done(&panel, &[], says(" Room ")).panel.labels[0].text, "Room");
    assert_eq!(
        done(&panel, &[], called("Amp")).panel.frames[0].title.as_deref(),
        Some("Amp")
    );
    assert_eq!(done(&panel, &[], called(" ")).panel.frames[0].title, None);
    // Both are one line, with nothing hidden, as a name is.
    let pasted = " Big\n room\u{202e}  now\u{200b}";
    assert_eq!(done(&panel, &[], says(pasted)).panel.labels[0].text, "Big room now");
    let title = done(&panel, &[], called(pasted)).panel.frames[0].title.clone();
    assert_eq!(title.as_deref(), Some("Big room now"));
    assert_eq!(
        refused(&panel, &[], says("\u{200b}")),
        "A label needs text. Kept \"Reverb\"."
    );
    assert_eq!(done(&panel, &[], called("\u{200b}")).panel.frames[0].title, None);
}

/// A widget is fixed to a controller slot, and one that has it gives it up.
#[test]
fn a_slot_moves() {
    let arranging = knobs(&[(0, 0), (3, 0)]);
    let slots = |arranging: &Arranging| arranging.panel().widgets.iter().map(|w| w.slot).collect::<Vec<_>>();
    let fix = |arranging: &Arranging, name: &str, slot| {
        let change = Change::Slot(name.to_string(), slot);
        let arranged = arranging.change(&[], &change).expect("a slot it can have");
        Arranging::new(Some(arranged.panel()), arranging.items().to_vec())
    };
    let first = fix(&arranging, "a", Some(3));
    assert_eq!(slots(&first), [Some(3), None]);
    let moved = fix(&first, "b", Some(3));
    assert_eq!(slots(&moved), [None, Some(3)]);
    // Both can have none, and one that is gone takes nothing.
    assert_eq!(slots(&fix(&moved, "a", None)), [None, Some(3)]);
    assert_eq!(slots(&fix(&moved, "z", Some(3))), [None, Some(3)]);
    assert_eq!(slots(&fix(&moved, "b", None)), [None, None]);
}

/// A widget's caption is changed, and taken away. One that is the item's name
/// is none, and one that is the same as before changes nothing.
#[test]
fn a_caption_is_changed() {
    let arranging = knobs(&[(0, 0), (3, 0)]);
    let captioned = |arranging: &Arranging, text: &str| {
        let change = Change::Caption("a".to_string(), text.to_string());
        arranging.change(&[], &change).expect("a caption it can have")
    };
    let caption = |arranged: &Arranged| arranged.panel().widget("a").expect("a").caption.clone();
    let bright = captioned(&arranging, "  Bright ");
    assert_eq!(caption(&bright).as_deref(), Some("Bright"));
    assert_eq!(bright.panel().widget("b").expect("b").caption, None);
    let now = Arranging::new(Some(bright.panel()), arranging.items().to_vec());
    let pasted = captioned(&arranging, " Very\n bright\u{202e}");
    assert_eq!(caption(&pasted).as_deref(), Some("Very bright"));
    for none in ["", "  ", "a", " a ", "\u{200b}", "a\u{2060}"] {
        assert_eq!(caption(&captioned(&now, none)), None, "{none:?}");
        assert_eq!(captioned(&arranging, none).panel(), arranging.panel());
    }
    assert_eq!(captioned(&now, "Bright").panel(), now.panel());
    // A widget that is gone.
    let gone = Change::Caption("z".to_string(), "Bright".to_string());
    assert_eq!(now.change(&[], &gone).expect("nothing").panel(), now.panel());
}

/// A caption that is the item's name goes with the name. Another stays.
#[test]
fn a_caption_that_is_the_name_goes_with_it() {
    for (caption, after) in [("Cutoff", None), ("Bright", Some("Bright"))] {
        let text = format!(
            "Panel(size: (4, 4), widgets: [Widget(kind: Knob, at: (0, 0), bind: \"Cutoff\", caption: Some(\"{caption}\"))])"
        );
        let mut panel: DesignedPanel = ron::from_str(&text).expect("the panel reads");
        panel.rename("Cutoff", "Tone");
        assert_eq!(panel.widget("Tone").expect("renamed").caption.as_deref(), after);
    }
}

/// A widget is called by its caption where it has one.
#[test]
fn a_widget_is_called_by_its_caption() {
    let panel = arranging(
        &[("a", What::Knob)],
        r#"Panel(size: (12, 12), widgets: [Widget(kind: Knob, at: (0, 0), bind: "a", caption: Some("Cut"))])"#,
    );
    assert_eq!(panel.panel().part_name(&widget("a")).as_deref(), Some("Cut"));
    assert_eq!(panel.panel().part_name(&widget("b")), None);
}

/// The parts of a panel are in reading order, each frame before what it
/// holds.
#[test]
fn parts_are_in_reading_order() {
    let panel = arranging(
        &[("a", What::Knob), ("b", What::Knob)],
        r#"Panel(size: (20, 12), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "a"),
            Widget(kind: Knob, at: (8, 1), bind: "b"),
        ], labels: [Label(at: (12, 2), text: "Hi")], frames: [Frame(at: (8, 0), size: (8, 6), title: Some("F"))])"#,
    );
    let now = panel.panel();
    assert_eq!(
        now.parts(panel.items()),
        [widget("a"), frame(now, "F"), widget("b"), label(now, "Hi")]
    );
}

/// A selection that names what is gone acts on the rest, and on nothing when
/// nothing is left.
#[test]
fn what_is_gone_is_no_part_of_a_selection() {
    let panel = knobs(&[(0, 0), (10, 10)]);
    let gone = PanelPart::Frame(MarkKey::NONE);
    let moved = done(
        &panel,
        &[gone.clone(), widget("z"), widget("a")],
        Change::Step(Way::Right, 1),
    );
    assert_eq!(at(&moved.panel, "a"), (1, 0));
    let select = "Select an item";
    assert_eq!(refused(&panel, &[gone], Change::Step(Way::Right, 1)), select);
}

/// A full panel with the knob `low` below row 64. The light `l` has two free
/// rows above it and two below it, and no three in a row.
fn one_too_many() -> Arranging {
    let items = [
        ("top", What::Meter),
        ("side", What::Meter),
        ("l", What::Light),
        ("low", What::Knob),
    ];
    let panel = r#"Panel(size: (64, 67), widgets: [
        Widget(kind: Meter, at: (0, 0), bind: "top", size: Some((64, 57))),
        Widget(kind: Meter, at: (3, 57), bind: "side", size: Some((61, 7))),
        Widget(kind: Light, at: (0, 59), bind: "l"),
        Widget(kind: Knob, at: (0, 64), bind: "low"),
    ])"#;
    arranging(&items, panel)
}

/// On a full panel a widget below row 64 stays there, and goes into a place
/// that a change frees.
#[test]
fn a_freed_place_takes_the_widget_below() {
    let panel = one_too_many();
    let refuses = |way| refused(&panel, &[widget("low")], Change::Step(way, 1));
    assert_eq!(refuses(Way::Down), "No room below");
    assert_eq!(refuses(Way::Left), "No room to the left");
    assert_eq!(refuses(Way::Right), "No room to the right");
    assert_eq!(refuses(Way::Up), "No room above");
    let nowhere = refused(&panel, &[widget("low")], Change::Drag((0, -3)));
    assert_eq!(nowhere, "No room there. Nothing moved.");
    let freed = done(&panel, &[widget("l")], Change::Drag((0, -1)));
    assert_eq!(at(&freed.panel, "l"), (0, 58));
    assert_eq!(at(&freed.panel, "low"), (0, 61));
    assert_eq!(freed.moved, BTreeSet::from(["low".to_string()]));
    assert_eq!(freed.panel.size, (64, 64), "nothing is below row 64 any more");
    let back = done(&panel, &[widget("l")], Change::Drag((0, 0)));
    assert_eq!(back.panel, *panel.panel());
    assert!(back.moved.is_empty());
}

/// A frame dragged up one row on [`one_too_many`] takes the light with it.
/// The panel then settles the knob below row 64 into the frame's new place.
/// A moved frame never takes a control in (E10), so the drag is refused.
#[test]
fn a_settle_never_puts_a_widget_in_a_moved_frame() {
    let mut panel = one_too_many().panel().clone();
    panel.frames.push(crate::panel::PanelFrame {
        at: (0, 56),
        size: (3, 9),
        title: Some("Box".to_string()),
        ..Default::default()
    });
    let items = one_too_many().items().to_vec();
    let panel = Arranging::new(Some(&panel), items);
    let moved = frame(panel.panel(), "Box");
    let said = refused(&panel, &[moved], Change::Drag((0, -1)));
    assert_eq!(said, "low is in the way. Move it first.");
}

/// Two frames overlap, and a knob is inside both; it belongs to the one
/// placed first. Align moves the other one first, so the knob would change
/// frames. A moved frame never takes a control in (E10), so Align is refused.
#[test]
fn align_never_gives_a_moved_frame_a_widget() {
    let panel = arranging(
        &[("k", What::Knob)],
        r#"Panel(size: (40, 20), widgets: [
            Widget(kind: Knob, at: (6, 3), bind: "k"),
        ], frames: [
            Frame(at: (4, 2), size: (8, 8), title: Some("A")),
            Frame(at: (5, 1), size: (8, 8), title: Some("B")),
        ], labels: [Label(at: (20, 0), text: "Far")])"#,
    );
    assert_eq!(
        panel
            .panel()
            .frame_of(&super::super::Area::new((6, 3), (3, 3)))
            .map(|i| panel.panel().frames[i].title.clone()),
        Some(Some("B".to_string()))
    );
    let selection = [frame(panel.panel(), "A"), label(panel.panel(), "Far")];
    let said = refused(&panel, &selection, Change::Align(super::align::Edge::Top));
    assert_eq!(said, "k is in the way. Move it first.");
}

/// A widget that becomes taller at the bottom goes to the nearest place on
/// the panel, and on a full panel it is refused.
#[test]
fn show_as_never_goes_off_the_panel() {
    let fader = |panel: &Arranging| panel.change(&[], &Change::ShowAs("a".to_string(), PanelKind::Fader));
    let panel = knobs(&[(0, 61)]);
    let shown = fader(&panel).expect("there is room");
    assert_eq!(at(&shown.panel, "a"), (0, 56));
    assert!(shown.moved.is_empty(), "nothing else moved");
    let full = arranging(
        &[("a", What::Knob), ("m", What::Meter)],
        r#"Panel(size: (64, 64), widgets: [
            Widget(kind: Meter, at: (0, 0), bind: "m", size: Some((64, 61))),
            Widget(kind: Knob, at: (0, 61), bind: "a"),
        ])"#,
    );
    let refusal = fader(&full).expect_err("there is none");
    assert_eq!(refusal, Refusal::NoRoomThere);
    // A widget that is below row 64 already stays there.
    let low = one_too_many();
    let shown = done(&low, &[], Change::ShowAs("low".to_string(), PanelKind::Fader)).panel;
    assert_eq!(at(&shown, "low"), (0, 64));
}

/// A derived panel is written out as it is shown.
#[test]
fn a_derived_panel_is_written_out_as_it_is_shown() {
    let items: Vec<(String, What)> = ["a", "b", "c", "d", "e"]
        .map(|name| (name.to_string(), What::Knob))
        .into();
    let panel = Arranging::new(None, facts(&items));
    assert!(panel.was_derived());
    let now = panel.panel();
    assert_eq!(now.size, (12, 6));
    assert_eq!(["a", "d", "e"].map(|name| at(now, name)), [(0, 0), (9, 0), (0, 3)]);
    let moved = done(&panel, &[widget("a")], Change::Step(Way::Down, 1));
    assert!(moved.moved.is_empty(), "nothing was put right");
    let one = Arranging::new(None, facts(&items[..1]));
    assert_eq!(one.panel().size, (10, 3), "a panel is shown no smaller");
}

/// A derived panel of 100 rows is put right, which counts what moved, stays
/// the same when it is settled twice, and reads back as it was saved.
#[test]
fn a_tall_derived_panel_is_put_right_once() {
    let items: Vec<(String, What)> = (0..136).map(|i| (format!("k{i}"), What::Knob)).collect();
    let items = facts(&items);
    let shown = DesignedPanel::derived(&items);
    assert_eq!(shown.widgets.last().unwrap().at.1, 99);
    let panel = Arranging::new(None, items.clone());
    let start = done(&panel, &[widget("k0")], Change::Drag((0, 0)));
    assert!(start.moved.is_empty() && start.no_room.is_empty(), "nothing changed");
    // 21 rows of knobs reach row 63, and 13 of the 34 rows move.
    let arranged = done(&panel, &[widget("k0")], Change::Step(Way::Right, 60));
    assert_eq!(arranged.moved.len(), 13 * 4);
    assert!(arranged.no_room.is_empty());
    let on_panel = |w: &crate::PanelWidget| Area::new(w.at, (3, 3)).fits();
    assert!(arranged.panel.widgets.iter().all(on_panel));
    let mut read: DesignedPanel = ron::from_str(&ron::to_string(&arranged.panel).unwrap()).unwrap();
    assert_eq!(read.settle(&items), []);
    assert_eq!(read, arranged.panel);
}

/// A derived panel that has more items than one can hold says which have no
/// room.
#[test]
fn a_derived_panel_says_what_has_no_room() {
    let items: Vec<(String, What)> = (0..2_000).map(|i| (format!("k{i}"), What::Knob)).collect();
    let panel = Arranging::new(None, facts(&items));
    let arranged = panel.change(&[], &Change::ResizePanel((1, 0))).unwrap();
    let shown = arranged.panel.widgets.len();
    assert_eq!(arranged.no_room.len(), 2_000 - shown);
    assert!(shown >= 21 * 85, "{shown} knobs up to row 255");
}

/// A panel with as much on it as there can be moves as one, aligns, and goes
/// back to where it was.
#[test]
fn a_full_selection_moves_as_one() {
    let items: Vec<(String, What)> = (0..256).map(|i| (format!("k{i}"), What::Knob)).collect();
    let place = |i: i64| (4 * (i % 16), 4 * (i / 16) - i64::from(i / 16 == 15));
    let marks = |one: fn((i64, i64)) -> String| (0..256).map(|i| one(place(i))).collect::<String>();
    let widgets: String = (0..256)
        .map(|i| format!("Widget(kind: Knob, at: {:?}, bind: \"k{i}\"),", place(i)))
        .collect();
    let labels = marks(|at| format!("Label(at: {at:?}, text: \"x\"),"));
    let frames = marks(|at| format!("Frame(at: {at:?}, size: (3, 3), title: Some(\"F\")),"));
    let text = format!("Panel(size: (64, 64), widgets: [{widgets}], labels: [{labels}], frames: [{frames}])");
    let panel: DesignedPanel = ron::from_str(&text).unwrap();
    let panel = Arranging::new(Some(&panel), facts(&items));
    let all = panel.panel().parts(panel.items());
    assert_eq!(all.len(), 3 * 256);
    let moved = done(&panel, &all, Change::Step(Way::Right, 1));
    assert_eq!(moved.panel.frames[255].at, (61, 59));
    let again = Arranging::new(Some(&moved.panel), panel.items().to_vec());
    let back = done(&again, &all, Change::Drag((-1, 0)));
    assert_eq!(back.panel, *panel.panel());
}

/// A pseudo-random number below `most`, the same on every run.
pub(super) fn dice(seed: &mut u64, most: i64) -> i64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    i64::try_from((*seed >> 33) % most.unsigned_abs()).unwrap()
}

/// Whatever a player does, no two widgets overlap, nothing is off the panel,
/// no two frames that were apart meet, and only a resize gives a frame a
/// widget that was outside and did not move. Plays `count` random changes
/// from `seed` on a fresh panel, and returns how many were made and how many
/// refused.
fn random_changes(mut seed: u64, count: usize) -> (usize, usize) {
    let items = [
        ("a", What::Knob),
        ("b", What::Knob),
        ("c", What::Meter),
        ("d", What::Light),
        ("e", What::Knob),
        ("f", What::Meter),
    ];
    let names: Vec<(String, What)> = items.iter().map(|(name, what)| ((*name).to_string(), *what)).collect();
    let facts = facts(&names);
    let mut panel = DesignedPanel::default();
    panel.settle(&facts);
    let (mut made, mut refused) = (0, 0);
    for _ in 0..count {
        let arranging = Arranging::new(Some(&panel), facts.clone());
        let parts = arranging.panel().parts(&facts);
        let one = parts[dice(&mut seed, parts.len() as i64) as usize].clone();
        let selection: Vec<PanelPart> = parts.into_iter().filter(|_| dice(&mut seed, 3) == 0).collect();
        let by = (dice(&mut seed, 41) - 20, dice(&mut seed, 41) - 20);
        let way = [Way::Left, Way::Right, Way::Up, Way::Down][dice(&mut seed, 4) as usize];
        let edges = [
            Edge::Left,
            Edge::Right,
            Edge::Top,
            Edge::Bottom,
            Edge::Centre,
            Edge::Middle,
        ];
        let change = match dice(&mut seed, 12) {
            0 | 1 => Change::Drag(by),
            2 => Change::Step(way, 1),
            3 => Change::Step(way, 10),
            // Resize and grow take one part, or they are refused before they
            // run. Three in four get one part; the rest keep the random
            // selection, so their refusals are checked too.
            4 => Change::Resize(by),
            5 => Change::Grow(way),
            6 => Change::Align(edges[dice(&mut seed, 6) as usize]),
            7 => Change::Distribute(if by.0 > 0 { Line::Horizontal } else { Line::Vertical }),
            8 => Change::Group,
            9 if by.0 > 10 => Change::Ungroup,
            10 => Change::ResizePanel(by),
            11 if by.0 > 0 => {
                let name = items[dice(&mut seed, 6) as usize].0.to_string();
                let kinds = [
                    PanelKind::Knob,
                    PanelKind::Fader,
                    PanelKind::Number,
                    PanelKind::Meter,
                    PanelKind::Scope,
                    PanelKind::Readout,
                ];
                Change::ShowAs(name, kinds[dice(&mut seed, 6) as usize])
            }
            _ if by.1 > 0 => Change::AddFrame,
            _ => Change::AddLabel,
        };
        let selection = if matches!(change, Change::Resize(_) | Change::Grow(_)) && dice(&mut seed, 4) != 0 {
            vec![one]
        } else {
            selection
        };
        let before = Places::of(arranging.panel(), &facts);
        let why_not = arranging.why_not(&selection, &change);
        let arranged = match arranging.change(&selection, &change) {
            Ok(arranged) => arranged,
            Err(refusal) => {
                // What a menu says of a selection is what the change says.
                let of_selection = matches!(
                    refusal,
                    Refusal::SelectItem
                        | Refusal::SelectTwo
                        | Refusal::SelectThree
                        | Refusal::SelectOne
                        | Refusal::SelectControl
                        | Refusal::SelectFrame
                        | Refusal::FrameInFrame
                        | Refusal::OneSize(_)
                );
                assert_eq!(why_not, of_selection.then_some(refusal), "{change:?}");
                refused += 1;
                continue;
            }
        };
        assert_eq!(why_not, None, "{change:?}");
        made += 1;
        let after = Places::of(&arranged.panel, &facts);
        for (index, area) in after.widgets.iter().enumerate() {
            assert!(area.fits(), "{change:?}");
            let clear = after.widgets[..index].iter().all(|other| !other.overlaps(area));
            assert!(clear, "{change:?}");
        }
        assert!(
            after.labels.iter().all(Area::fits) && after.frames.iter().all(Area::fits),
            "{change:?}"
        );
        for (index, area) in after.frames.iter().enumerate() {
            let clear = after.frames[..index].iter().all(|other| !other.overlaps(area));
            assert!(clear, "{change:?}");
            let key = arranged.panel.frames[index].key;
            let was = arranging.panel().frames.iter().position(|f| f.key == key);
            let (Some(was), false) = (was, matches!(change, Change::Resize(_) | Change::Grow(_))) else {
                continue;
            };
            for (widget, place) in arranged.panel.widgets.iter().zip(&after.widgets) {
                let part = PanelPart::Widget(widget.bind.clone());
                let from = arranging.panel().area_of(&part, &facts).unwrap();
                let taken = area.holds(place) && !before.frames[was].holds(&from);
                let itself = before.frames[was] == *area && from != *place;
                assert!(!taken || itself, "{change:?} took in {}", widget.bind);
            }
        }
        panel = arranged.panel;
        if panel.frames.len() > 8 {
            panel.frames.truncate(2);
        }
    }
    (made, refused)
}

/// [`random_changes`] in eight chains of 500 changes, one test each, so the
/// test runner spreads them over its cores. A chain reaches every kind of
/// panel the rules care about well within 500 changes: frames are cut back
/// to two once there are more than eight.
mod no_change_breaks_the_rules_of_a_panel {
    use super::random_changes;

    /// Runs the chain from `seed`, and checks that it made and refused
    /// enough changes to test both.
    fn chain(seed: u64) {
        let (made, refused) = random_changes(seed, 500);
        assert!(made > 125 && refused > 40, "{made} changes and {refused} refusals");
    }

    /// The first chain.
    #[test]
    fn chain_1() {
        chain(7);
    }

    /// The second chain.
    #[test]
    fn chain_2() {
        chain(8);
    }

    /// The third chain.
    #[test]
    fn chain_3() {
        chain(9);
    }

    /// The fourth chain.
    #[test]
    fn chain_4() {
        chain(10);
    }

    /// The fifth chain.
    #[test]
    fn chain_5() {
        chain(11);
    }

    /// The sixth chain.
    #[test]
    fn chain_6() {
        chain(12);
    }

    /// The seventh chain.
    #[test]
    fn chain_7() {
        chain(13);
    }

    /// The eighth chain.
    #[test]
    fn chain_8() {
        chain(14);
    }
}

/// The list of every item with its place agrees with what each item is asked
/// alone, and places the widgets once for all of them.
#[test]
fn every_item_is_placed_at_once() {
    let panel = arranging(
        &[("a", What::Knob), ("b", What::Knob), ("c", What::Meter)],
        r#"Panel(size: (30, 12), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "a", caption: Some("Cut")),
            Widget(kind: Knob, at: (8, 1), bind: "b"),
            Widget(kind: Meter, at: (20, 0), bind: "c"),
        ], labels: [Label(at: (12, 2), text: "Hi")], frames: [Frame(at: (8, 0), size: (8, 6), title: Some("F"))])"#,
    );
    let (now, items) = (panel.panel(), panel.items());
    let (placed, work) = super::super::test_support::work(|| now.placed_parts(items));
    assert_eq!(work.placed, 1, "the widgets are placed once");
    let parts: Vec<PanelPart> = placed.iter().map(|placed| placed.part.clone()).collect();
    assert_eq!(parts, now.parts(items));
    for placed in &placed {
        assert_eq!(Some(placed.area), now.area_of(&placed.part, items));
        assert_eq!(Some(&placed.name), now.part_name(&placed.part).as_ref());
    }
    let frames: Vec<Option<usize>> = placed.iter().map(|placed| placed.frame).collect();
    assert_eq!(frames, [None, None, Some(0), Some(0), None], "{parts:?}");
    let kinds: Vec<Option<PanelKind>> = placed.iter().map(|placed| placed.kind).collect();
    let knob = Some(PanelKind::Knob);
    assert_eq!(kinds, [knob, None, knob, None, Some(PanelKind::Meter)]);
}
