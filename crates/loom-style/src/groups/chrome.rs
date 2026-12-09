//! The window's palette (visual-system.md, Palette tokens and Overlays), the
//! focus ring, and the chrome's metrics: bar heights, the right column, the
//! window's minimum size, the spacing scale, radii, rules, and the sizes of
//! the widgets `loom-ui` draws, which the app hands it in its looks.

crate::group! {
    /// The window's colours, and the focus ring that the canvas reads too.
    pub struct Chrome {
        /// The fill of the window's panels.
        panel_fill: Colour,
        /// Body text on the panels.
        text: Colour,
        /// Quiet text: details, IDs, a closed tab's title, a field's edge.
        quiet: Colour,
        /// Links, a highlighted row's outline, a switch that is on.
        accent: Colour,
        /// A raised fill: open tabs, cards, dialogs, hover text.
        raised: Colour,
        /// The rules between parts of the window, on the panel: a mark, at
        /// least 3:1 on the panel and on the canvas beside it.
        edge: Colour,
        /// A rule on a raised fill, such as a dialog's: a mark, at least
        /// 3:1 on the raised fill.
        raised_edge: Colour,
        /// A slider's track: it only shows the range, so it is quiet, at
        /// 1.76:1 on the panel, and the amber fill and thumb carry the
        /// value at 3:1 or more against it (Brylie, 2026-11-27).
        slider_track: Colour,
        /// A warning's and an error's text in the status bar, which their
        /// words and weights tell apart, and a refused field's outline.
        error_text: Colour,
        /// The wash over the window behind a dialog.
        scrim: Colour,
        /// Help's darker backdrop.
        help_scrim: Colour,
        /// The fill behind selected text, and behind an inspector row lit as
        /// a drop target.
        text_selection: Colour,
        /// The opacity of a modulation card's fill and border.
        card_alpha: Ratio,
        /// The shadow under a menu.
        menu_shadow: (Shadow),
        /// The focus ring, on the panels and on the canvas.
        focus: (Focus),
        /// The heights of the window's bars.
        bars: (Bars),
        /// The width of the right column: the inspector, matrix, and
        /// outline.
        right_column: Size,
        /// The window's minimum size, at which the whole toolbar fits.
        window: (Window),
        /// The spacing scale: the room between parts and inside them.
        space: (Space),
        /// The corner radii.
        radius: (Radii),
        /// The width of a rule between parts of the window, a menu's or a
        /// floating panel's border, a tab's and a tag's outline.
        rule: Rule,
        /// A button's padding and the room between buttons.
        button: (Button),
        /// A text field's metrics.
        field: (Field),
        /// A check box's metrics.
        check: (Check),
        /// A radio's metrics.
        radio: (Radio),
        /// A slider's sizes.
        slider: (Slider),
        /// A scroll container's bar.
        scroll: (Scroll),
        /// A select's box and its open list.
        select: (Select),
        /// The app's hover text box.
        hint: (Hint),
        /// The fixed sizes of the window's dialogs and panels.
        panels: (Panels),
        /// The toolbar's room.
        toolbar: (Toolbar),
        /// The stats bar's room.
        stats: (Stats),
        /// A dialog's room.
        dialog: (Dialog),
    }
}

crate::group! {
    /// The toolbar's room (visual-system.md, Toolbar).
    pub struct Toolbar {
        /// Above and below its row.
        padding_y: Spacing,
        /// At its ends.
        padding_x: Spacing,
        /// Between its groups of buttons: wider than inside a group.
        group_gap: Spacing,
    }
}

crate::group! {
    /// The stats bar's room (visual-system.md, Status bar).
    pub struct Stats {
        /// Above and below its row.
        padding_y: Spacing,
        /// At its ends.
        padding_x: Spacing,
        /// Between its items.
        spacing: Spacing,
        /// Between the audio item's parts.
        audio_gap: Spacing,
    }
}

crate::group! {
    /// A dialog's room.
    pub struct Dialog {
        /// The least room between a dialog and the window's edge.
        margin: Spacing,
        /// Inside help's box.
        help_padding: Spacing,
    }
}

crate::group! {
    /// The fixed sizes of the window's dialogs and panels, in logical
    /// pixels. A shorter or narrower window shrinks a dialog that does not
    /// fit, and its body scrolls.
    pub struct Panels {
        /// Help's widest box.
        help_width: Size,
        /// The question's box.
        question_width: Size,
        /// The licence chooser's box.
        chooser_width: Size,
        /// The licence chooser's tallest box.
        chooser_height: Size,
        /// Preferences' box.
        settings_width: Size,
        /// Preferences' tallest box.
        settings_height: Size,
        /// Preferences' labels' column.
        settings_label: Size,
        /// Your patches' box.
        patches_width: Size,
        /// Your patches' Author field.
        patches_author: Size,
        /// One row of Your patches' list: its name and the line under it.
        patches_row: Size,
        /// The module browser's box.
        browser_width: Size,
        /// One row of the module browser's list.
        browser_row: Size,
        /// A heading line over a group of the module browser's rows.
        browser_heading: Size,
        /// The module browser's search field.
        browser_input: Size,
        /// The room for the highlighted module's description.
        browser_description: Size,
        /// The module browser's row menu.
        browser_menu: Size,
        /// The Recent list.
        recent_width: Size,
        /// A tile's menu.
        tile_menu_width: Size,
        /// The room for the note at a menu's foot: two lines and their
        /// padding.
        menu_note: Size,
        /// The cable picker.
        cable_menu_width: Size,
        /// The cable picker's tallest box.
        cable_menu_height: Size,
        /// The probe menu.
        probe_menu_width: Size,
        /// One item of the probe menu.
        menu_item: Size,
        /// How far, in canvas grid cells, the probe menu opens from the
        /// port's tile.
        probe_gap_cells: Ratio,
        /// How far, in canvas grid cells, a second probe menu steps from the
        /// first.
        probe_step_cells: Ratio,
        /// The inspector's typed value field.
        value_field: Size,
        /// The inspector's MIDI range fields.
        range_field: Size,
        /// The inspector's MIDI encoding select.
        midi_select: Size,
        /// The inspector's MIDI range mode select.
        range_select: Size,
        /// A modulation card's depth text in the inspector.
        depth_text: Size,
        /// A modulation card's depth text in the matrix.
        matrix_depth_text: Size,
    }
}

crate::group! {
    /// The heights of the window's bars, rules included. Whole pixels,
    /// since the runtime's layout rounds to them.
    pub struct Bars {
        /// The toolbar.
        toolbar: Size,
        /// The breadcrumb inside a sub-patch; at the top level it takes no
        /// height.
        breadcrumb: Size,
        /// The stats bar.
        stats: Size,
        /// The right column's row of tabs.
        right_tabs: Size,
    }
}

crate::group! {
    /// The window's minimum size (visual-system.md, Toolbar).
    pub struct Window {
        /// The floor of the window's least width. The app measures the
        /// toolbar's widest set of buttons, inside a sub-patch, beside the
        /// title at its least, and takes the larger: system fonts differ.
        min_width: Size,
        /// The lowest the window gets: the toolbar, the breadcrumb, the
        /// stats bar, and some canvas.
        min_height: Size,
        /// The least room the patch name keeps in the toolbar; a longer
        /// name is cut.
        title_min: Size,
        /// The least width of the canvas beside the Panel pane.
        canvas_min: Size,
        /// The least width of the Panel pane.
        pane_min: Size,
    }
}

crate::group! {
    /// The spacing scale: each step is room between parts or inside one.
    pub struct Space {
        /// One pixel: the room between rows of buttons that touch.
        hair: Spacing,
        /// Between lines of one item.
        tight: Spacing,
        /// Between parts of one row or one group.
        small: Spacing,
        /// The usual room between items.
        gap: Spacing,
        /// Between groups in a column, and a row's side padding.
        row: Spacing,
        /// Between sections of a panel, and a panel's own padding.
        group: Spacing,
        /// Inside a dialog.
        section: Spacing,
    }
}

crate::group! {
    /// The corner radii of the window's parts.
    pub struct Radii {
        /// A dialog's box, and the app's hover text.
        overlay: Radius,
        /// A filled button role.
        button: Radius,
        /// A plain button: none.
        plain: Radius,
        /// A menu's box, and a floating panel's.
        menu: Radius,
        /// A menu item.
        menu_item: Radius,
        /// A text field and a select.
        field: Radius,
        /// A browser's search or Author field.
        browser_field: Radius,
        /// A Your patches tag.
        tag: Radius,
        /// A right-column tab and an Outline row.
        tab: Radius,
        /// A modulation card.
        card: Radius,
        /// An inspector row lit as a drop target, and a highlighted row.
        row: Radius,
    }
}

crate::group! {
    /// A button's metrics.
    pub struct Button {
        /// The room above and below its label.
        padding_y: Spacing,
        /// The room at the sides of its label.
        padding_x: Spacing,
        /// The room between buttons side by side: at least the focus ring's
        /// reach plus a margin, so a ring never covers a neighbour.
        spacing: Spacing,
    }
}

crate::group! {
    /// A text field's metrics.
    pub struct Field {
        /// Its border: a mark, since it is the field's only boundary.
        border: Stroke,
        /// The outline of a field whose text is refused: twice the border,
        /// so it reads without colour.
        invalid: Stroke,
        /// The room inside it around its text.
        padding: Spacing,
        /// How far inside its box its caret stays when its text slides.
        caret_margin: Spacing,
    }
}

crate::group! {
    /// A check box's metrics (ui-layer.md, section 5, rule 17).
    pub struct Check {
        /// The box's size.
        size: Size,
        /// The room between the box and its label.
        gap: Spacing,
        /// An off box's edge: a mark.
        border: Stroke,
        /// The box's corner radius.
        radius: Radius,
        /// The check mark's stroke.
        stroke: Stroke,
    }
}

crate::group! {
    /// A radio's metrics.
    pub struct Radio {
        /// The round mark's size.
        size: Size,
        /// The room between the mark and its label.
        gap: Spacing,
        /// The mark's ring: a mark.
        ring: Stroke,
        /// The dot inside a chosen radio's mark.
        dot: Size,
        /// The room between the radios of a group: more than two focus
        /// rings, so no ring touches a neighbour's.
        spacing: Spacing,
        /// How far a part that belongs to a radio sits in from its mark, so
        /// it lines up with the radio's label: the mark and the gap.
        indent: Spacing,
    }
}

crate::group! {
    /// A slider's sizes (ui-layer.md, section 5, rule 16).
    pub struct Slider {
        /// The round thumb.
        thumb: Size,
        /// The element's height: its pointer target, at least 24 px.
        target: Size,
        /// The track's thickness.
        track: Size,
        /// The ghost mark where a value is heading.
        ghost: Size,
        /// The ghost mark's ring.
        ghost_border: Stroke,
    }
}

crate::group! {
    /// A scroll container's bar (ui-layer.md, section 5, rule 12).
    pub struct Scroll {
        /// The thumb's width.
        width: Size,
        /// The room between the thumb and the container's edges.
        inset: Spacing,
        /// The thumb's corner radius: half its width.
        radius: Radius,
        /// The shortest the thumb gets, so a pointer can grab it.
        min_thumb: Size,
        /// The room past the focus ring that a focus move leaves in view.
        spare: Spacing,
    }
}

crate::group! {
    /// A select's box and its open list (ui-layer.md, section 5, rule 18).
    pub struct Select {
        /// The box's and the list's border.
        border: Rule,
        /// The room at the sides of the box's label.
        padding_x: Spacing,
        /// The room above and below the box's label.
        padding_y: Spacing,
        /// The mark that says it opens, and the chosen option's tick.
        mark: Size,
        /// The room between a label and its mark.
        mark_gap: Spacing,
        /// The room at the sides of an option's row.
        row_padding_x: Spacing,
        /// The room above and below an option's label.
        row_padding_y: Spacing,
    }
}

crate::group! {
    /// The app's hover text box.
    pub struct Hint {
        /// The room inside it around its text.
        padding: Spacing,
        /// The widest it gets before its text wraps.
        max_width: Size,
        /// The least room between it and each edge of the window.
        margin: Spacing,
    }
}

crate::group! {
    /// A drop shadow.
    pub struct Shadow {
        /// Its colour.
        colour: Colour,
        /// How far it falls right.
        offset_x: Size,
        /// How far it falls down.
        offset_y: Size,
        /// Its blur.
        blur: Size,
    }
}

crate::group! {
    /// The focus ring's metrics (ui-layer.md, section 6).
    pub struct Focus {
        /// The ring's width.
        width: Stroke,
        /// The room between the ring and what it marks.
        gap: Spacing,
    }
}
