//! The safe triangle on the way to a submenu (visual-system.md, Submenus,
//! the pointer, rule 3).

use super::{at, menu_item};
use crate::app::{App, Context, InputState, WindowSpec};
use crate::effect::Effects;
use crate::element::{Element, Length, Placement};
use crate::event::WindowState;
use crate::headless::Harness;
use crate::layout::tests::Mono;
use crate::view::{Layer, View};
use kudelma_ui_core::{PointerEvent, Size, UiId};
use std::time::Instant;

/// A menu of two items 100 wide, `opener` over `below`, and, when `submenu`
/// is set, a submenu of four items beside `opener`. Both close on a press
/// outside.
struct Menus {
    submenu: bool,
    /// What the app heard: a click on an item, or a press outside a menu.
    heard: Vec<Heard>,
}

/// What [`Menus`] hears.
#[derive(Debug, Clone, PartialEq)]
enum Heard {
    /// A click on the item.
    Clicked(UiId),
    /// A press outside the menu.
    Outside(UiId),
}

impl App for Menus {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = Heard;

    fn update(&mut self, message: Heard, _cx: &Context<'_, Heard>) -> Effects<Heard> {
        self.heard.push(message);
        Effects::none()
    }

    fn clicked(&self, id: &UiId) -> Option<Heard> {
        Some(Heard::Clicked(id.clone()))
    }

    fn pressed_outside(&self, root: &UiId) -> Option<Heard> {
        Some(Heard::Outside(root.clone()))
    }

    fn view(&self, view: &mut View) {
        view.panel_with(UiId::panel("menu"), Layer::Overlays, (), |_| {
            Element::column([menu_item("opener", 100.0), menu_item("below", 100.0)])
                .width(Length::Fixed(100.0))
                .closes_on_press_outside()
        });
        if self.submenu {
            view.panel_with(UiId::panel("sub"), Layer::Overlays, (), |_| {
                Element::column(["a", "b", "c", "d"].map(|key| menu_item(key, 100.0)))
                    .placed(Placement::Beside {
                        of: UiId::panel("menu").with("opener"),
                        inset: 0.0,
                    })
                    .closes_on_press_outside()
            });
        }
    }

    fn window(&self) -> WindowSpec {
        WindowSpec::default()
    }

    fn input(&self) -> InputState {
        InputState {
            layer: Layer::Overlays,
            home_first: false,
        }
    }
}

/// The menus, laid out in a 400 by 200 window.
fn menus(submenu: bool) -> Harness<Menus> {
    let mut harness = Harness::new(
        Menus {
            submenu,
            heard: Vec::new(),
        },
        WindowState::new(Size::new(400.0, 200.0)),
        Instant::now(),
    );
    harness.lay_out(&mut Mono::default());
    harness
}

/// On the way from an item to its submenu, the pointer crosses the next
/// item without focusing or hovering it; straight down, outside the triangle, it
/// focuses it as before. With no submenu, crossing it focuses it.
#[test]
fn the_way_to_a_submenu_keeps_its_item() {
    let (open, next) = (UiId::panel("menu").with("opener"), UiId::panel("menu").with("below"));
    let mut shown = menus(true);
    shown.step(at(50.0, 8.0, PointerEvent::Moved));
    assert_eq!(shown.runtime().focused(), Some(&open));
    shown.step(at(90.0, 20.0, PointerEvent::Moved));
    assert_eq!(
        shown.runtime().focused(),
        Some(&open),
        "crossing next, toward the submenu"
    );
    assert_eq!(
        shown.runtime().hovered(),
        Some(&open),
        "and the hover stays on its item"
    );
    shown.step(at(50.0, 28.0, PointerEvent::Moved));
    assert_eq!(
        shown.runtime().focused(),
        Some(&next),
        "straight down, outside the triangle"
    );

    let mut alone = menus(false);
    alone.step(at(50.0, 8.0, PointerEvent::Moved));
    alone.step(at(90.0, 20.0, PointerEvent::Moved));
    assert_eq!(
        alone.runtime().focused(),
        Some(&next),
        "with no submenu, crossing focuses"
    );
}

/// A press on an item of the menu under a submenu goes to that item, and
/// the submenu is not told of it, as on a native menu; a press outside
/// both tells both.
#[test]
fn a_press_in_the_menu_under_a_submenu_reaches_its_item() {
    use super::PointerButton;
    let mut shown = menus(true);
    shown.step(at(50.0, 28.0, PointerEvent::Pressed(PointerButton::Left)));
    shown.step(at(50.0, 28.0, PointerEvent::Released(PointerButton::Left)));
    assert_eq!(
        shown.app().heard,
        vec![Heard::Clicked(UiId::panel("menu").with("below"))],
        "the item heard it, and no menu was pressed outside"
    );
    shown.step(at(350.0, 150.0, PointerEvent::Pressed(PointerButton::Left)));
    assert_eq!(
        shown.app().heard[1..],
        [Heard::Outside(UiId::panel("menu")), Heard::Outside(UiId::panel("sub"))],
        "outside both"
    );
}
