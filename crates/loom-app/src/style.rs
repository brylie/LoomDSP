//! The app's names for the style definition's tokens, and the looks it
//! builds from them for `loom-ui` (`docs/design/visual-system.md`, How the
//! app reads it). Every colour and text size comes from
//! [`loom_style::DARK`]: the constants here name its fields, so call sites
//! read `style::TEXT` and a restyle changes the definition, not this file
//! (ADR-0054, NFR-OSS-09). So are the chrome's metrics, its heights,
//! paddings, radii, and the widget sizes it hands `loom-ui`: this file
//! holds no number of its own, which the literal test checks
//! (visual-system.md, The literal rule).
//!
//! The canvas keeps its own text sizes in world units, because tile text
//! grows and shrinks with zoom.

/// The style definition the app's chrome reads. While there is one theme,
/// the chrome reads the compiled one.
const DARK: loom_style::Style = loom_style::DARK;

/// Table cells, row details, and captions in the inspector and matrix.
pub const SMALL: f32 = DARK.type_scale.small;
/// Running text, hover text, and the status bar.
pub const BODY: f32 = DARK.type_scale.body;
/// Buttons, fields, pick lists, and the labels of toggles and checkboxes.
pub const CONTROL: f32 = DARK.type_scale.control;
/// Section headings and the patch name.
pub const HEADING: f32 = DARK.type_scale.heading;
/// Help and dialog titles.
pub const TITLE: f32 = DARK.type_scale.title;
/// The marker of a toggle, checkbox, or radio button.
pub const SWITCH: f32 = DARK.type_scale.switch;

/// How high the stats bar is, in logical pixels: the bar and its slot in
/// the root panel, so the two cannot disagree. Whole
/// pixels, since the runtime's layout rounds to them (2026-11-17).
pub const STATS_BAR_HEIGHT: f32 = DARK.chrome.bars.stats;

/// How high the toolbar is, its rule included, in logical pixels: the
/// panel and its slot in the root panel. The rule is 1 px. Whole pixels,
/// since the runtime's layout rounds to them.
pub const TOOLBAR_HEIGHT: f32 = DARK.chrome.bars.toolbar;

/// How high the right column's row of tabs is, in logical pixels: the
/// row, and the space the root panel leaves above the inspector's slot:
/// a 13 px label at a line height of 1.3, with 4 px of padding in each tab
/// and 6 px around the row, rounded to whole pixels.
pub const RIGHT_TABS_HEIGHT: f32 = DARK.chrome.bars.right_tabs;

/// How wide the right column is, its inspector, matrix, and outline.
pub const RIGHT_COLUMN_WIDTH: f32 = DARK.chrome.right_column;

/// How high the breadcrumb is, its rule included, inside a sub-patch. At
/// the top level it takes no height.
pub const BREADCRUMB_HEIGHT: f32 = DARK.chrome.bars.breadcrumb;

/// The room around a button's label: 5 above and below, 10 at the sides.
pub const BUTTON_PADDING: loom_ui::Padding =
    loom_ui::Padding::symmetric(DARK.chrome.button.padding_y, DARK.chrome.button.padding_x);

/// The space between buttons side by side: within a toolbar group, and
/// between the breadcrumb's entries and their separators. At least the
/// focus ring's reach (its offset and its width) plus a margin, so a ring
/// never covers a neighbour's fill or its text (ui-layer.md, section 6,
/// rule 3; `no_focus_ring_reaches_a_neighbour`).
pub const BUTTON_SPACING: f32 = DARK.chrome.button.spacing;

/// The spacing scale (visual-system.md, The style definition, `chrome.space`):
/// one pixel, between rows of buttons that touch.
pub const SPACE_HAIR: f32 = DARK.chrome.space.hair;
/// Between lines of one item.
pub const SPACE_TIGHT: f32 = DARK.chrome.space.tight;
/// Between parts of one row or one group.
pub const SPACE_SMALL: f32 = DARK.chrome.space.small;
/// The usual room between items.
pub const SPACE_GAP: f32 = DARK.chrome.space.gap;
/// Between groups in a column, and a row's side padding.
pub const SPACE_ROW: f32 = DARK.chrome.space.row;
/// Between sections of a panel, and a panel's own padding.
pub const SPACE_GROUP: f32 = DARK.chrome.space.group;
/// Inside a dialog.
pub const SPACE_SECTION: f32 = DARK.chrome.space.section;

/// The toolbar's room: above and below its row, and at its ends.
pub const TOOLBAR_PADDING: loom_ui::Padding =
    loom_ui::Padding::symmetric(DARK.chrome.toolbar.padding_y, DARK.chrome.toolbar.padding_x);
/// The room between the toolbar's groups of buttons.
pub const TOOLBAR_GROUP_GAP: f32 = DARK.chrome.toolbar.group_gap;

/// The stats bar's room: above and below its row, and at its ends.
pub const STATS_PADDING: loom_ui::Padding =
    loom_ui::Padding::symmetric(DARK.chrome.stats.padding_y, DARK.chrome.stats.padding_x);
/// The room between the stats bar's items.
pub const STATS_SPACING: f32 = DARK.chrome.stats.spacing;
/// The room between the audio item's parts.
pub const STATS_AUDIO_GAP: f32 = DARK.chrome.stats.audio_gap;

/// The least room between a dialog and the window's edge.
pub const DIALOG_MARGIN: f32 = DARK.chrome.dialog.margin;
/// The room inside help's box.
pub const HELP_PADDING: f32 = DARK.chrome.dialog.help_padding;

/// The least room the patch name keeps in the toolbar; a longer name is
/// cut, with all of it in its hover text.
pub const TITLE_MIN: f32 = DARK.chrome.window.title_min;

/// The floor of the window's minimum size. The width the window keeps is
/// the larger of this and the toolbar's measured widest set
/// (`App::window`, visual-system.md, Toolbar).
pub const WINDOW_MIN: loom_ui_core::Size =
    loom_ui_core::Size::new(DARK.chrome.window.min_width, DARK.chrome.window.min_height);

/// The least width of the canvas beside the Panel pane.
pub const CANVAS_MIN: f32 = DARK.chrome.window.canvas_min;

/// The least zoom of the Panel pane: where the smallest text on a panel is
/// [`SMALL`] on screen.
pub const PANE_ZOOM_MIN: f32 = SMALL / DARK.canvas.text.label;

/// The least width of the Panel pane: its header in two lines.
pub const PANE_MIN: f32 = DARK.chrome.window.pane_min;

/// The room around the Panel pane's header and its text.
pub const PANE_PADDING: loom_ui::Padding = loom_ui::Padding::symmetric(SPACE_GAP, SPACE_ROW);

/// The fixed sizes of the window's dialogs and panels (`chrome.panels`).
pub const PANELS: loom_style::Panels = DARK.chrome.panels;

/// The app's hover text box: its padding and its widest.
pub const HINT: loom_style::Hint = DARK.chrome.hint;

/// The width of a rule between parts of the window.
pub const RULE: f32 = DARK.chrome.rule;

/// The width of the danger outline on a field whose text is refused: a
/// value field, the MIDI range pair, and the Tags field (panel-widgets.md,
/// Typing a value). Twice the field's border, so it reads without colour.
/// It is drawn in [`ERROR_TEXT`], 5.06:1 on the panel (#463).
pub const INVALID_BORDER: f32 = DARK.chrome.field.invalid;

/// The width of a text field's border: a mark, since it is the field's
/// only boundary (visual-system.md, Which lines are marks).
pub const FIELD_BORDER: f32 = DARK.chrome.field.border;

/// How far inside a text field's box its caret stays when its text slides.
pub const CARET_MARGIN: f32 = DARK.chrome.field.caret_margin;

/// The line height of the app's text, as a multiple of its size, for all
/// text `loom-ui` draws.
const LINE_HEIGHT: f32 = DARK.type_scale.line_height;

/// [`BODY`] text, for `loom-ui` elements.
pub const BODY_TEXT: loom_ui_core::TextStyle = loom_ui_core::TextStyle {
    size: BODY,
    line_height: LINE_HEIGHT,
    weight: loom_ui_core::Weight::Regular,
    tabular: false,
};

/// [`BODY`] text in bold, for `loom-ui` elements: a status bar item at its
/// alarm, which differs from a warning by more than colour.
pub const BODY_BOLD_TEXT: loom_ui_core::TextStyle = loom_ui_core::TextStyle {
    size: BODY,
    line_height: LINE_HEIGHT,
    weight: loom_ui_core::Weight::Bold,
    tabular: false,
};

/// [`SMALL`] text, for `loom-ui` elements: details and IDs.
pub const SMALL_TEXT: loom_ui_core::TextStyle = loom_ui_core::TextStyle {
    size: SMALL,
    line_height: LINE_HEIGHT,
    weight: loom_ui_core::Weight::Regular,
    tabular: false,
};

/// Help's widest box, in logical pixels.
pub const HELP_WIDTH: f32 = DARK.chrome.panels.help_width;

/// [`CONTROL`] text, for `loom-ui` elements.
pub const CONTROL_TEXT: loom_ui_core::TextStyle = loom_ui_core::TextStyle {
    size: CONTROL,
    line_height: LINE_HEIGHT,
    weight: loom_ui_core::Weight::Regular,
    tabular: false,
};

/// [`TITLE`] text, for `loom-ui` elements: a dialog's title.
pub const TITLE_TEXT: loom_ui_core::TextStyle = loom_ui_core::TextStyle {
    size: TITLE,
    line_height: LINE_HEIGHT,
    weight: loom_ui_core::Weight::Regular,
    tabular: false,
};

/// The wash over the window behind a dialog (visual-system.md, Overlays):
/// black at 40%.
pub const SCRIM: loom_ui_core::Color = DARK.chrome.scrim;

/// The corner radius of a dialog's box (visual-system.md, Overlays).
pub const OVERLAY_RADIUS: f32 = DARK.chrome.radius.overlay;

/// The width of the question's box, in logical pixels.
pub const QUESTION_WIDTH: f32 = DARK.chrome.panels.question_width;

/// The width of the licence chooser's box, in logical pixels.
pub const CHOOSER_WIDTH: f32 = DARK.chrome.panels.chooser_width;

/// The licence chooser's tallest box, in logical pixels.
/// A shorter window shrinks it, and its body scrolls.
pub const CHOOSER_HEIGHT: f32 = DARK.chrome.panels.chooser_height;

/// The room between the radios of a group: more than two focus rings
/// ([`focus_ring`], 4 each side), so no ring touches a neighbour's
/// (ui-layer.md, section 6, rule 9).
pub const RADIO_SPACING: f32 = DARK.chrome.radio.spacing;

/// The room between an inspector port list's headings and its groups, in
/// logical pixels.
pub const PORT_SPACING: f32 = DARK.chrome.space.tight;

/// The room between two ports' lines in the inspector's port list, in
/// logical pixels: about 18 px from one port to the next (#901).
pub const PORT_LINE_SPACING: f32 = DARK.chrome.space.small;

/// The room above a port group's heading after the first, in logical
/// pixels, so Inputs and Outputs read as two groups (#901).
pub const PORT_GROUP_GAP: f32 = DARK.chrome.space.row;

/// How far a part that belongs to a radio sits in from the radio's mark,
/// so it lines up with the radio's label: the mark's width, 14, and the
/// gap after it, 6 (`loom-ui`'s `Element::radio`).
pub const RADIO_INDENT: f32 = DARK.chrome.radio.indent;

/// The room inside a text field around its text.
pub const FIELD_PADDING: f32 = DARK.chrome.field.padding;

/// The corner radius of a menu's box (visual-system.md, Overlays,
/// `MENU_PANEL`).
pub const MENU_RADIUS: f32 = DARK.chrome.radius.menu;

/// The width of a menu's border (visual-system.md, Overlays,
/// `MENU_PANEL`).
pub const MENU_BORDER: f32 = DARK.chrome.rule;

/// The corner radius of a menu item (visual-system.md, Overlays,
/// `MENU_ITEM`).
pub const MENU_ITEM_RADIUS: f32 = DARK.chrome.radius.menu_item;

/// The corner radius of a browser's text field (visual-system.md,
/// Overlays, `BROWSER_FIELD`).
pub const FIELD_RADIUS: f32 = DARK.chrome.radius.browser_field;

/// A Your patches tag's outline width and corner radius (visual-system.md,
/// Overlays, `TAG`): the open-tab look while it filters.
pub const TAG_BORDER: f32 = DARK.chrome.rule;
/// See [`TAG_BORDER`].
pub const TAG_RADIUS: f32 = DARK.chrome.radius.tag;

/// The shadow under a menu (visual-system.md, Overlays): black at 35%,
/// 4 logical pixels down, with a 12 pixel blur.
pub const MENU_SHADOW: loom_ui::ShadowStyle = loom_ui::ShadowStyle {
    colour: DARK.chrome.menu_shadow.colour,
    offset: loom_ui_core::Vector {
        x: DARK.chrome.menu_shadow.offset_x,
        y: DARK.chrome.menu_shadow.offset_y,
    },
    blur: DARK.chrome.menu_shadow.blur,
};

/// [`HEADING`] text, for `loom-ui` elements: the patch name in the
/// toolbar.
pub const HEADING_TEXT: loom_ui_core::TextStyle = loom_ui_core::TextStyle {
    size: HEADING,
    line_height: LINE_HEIGHT,
    weight: loom_ui_core::Weight::Regular,
    tabular: false,
};

/// The fill of the window's panels: the toolbar, the right column, the
/// stats bar, menus, fields, and the module browser. `#22242A`. The canvas
/// has its own background (`surfaces.canvas`).
pub const PANEL_FILL: loom_ui_core::Color = DARK.chrome.panel_fill;

/// The body text colour on the panels, `#E6E8EE`. Not to be confused with
/// [`BODY_TEXT`], which is a size and a line height.
pub const TEXT: loom_ui_core::Color = DARK.chrome.text;

/// The accent colour, `#F5A623`: a chosen card's outline, a highlighted
/// row's outline, a link, and a switch that is on.
pub const ACCENT: loom_ui_core::Color = DARK.chrome.accent;

/// A raised fill on the panels, about `#393D48`: an open tab, a card, a
/// dialog's box, a hovered menu item, the highlighted row, hover text.
pub const RAISED: loom_ui_core::Color = DARK.chrome.raised;

/// The rules between parts of the window, `#686E80`: a mark, 3.05:1 on the
/// panel.
pub const EDGE: loom_ui_core::Color = DARK.chrome.edge;

/// A rule on a raised fill, a dialog's, `#83899C`: a mark, 3.11:1 on
/// [`RAISED`].
pub const RAISED_EDGE: loom_ui_core::Color = DARK.chrome.raised_edge;

/// The outline of the picked row in Your patches: a state mark (WCAG 2.2,
/// SC 1.4.11), in [`QUIET`], at 3:1 or more on the dialog and on the row.
pub const PICKED_BORDER: loom_ui_core::Color = QUIET;

/// A slider's track, about `#454A59`: quiet, since it only shows the
/// range, so the amber fill reads apart from it.
pub const SLIDER_TRACK: loom_ui_core::Color = DARK.chrome.slider_track;

/// A modulation card's fill: [`RAISED`] at the card's opacity, half.
pub const CARD_FILL: loom_ui_core::Color = DARK.card_fill();

/// A modulation card's border: [`EDGE`] at the card's opacity, half.
pub const CARD_BORDER: loom_ui_core::Color = DARK.card_border();

/// The fill behind selected text in a field, and behind an inspector row
/// lit as a drop target: a dark, muted amber, `#7A5520`, so [`TEXT`] on
/// it keeps 5.45:1 (WCAG 2.2, SC 1.4.3; #463).
pub const SELECTION: loom_ui_core::Color = DARK.chrome.text_selection;

/// The edge of a text field and of a select: their only boundary, so it
/// stands out at 3:1 or more against the fill around it (WCAG 2.2, SC
/// 1.4.11, which names a text field's boundary as the visual information
/// that identifies it; #463). The quiet colour: 7.12:1 on [`PANEL_FILL`].
pub const FIELD_EDGE: loom_ui_core::Color = QUIET;

/// Quiet text: details, IDs, and the title of a closed tab. It keeps the
/// 4.5:1 on the panels that WCAG asks for (a test checks it).
pub const QUIET: loom_ui_core::Color = DARK.chrome.quiet;
/// An unchecked switch's edge, and a choice's border on hover.
pub const CONTROL_EDGE: loom_ui_core::Color = QUIET;

/// How a check box looks (visual-system.md, Check boxes): off, a 1.5 px
/// edge in [`CONTROL_EDGE`]; on, filled in the canvas's control value colour,
/// with its mark in the canvas background, so a checked box reads as a set
/// value, as #856 made it for #463's contrast. The runtime's boxes read it
/// through `PanelStyle::check`; a test checks each pair for 3:1.
pub fn check_look() -> loom_ui::paint::CheckLook {
    loom_ui::paint::CheckLook {
        edge: CONTROL_EDGE,
        fill: DARK.roles.value,
        mark: DARK.surfaces.canvas,
        border: DARK.chrome.check.border,
        radius: DARK.chrome.check.radius,
        stroke: DARK.chrome.check.stroke,
    }
}

/// The colours of a switch: its track while on and while off, and its knob.
/// The off track and the knob on either track stand out at 3:1 or more
/// (WCAG 2.2, SC 1.4.11; #463).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SwitchLook {
    /// The track while it is on.
    pub on: loom_ui_core::Color,
    /// The track while it is off.
    pub off: loom_ui_core::Color,
    /// The knob.
    pub knob: loom_ui_core::Color,
}

/// The switches' look on a panel: the quiet colour for the off track, and a
/// dark knob, as a check box marks itself.
pub(crate) const SWITCH_LOOK: SwitchLook = SwitchLook {
    on: ACCENT,
    off: CONTROL_EDGE,
    knob: PANEL_FILL,
};

/// A check box's size and the room beside it, for `Element::checkbox`.
pub const CHECK_MARK: loom_ui::MarkSize = loom_ui::MarkSize {
    size: DARK.chrome.check.size,
    gap: DARK.chrome.check.gap,
};

/// A radio's mark size and the room beside it, for `Element::radio`.
pub const RADIO_MARK: loom_ui::MarkSize = loom_ui::MarkSize {
    size: DARK.chrome.radio.size,
    gap: DARK.chrome.radio.gap,
};

/// A radio mark's ring and dot, for `PanelStyle::radio`.
pub const RADIO_LOOK: loom_ui::paint::RadioLook = loom_ui::paint::RadioLook {
    ring: DARK.chrome.radio.ring,
    dot: DARK.chrome.radio.dot,
};

/// A slider's sizes, for `Slider::new` (ui-layer.md, section 5, rule 16).
pub const SLIDER: loom_ui::SliderLook = loom_ui::SliderLook {
    thumb: DARK.chrome.slider.thumb,
    target: DARK.chrome.slider.target,
    track: DARK.chrome.slider.track,
    ghost: DARK.chrome.slider.ghost,
    ghost_border: DARK.chrome.slider.ghost_border,
};

/// A warning's or an error's words on a raised fill or a tile, where
/// [`ERROR_TEXT`] is under 4.5:1: the warning red's text tint,
/// `roles.warning_text` (visual-system.md, The inspector).
pub const WARNING_TINT: loom_ui_core::Color = DARK.roles.warning_text;

/// Status bar text for a warning and for an error, which the word
/// `Warning:` or `Error:`, an error's bold, and from #944 a triangle tell
/// apart, never the colour alone (visual-system.md, Status messages).
pub const ERROR_TEXT: loom_ui_core::Color = DARK.chrome.error_text;

/// A button role's look in one state: its fill, or none, and its text
/// (visual-system.md, Role tokens).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoleState {
    /// The fill inside the button, or none.
    pub fill: Option<loom_ui_core::Color>,
    /// The colour of its label.
    pub text: loom_ui_core::Color,
}

/// A button role's look in each state: `loom-ui`'s buttons take them
/// through [`Role::looks`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoleTokens {
    /// Neither hovered nor pressed, and turned on.
    pub normal: RoleState,
    /// The pointer is over it.
    pub hovered: RoleState,
    /// A press on it is held.
    pub pressed: RoleState,
    /// Turned off.
    pub off: RoleState,
    /// The corners' radius: 2 for a filled role, 0 for plain.
    pub radius: f32,
}

/// True for the definition's clear fill, which means no fill at all.
const fn is_clear(colour: loom_ui_core::Color) -> bool {
    colour.a == loom_ui_core::Color::TRANSPARENT.a
}

/// A state's look from the definition. A clear fill in the definition is
/// a state with no fill.
const fn state(tokens: loom_style::ButtonState) -> RoleState {
    RoleState {
        fill: if is_clear(tokens.fill) { None } else { Some(tokens.fill) },
        text: tokens.text,
    }
}

/// A role's looks from the definition, with the corners' `radius`.
const fn role(tokens: loom_style::ButtonRole, radius: f32) -> RoleTokens {
    RoleTokens {
        normal: state(tokens.normal),
        hovered: state(tokens.hovered),
        pressed: state(tokens.pressed),
        off: state(tokens.off),
        radius,
    }
}

/// Primary: the one main action of a view, or a mode that is on. Orange.
pub const PRIMARY: RoleTokens = role(DARK.buttons.primary, DARK.chrome.radius.button);

/// Secondary: every other button, and the default. A lifted grey.
pub const SECONDARY: RoleTokens = role(DARK.buttons.secondary, DARK.chrome.radius.button);

/// Danger: Panic. Red.
pub const DANGER: RoleTokens = role(DARK.buttons.danger, DARK.chrome.radius.button);

/// Plain: small inline actions, the × that removes a row, and the
/// breadcrumb's entries. Text only, with a fill as feedback.
pub const PLAIN: RoleTokens = role(DARK.buttons.plain, DARK.chrome.radius.plain);

/// A button role (visual-system.md, Button roles).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The one main action of a view, or a mode that is on.
    Primary,
    /// Every other button.
    Secondary,
    /// Panic.
    Danger,
    /// Small inline actions.
    Plain,
}

impl Role {
    /// Its tokens.
    pub const fn tokens(self) -> RoleTokens {
        match self {
            Self::Primary => PRIMARY,
            Self::Secondary => SECONDARY,
            Self::Danger => DANGER,
            Self::Plain => PLAIN,
        }
    }

    /// Its looks for a `loom-ui` element, from the same tokens.
    pub fn looks(self) -> loom_ui::Looks {
        let tokens = self.tokens();
        let state = |state: RoleState| loom_ui::StateLook {
            background: state.fill,
            text: Some(state.text),
        };
        loom_ui::Looks {
            normal: state(tokens.normal),
            hovered: state(tokens.hovered),
            pressed: state(tokens.pressed),
            off: state(tokens.off),
        }
    }
}

/// The focus ring of a part the app's own UI layer draws (ui-layer.md,
/// section 6, rule 3): the canvas's focus colour, so focus looks the same
/// on a tile and in a panel, 2 logical pixels wide and 2 outside the part.
/// It stands out at 3:1 or more against every panel background
/// (WCAG 2.2, 1.4.11 and 2.4.13), which a test checks.
pub fn focus_ring() -> loom_ui::RingStyle {
    loom_ui::RingStyle {
        color: DARK.roles.focus,
        width: DARK.chrome.focus.width,
        offset: DARK.chrome.focus.gap,
    }
}

/// The width of a scroll container's thumb (ui-layer.md, section 5,
/// rule 12).
pub const SCROLLBAR_WIDTH: f32 = DARK.chrome.scroll.width;

/// The room between a scroll container's thumb and its edges.
pub const SCROLLBAR_INSET: f32 = DARK.chrome.scroll.inset;

/// The radius of a scroll container's thumb: half its width, so its ends
/// are round.
pub const SCROLLBAR_RADIUS: f32 = DARK.chrome.scroll.radius;

/// The colour of a scroll container's thumb: the quiet text colour, which
/// stands out at 3:1 or more against the panel it runs over, as no track is
/// drawn (WCAG 2.2, 1.4.11). A test checks it.
pub const SCROLLBAR_THUMB: loom_ui_core::Color = QUIET;

/// The room a scroll container keeps at its right for its bar, scrolling
/// or not, in logical pixels: the bar and the inset on either side of it
/// (ui-layer.md, section 5, rule 12). A container cuts its content's right
/// padding by this, so its margins match (Brylie's decision, 2026-11-27).
pub fn scroll_gutter() -> f32 {
    DARK.scroll_gutter()
}

/// The padding for content inside a scroll container: `vertical` above
/// and below, `horizontal` on the left, and on the right `horizontal` less
/// the gutter the container keeps, so the content's margins match whether
/// it scrolls or not (Brylie's decision, 2026-11-27).
pub fn scroll_padding(vertical: f32, horizontal: f32) -> loom_ui::Padding {
    loom_ui::Padding {
        top: vertical,
        right: DARK.scroll_right(horizontal),
        bottom: vertical,
        left: horizontal,
    }
}

/// How a scroll container of the app's own UI layer looks and moves: the
/// scrollbar tokens, the focus ring's reach kept as room around the
/// content, and one line of body text for its keys and the wheel.
pub fn scroll() -> loom_ui::ScrollStyle {
    let ring = focus_ring();
    loom_ui::ScrollStyle {
        width: SCROLLBAR_WIDTH,
        inset: SCROLLBAR_INSET,
        radius: SCROLLBAR_RADIUS,
        thumb: SCROLLBAR_THUMB,
        ring: ring.offset + ring.width,
        line: BODY_TEXT.size * BODY_TEXT.line_height,
        min_thumb: DARK.chrome.scroll.min_thumb,
        spare: DARK.chrome.scroll.spare,
    }
}

/// The radius of a right-column tab's corners, and of an Outline row's
/// (`tabs.rs`, `outline/panel.rs`). The open tab has a fill and a border;
/// the others are plain dim text. Shape as well as colour tells them apart
/// (NFR-UX-03).
pub const TAB_RADIUS: f32 = DARK.chrome.radius.tab;

/// The width of the open right-column tab's border.
pub const TAB_BORDER: f32 = DARK.chrome.rule;

/// The radius of a modulation card's corners, in the inspector and the
/// matrix.
pub const CARD_RADIUS: f32 = DARK.chrome.radius.card;

/// The radius of an inspector row's corners while a dragged output over it
/// lights it.
pub const DROP_ROW_RADIUS: f32 = DARK.chrome.radius.row;

/// How a dialog over the canvas looks: help and Your patches. The
/// [`RAISED`] fill with a corner of 2, a token so `loom-ui`'s panels take
/// it (plan 3.2, rows 5b and 6).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DialogLook {
    /// The panel's fill.
    pub fill: loom_ui_core::Color,
    /// Its text.
    pub text: loom_ui_core::Color,
    /// The radius of its corners.
    pub radius: f32,
}

/// The dialog look: help, Your patches, Preferences, the licence chooser,
/// and the inspector's chips read it.
pub const DIALOG: DialogLook = DialogLook {
    fill: RAISED,
    text: TEXT,
    radius: DARK.chrome.radius.overlay,
};

/// How a text field `loom-ui` draws looks: a box in the window's base
/// colour with a border in its strong colour and a corner of 2
/// (visual-system.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldLook {
    /// The box's fill.
    pub fill: loom_ui_core::Color,
    /// Its border, [`FIELD_BORDER`] wide.
    pub border: loom_ui_core::Color,
    /// The radius of its corners.
    pub radius: f32,
}

/// The text field look: the inspector's, the matrix's, and the licence
/// chooser's fields read it.
pub const FIELD: FieldLook = FieldLook {
    fill: PANEL_FILL,
    border: FIELD_EDGE,
    radius: DARK.chrome.radius.field,
};

/// Help's backdrop: darker than the question's and Your patches'
/// ([`SCRIM`]), as today, since help covers the whole canvas to be read.
pub const HELP_SCRIM: loom_ui_core::Color = DARK.chrome.help_scrim;

/// How a link in help's text looks: the accent colour, as help
/// shows links today, and an underline, since the colour alone is too
/// close to the body text to tell a link apart (WCAG 2.2, 1.4.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkLook {
    /// The colour of its words and its line.
    pub colour: loom_ui_core::Color,
    /// It is underlined. Required while the colour is under 3:1 against
    /// the body text (WCAG 2.2, 1.4.1, technique G183), which a test checks.
    pub underline: bool,
}

/// The link look: help's links read it.
pub const LINK: LinkLook = LinkLook {
    colour: ACCENT,
    underline: true,
};

/// How the module browser's floating panel looks: the [`PANEL_FILL`], a
/// 1 px outline in [`QUIET`], and a corner of 6. The fill is close to the
/// canvas's and the panel has no shadow, so the outline is its only edge:
/// it stands out at 3:1 or more on the canvas, a tile, and its own fill, as
/// a menu's does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatingLook {
    /// The panel's fill.
    pub fill: loom_ui_core::Color,
    /// Its text.
    pub text: loom_ui_core::Color,
    /// Its outline's colour.
    pub border: loom_ui_core::Color,
    /// Its outline's width.
    pub border_width: f32,
    /// The radius of its corners.
    pub radius: f32,
}

/// The floating panel look: the module browser reads it, and so does a
/// select's open list ([`select`]).
pub const FLOATING_PANEL: FloatingLook = FloatingLook {
    fill: PANEL_FILL,
    text: TEXT,
    border: QUIET,
    border_width: DARK.chrome.rule,
    radius: DARK.chrome.radius.menu,
};

/// How a browser's highlighted row looks: a lifted grey with a 1 px
/// outline in the primary colour and a corner of 4, as today, so its
/// quieter text stays readable on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowLook {
    /// The row's fill.
    pub fill: loom_ui_core::Color,
    /// Its outline's colour.
    pub border: loom_ui_core::Color,
    /// Its outline's width.
    pub border_width: f32,
    /// The radius of its corners.
    pub radius: f32,
}

/// The highlighted row look: the module browser's and Your patches' rows
/// read it, and a select's highlighted option takes its fill.
pub const HIGHLIGHTED_ROW: RowLook = RowLook {
    fill: RAISED,
    border: ACCENT,
    border_width: DARK.chrome.rule,
    radius: DARK.chrome.radius.row,
};

/// How a select of the runtime's looks, and its open list (ui-layer.md,
/// section 5, rule 18): the box in [`RAISED`] with a 1 px outline in
/// [`FIELD_EDGE`]; the list in
/// the floating panel's look with the menu's shadow, and the highlighted
/// option in the highlighted row's fill. The mark is the text colour, so it
/// keeps 3:1 against the box (WCAG 2.2, SC 1.4.11).
pub fn select() -> loom_ui::SelectStyle {
    loom_ui::SelectStyle {
        text: CONTROL_TEXT,
        colour: TEXT,
        // A raised fill, so a select reads apart from a text field, which
        // is an outline on the panel (#901).
        background: RAISED,
        border: FIELD_EDGE,
        border_width: DARK.chrome.select.border,
        radius: DARK.chrome.radius.field,
        padding_x: DARK.chrome.select.padding_x,
        padding_y: DARK.chrome.select.padding_y,
        mark: TEXT,
        list_background: FLOATING_PANEL.fill,
        list_border: FLOATING_PANEL.border,
        highlight: HIGHLIGHTED_ROW.fill,
        shadow: Some(MENU_SHADOW),
        scroll: scroll(),
        mark_size: DARK.chrome.select.mark,
        mark_gap: DARK.chrome.select.mark_gap,
        row_padding_x: DARK.chrome.select.row_padding_x,
        row_padding_y: DARK.chrome.select.row_padding_y,
    }
}

/// An icon on a row, 12 px: a module browser row's, help's family line,
/// and the warning and error triangles (`icons.row`).
pub const ICON_ROW: f32 = DARK.icons.row;
/// A family icon in a header, 16 px: a tile's and the inspector's title
/// (`icons.header`).
pub const ICON_HEADER: f32 = DARK.icons.header;
/// The family icons' one colour (`icons.colour`).
pub const ICON_COLOUR: loom_ui_core::Color = DARK.icons.colour;

/// The icon named `name` (`icons.<name>`) as an icon element's look, in
/// `colour`, with the icons' stroke. `None` for a name with no drawing.
pub fn icon_look(name: &str, colour: loom_ui_core::Color) -> Option<loom_ui::IconLook> {
    let (stroke, fill) = DARK.icon(name)?;
    Some(loom_ui::IconLook {
        icon: loom_ui::paint::VectorIcon { stroke, fill },
        grid: loom_style::Icons::GRID,
        stroke: DARK.icons.stroke,
        colour,
    })
}

#[cfg(test)]
mod tests;
