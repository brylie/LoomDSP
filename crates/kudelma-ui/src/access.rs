//! What an element is to a screen reader (ui-layer.md, section 7).
//!
//! An element that a screen reader should meet carries an [`Access`]: its
//! role, its name, its value, and what a screen reader can do with it. It
//! is the element's own data, so the node a screen reader reads and the box
//! the layout places come from one element (section 7, rule 1).
//!
//! [`Access`] is our own type, not AccessKit's node: rule 2 (a role that
//! can be operated, a non-empty name, a value) is checked against it, and
//! AccessKit's breaking releases reach only the one method that makes its
//! node. The Focus action is never set here: every focus stop offers it,
//! and nothing else does (section 7, rule 22).

use accesskit::{Action as KitAction, Node, Role as KitRole, Toggled};
use kudelma_ui_core::UiId;
use std::fmt;

/// What an element is, as the table in section 7 names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// A button.
    Button,
    /// A switch that is on or off.
    Switch,
    /// A check box.
    CheckBox,
    /// A slider: a knob, a fader, or a number.
    Slider,
    /// A spin button: a number stepped by one with − and + buttons, or the
    /// keys (the WAI-ARIA spinbutton pattern).
    SpinButton,
    /// A select, which shows its chosen option.
    ComboBox,
    /// A text field.
    TextInput,
    /// Text that shows something, with no label of its own (rule 17).
    Label,
    /// A named group of parts, such as a panel.
    Group,
    /// A named part of the window that a screen reader can list and jump
    /// to (the WAI-ARIA region landmark).
    Region,
    /// A dialog.
    Dialog,
    /// A dialog that holds the window until it is answered.
    AlertDialog,
    /// A menu.
    Menu,
    /// One item of a menu.
    MenuItem,
    /// One item of a group in a menu, one of which is chosen.
    MenuItemRadio,
    /// One item of a menu that is on or off by itself, such as a view
    /// that is shown or hidden (the WAI-ARIA `menuitemcheckbox`).
    MenuItemCheckBox,
    /// A list.
    List,
    /// One item of a list.
    ListItem,
    /// A list that one row of is picked from.
    ListBox,
    /// One row of a list box.
    ListBoxOption,
    /// A row of buttons that is one Tab stop, with Left and Right moving
    /// among them (the WAI-ARIA toolbar pattern), such as Your patches'
    /// tags. It lies across the window, so its node says it is horizontal.
    Toolbar,
    /// A row of tabs.
    TabList,
    /// One tab.
    Tab,
    /// A message meant to be announced: a screen reader says it politely
    /// when it appears or its words change, after what it is saying. With
    /// no name, its words are its text. With a name, its words are the
    /// name, and its text can move with nothing said (section 7, rule 33).
    Status,
    /// A drawing, named, with its state in words in the description.
    Image,
    /// A meter.
    Meter,
    /// A link.
    Link,
    /// A tree the app drives (rule 12).
    Tree,
    /// One row of a tree.
    TreeItem,
    /// A scroll container (rule 28): its offset and its scroll actions come
    /// from the container, not from its [`Access`].
    ScrollView,
    /// The panel a tab shows, named by its tab, which says it controls it
    /// (the WAI-ARIA Tabs pattern).
    TabPanel,
}

impl Role {
    /// True for an item of a menu: a button in a list.
    pub(crate) fn is_menu_item(self) -> bool {
        matches!(self, Self::MenuItem | Self::MenuItemRadio | Self::MenuItemCheckBox)
    }

    /// True for a role a user acts on, which must offer an action (rule 2).
    pub fn is_operable(self) -> bool {
        matches!(
            self,
            Self::Button
                | Self::Switch
                | Self::CheckBox
                | Self::Slider
                | Self::SpinButton
                | Self::ComboBox
                | Self::TextInput
                | Self::MenuItem
                | Self::MenuItemRadio
                | Self::MenuItemCheckBox
                | Self::ListBoxOption
                | Self::Tab
                | Self::Link
                | Self::TreeItem
        )
    }

    /// AccessKit's role for it.
    fn kit(self) -> KitRole {
        match self {
            Self::Button => KitRole::Button,
            Self::Switch => KitRole::Switch,
            Self::CheckBox => KitRole::CheckBox,
            Self::Slider => KitRole::Slider,
            Self::SpinButton => KitRole::SpinButton,
            Self::ComboBox => KitRole::ComboBox,
            Self::TextInput => KitRole::TextInput,
            Self::Label => KitRole::Label,
            Self::Group => KitRole::Group,
            Self::Region => KitRole::Region,
            Self::Dialog => KitRole::Dialog,
            Self::AlertDialog => KitRole::AlertDialog,
            Self::Menu => KitRole::Menu,
            Self::MenuItem => KitRole::MenuItem,
            Self::MenuItemRadio => KitRole::MenuItemRadio,
            Self::MenuItemCheckBox => KitRole::MenuItemCheckBox,
            Self::List => KitRole::List,
            Self::ListItem => KitRole::ListItem,
            Self::ListBox => KitRole::ListBox,
            Self::ListBoxOption => KitRole::ListBoxOption,
            Self::Toolbar => KitRole::Toolbar,
            Self::TabList => KitRole::TabList,
            Self::Tab => KitRole::Tab,
            Self::Status => KitRole::Status,
            Self::Image => KitRole::Image,
            Self::Meter => KitRole::Meter,
            Self::Link => KitRole::Link,
            Self::Tree => KitRole::Tree,
            Self::TreeItem => KitRole::TreeItem,
            Self::ScrollView => KitRole::ScrollView,
            Self::TabPanel => KitRole::TabPanel,
        }
    }
}

/// An element's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A number in its range, as a slider or a meter has (rules 4, 14, and
    /// 21). The text with its unit goes in the description.
    Number {
        /// The number.
        value: f64,
        /// The lowest it can be.
        min: f64,
        /// The highest it can be.
        max: f64,
        /// One step, only where equal steps of the control are equal steps
        /// of the value (rule 14).
        step: Option<f64>,
    },
    /// Text, in the words the screen shows.
    Text(String),
    /// On or off, or checked or not.
    On(bool),
}

/// What a screen reader can ask an element to do, besides focusing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    /// Press it.
    Click,
    /// Move it one step up.
    Increment,
    /// Move it one step down.
    Decrement,
    /// Set its value.
    SetValue,
    /// Open its menu.
    ShowContextMenu,
    /// Open its list, as a closed select's.
    Expand,
    /// Close its list, as an open select's.
    Collapse,
    /// Move a text field's caret or selection (rule 10).
    SetTextSelection,
    /// Replace a text field's selection with text (rule 10).
    ReplaceSelectedText,
    /// Scroll what it shows back by a page, as a step grid's scrollbar
    /// does: toward the first steps.
    ScrollLeft,
    /// Scroll what it shows on by a page: toward the last steps.
    ScrollRight,
}

impl Action {
    /// Our action for AccessKit's `action`, or `None` for one that is not
    /// an element's own to carry out, as Focus or a scroll into view. The
    /// sideways scrolls are an element's that offers them, as a step
    /// grid's scrollbar does, and its unit is not read: one is a page,
    /// since Increment and Decrement move one step. The text edits
    /// are the runtime's on its own fields (`field_action`), which hears
    /// them first, and a custom element's on a text field it gives.
    pub(crate) fn from_kit(action: KitAction) -> Option<Self> {
        Some(match action {
            KitAction::Click => Self::Click,
            KitAction::Increment => Self::Increment,
            KitAction::Decrement => Self::Decrement,
            KitAction::SetValue => Self::SetValue,
            KitAction::ShowContextMenu => Self::ShowContextMenu,
            KitAction::Expand => Self::Expand,
            KitAction::Collapse => Self::Collapse,
            KitAction::SetTextSelection => Self::SetTextSelection,
            KitAction::ReplaceSelectedText => Self::ReplaceSelectedText,
            KitAction::ScrollLeft => Self::ScrollLeft,
            KitAction::ScrollRight => Self::ScrollRight,
            _ => return None,
        })
    }

    /// AccessKit's action for it.
    fn kit(self) -> KitAction {
        match self {
            Self::Click => KitAction::Click,
            Self::Increment => KitAction::Increment,
            Self::Decrement => KitAction::Decrement,
            Self::SetValue => KitAction::SetValue,
            Self::ShowContextMenu => KitAction::ShowContextMenu,
            Self::Expand => KitAction::Expand,
            Self::Collapse => KitAction::Collapse,
            Self::SetTextSelection => KitAction::SetTextSelection,
            Self::ReplaceSelectedText => KitAction::ReplaceSelectedText,
            Self::ScrollLeft => KitAction::ScrollLeft,
            Self::ScrollRight => KitAction::ScrollRight,
        }
    }
}

/// A state an element can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct States {
    /// It is turned off and does nothing.
    pub disabled: bool,
    /// It is the chosen one of a set: an open tab, a highlighted row.
    pub selected: bool,
    /// It is open, where it can be opened. `None` where it cannot.
    pub expanded: Option<bool>,
    /// It holds the window: nothing outside it can be reached.
    pub modal: bool,
    /// It is the current item of a set that shows where the user is, as
    /// the open level's entry in a breadcrumb: reported as the current
    /// page (`aria_current`), as the WAI-ARIA breadcrumb pattern does.
    pub current: bool,
    /// Its text was refused (`aria-invalid`). Its description says why.
    pub invalid: bool,
    /// It shows a value that cannot be changed here (`aria-readonly`), as a
    /// read-only text input: a step grid's chord cell. A read-only element
    /// needs no action to be operable (rule 2).
    pub read_only: bool,
}

/// What an element is to a screen reader.
#[derive(Debug, Clone, PartialEq)]
pub struct Access {
    role: Role,
    name: String,
    description: Option<String>,
    value: Option<Value>,
    states: States,
    actions: Vec<Action>,
    /// The element the keys act on while this one keeps the focus, as a
    /// search field's highlighted row (rule 27).
    active: Option<UiId>,
    /// The element it controls, as an open select its list (rule 13).
    controls: Vec<UiId>,
    /// Where it is in its set, from 0, as a list box option.
    position: Option<usize>,
    /// How many items it holds, as a list box.
    size: Option<usize>,
    /// How deep it sits in a tree, counted from 0 for a top row.
    level: Option<usize>,
    /// It shows a live value, as a meter or a light (section 3, rule 7).
    live: bool,
    /// The message its words say, as a status.
    message: Option<u64>,
    /// A click opens a menu.
    opens_menu: bool,
    /// Several of its items can be selected at once.
    many: bool,
    /// Words a screen reader hears after a live text's value, and the
    /// screen does not show ([`Access::value_suffix`]).
    suffix: Option<String>,
}

/// A way an [`Access`] breaks section 7, rule 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// It has no key, so it has no UI ID, which focus and a node need.
    NoKey,
    /// It is a focus stop with no [`Access`]: a user reaches it with Tab,
    /// and a screen reader would have no node to put the focus on.
    StopWithoutAccess,
    /// It is a slot with an [`Access`]. A slot holds another panel, whose
    /// own elements say what they are; give the panel's root the
    /// [`Access`] instead.
    SlotWithAccess,
    /// It has no name, where its role needs one.
    NoName,
    /// It has no value, or the wrong kind, where its role needs one: a
    /// number for a slider or a meter, on or off for a switch, a check box,
    /// or a radio item of a menu, and text for a label or a status.
    NoValue,
    /// It is something a user acts on, and offers no action.
    NotOperable,
    /// It is a scroll container that takes its keys from a stop
    /// ([`Element::keys_from`](crate::Element::keys_from)) that is no focus
    /// stop of its panel (ui-layer.md, section 5, rule 12).
    KeysFromNoStop,
    /// It is a custom element that gives nodes for its parts and has no
    /// [`Access`] of its own, so its parts have no named node to sit in
    /// (ui-layer.md, section 9, rule 2).
    PartsWithoutAccess,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoKey => "it has no key, so it has no UI ID",
            Self::StopWithoutAccess => "it is a focus stop with no Access, so it has no node",
            Self::SlotWithAccess => "it is a slot with an Access; give the slot's panel the Access",
            Self::NoName => "it has no name",
            Self::NoValue => "it has no value of the kind its role needs",
            Self::NotOperable => "a user acts on it, and it offers no action",
            Self::KeysFromNoStop => "it takes its keys from an element that is no focus stop of its panel",
            Self::PartsWithoutAccess => "it is a custom element with parts and no Access of its own",
        })
    }
}

impl Access {
    /// An element with `role`, named `name` in the words the screen shows.
    pub fn new(role: Role, name: impl Into<String>) -> Self {
        Self {
            role,
            name: name.into(),
            description: None,
            value: None,
            states: States::default(),
            actions: Vec::new(),
            active: None,
            controls: Vec::new(),
            position: None,
            size: None,
            level: None,
            live: false,
            message: None,
            opens_menu: false,
            many: false,
            suffix: None,
        }
    }

    /// A label that reads `text`: its name and the text shown, as
    /// "Cents: 12.5 cents" (rule 17). A label has no name of its own.
    pub fn label(text: impl Into<String>) -> Self {
        Self::new(Role::Label, "").value(Value::Text(text.into()))
    }

    /// Its description: the hover text, or a slider's value with its unit.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The element with `note` after its description as a sentence of its
    /// own, or as its description when it has none.
    pub fn note(mut self, note: &str) -> Self {
        self.description = Some(match self.description.take() {
            Some(text) if !text.trim().is_empty() => {
                let text = text.trim_end();
                let stop = if text.ends_with(['.', '!', '?']) { "" } else { "." };
                format!("{text}{stop} {note}")
            }
            _ => note.to_owned(),
        });
        self
    }

    /// Updates a description bound to a panel text value.
    pub(crate) fn update_description(&mut self, value: Option<&str>) -> bool {
        if self.description.as_deref() == value {
            return false;
        }
        self.description = value.map(str::to_owned);
        true
    }

    /// Keeps a text-valued node in step with its bound visible label.
    pub(crate) fn update_text_value(&mut self, text: &str) -> bool {
        if let Some(Value::Text(value)) = &mut self.value
            && value != text
        {
            text.clone_into(value);
            return true;
        }
        false
    }

    /// Its value.
    pub fn value(mut self, value: Value) -> Self {
        self.value = Some(value);
        self
    }

    /// Its states.
    pub fn states(mut self, states: States) -> Self {
        self.states = states;
        self
    }

    /// Offers `action`. Focus is not one: a focus stop offers it by itself.
    pub fn action(mut self, action: Action) -> Self {
        if !self.actions.contains(&action) {
            self.actions.push(action);
        }
        self
    }

    /// Names the element the keys act on while this one keeps the focus,
    /// by its UI ID: a search field's highlighted row, which WAI-ARIA calls
    /// its active descendant. The runtime gives the node the row's node ID
    /// when the tree is sent, and leaves it out while no laid-out element
    /// has that UI ID, so the tree never names a node it does not hold.
    #[must_use]
    pub fn active_descendant(mut self, id: UiId) -> Self {
        self.active = Some(id);
        self
    }

    /// Names an element it controls, by its UI ID, as a button that shows
    /// a part of the canvas names that part (section 7, rule 13). Call it
    /// once for each: an output port controls every input its cables feed.
    /// The runtime gives the node each one's node ID when the tree is sent,
    /// and leaves out any the tree holds no node for.
    #[must_use]
    pub fn controlling(mut self, id: UiId) -> Self {
        if !self.controls.contains(&id) {
            self.controls.push(id);
        }
        self
    }

    /// Says it is item `position` of its set, counted from 0, as a list
    /// box's option is. The set's size goes on the container
    /// ([`size_of_set`](Self::size_of_set)), as AccessKit has it.
    #[must_use]
    pub fn position_in_set(mut self, position: usize) -> Self {
        self.position = Some(position);
        self
    }

    /// Says it holds `size` items, as a list box says how many rows it
    /// shows.
    #[must_use]
    pub fn size_of_set(mut self, size: usize) -> Self {
        self.size = Some(size);
        self
    }

    /// Says it sits `level` deep in a tree, counted from 0 for a top row,
    /// as a tree item does, whose rows a tree sends flat (section 7,
    /// rule 12).
    #[must_use]
    pub fn level(mut self, level: usize) -> Self {
        self.level = Some(level);
        self
    }

    /// Says it shows a live value that moves with no message, as a meter, a
    /// light, or a load reading does (section 3, rule 7): while it is off
    /// screen, or below the layer that takes the input, a screen reader
    /// keeps the value it was last sent (section 7, rule 7).
    #[must_use]
    pub fn live(mut self) -> Self {
        self.live = true;
        self
    }

    /// Says which message a status says, by the app's number for it. A
    /// screen reader that has heard message `number` with these words, here
    /// or in another status, does not hear it again: a problem that moves
    /// from the status line to a field of its own is one message
    /// (section 7, rule 33).
    #[must_use]
    pub fn message(mut self, number: u64) -> Self {
        self.message = Some(number);
        self
    }

    /// Says that a click opens a menu, as a menu button does: its node has
    /// the menu popup of the WAI-ARIA menu button pattern (`aria-haspopup`).
    #[must_use]
    pub fn opens_menu(mut self) -> Self {
        self.opens_menu = true;
        self
    }

    /// Says that several can be selected at once (`aria-multiselectable`): a
    /// list box whose options each say whether they are selected, and an
    /// option of one, which says so also when it is not.
    #[must_use]
    pub fn selects_many(mut self) -> Self {
        self.many = true;
        self
    }

    /// The message it says ([`Access::message`]).
    pub(crate) fn said_message(&self) -> Option<u64> {
        self.message
    }

    /// Words a screen reader hears after the value of a live text, which
    /// the screen does not show, such as the severity of a reading the
    /// screen marks by its weight: "load 95% (max 96%)" is heard as "load
    /// 95% (max 96%), overloaded" (visual-system.md, Status bar). The
    /// value is the live value table's, so the words follow each new
    /// reading.
    #[must_use]
    pub fn value_suffix(mut self, words: impl Into<String>) -> Self {
        self.suffix = Some(words.into());
        self
    }

    /// The words heard after a live text's value ([`Access::value_suffix`]).
    pub(crate) fn suffix(&self) -> Option<&str> {
        self.suffix.as_deref()
    }

    /// True when it shows a live value ([`Access::live`]).
    pub(crate) fn is_live(&self) -> bool {
        self.live
    }

    /// The same node shown as an open select (section 7, rule 32): it is
    /// expanded, offers Collapse in place of Expand, names the highlighted
    /// option `row` as its active descendant, and controls the list `list`.
    pub(crate) fn opened(mut self, row: UiId, list: UiId) -> Self {
        self.states.expanded = Some(true);
        self.actions.retain(|action| *action != Action::Expand);
        if !self.actions.contains(&Action::Collapse) {
            self.actions.push(Action::Collapse);
        }
        self.active = Some(row);
        self.controls = vec![list];
        self
    }

    /// The elements it controls, in the order they were named.
    pub(crate) fn controls(&self) -> &[UiId] {
        &self.controls
    }

    /// The element it names as its active descendant, if any.
    pub(crate) fn active(&self) -> Option<&UiId> {
        self.active.as_ref()
    }

    /// True when it has a description of its own.
    pub(crate) fn has_description(&self) -> bool {
        self.description.is_some()
    }

    /// True when `text` only repeats its name or its text value, so as a
    /// description it would be read twice.
    pub(crate) fn repeats(&self, text: &str) -> bool {
        self.name == text || matches!(&self.value, Some(Value::Text(value)) if value == text)
    }

    /// True when it offers `action`.
    pub(crate) fn offers(&self, action: Action) -> bool {
        self.actions.contains(&action)
    }

    /// Its role.
    pub fn role(&self) -> Role {
        self.role
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// True for the roles whose one action is a click that acts at once: a
    /// menu item and a button. Only they can stay focus stops while turned
    /// off ([`Element::focusable_while_off`](crate::Element::focusable_while_off)).
    pub(crate) fn acts_on_a_click(&self) -> bool {
        self.role.is_menu_item() || self.role == Role::Button
    }

    /// True when it is turned off. A turned-off element is no focus stop.
    pub fn is_disabled(&self) -> bool {
        self.states.disabled
    }

    /// What breaks section 7, rule 2, if anything. `focusable` says
    /// whether the element is a focus stop, which offers Focus. A turned-off
    /// element is exempt from the action check, since it offers nothing
    /// until it is turned on (rule 22).
    pub fn problem(&self, focusable: bool) -> Option<Problem> {
        let value_fits = match (self.role, &self.value) {
            (Role::Slider | Role::SpinButton | Role::Meter, Some(Value::Number { .. })) => true,
            // A meter whose text names no single number, such as a stereo
            // meter's two levels, says the text only (rule 21).
            (Role::Meter, None) => self.description.as_ref().is_some_and(|text| !text.trim().is_empty()),
            (Role::Slider | Role::SpinButton | Role::Meter, _) => false,
            (Role::Switch | Role::CheckBox | Role::MenuItemRadio | Role::MenuItemCheckBox, Some(Value::On(_))) => true,
            (Role::Switch | Role::CheckBox | Role::MenuItemRadio | Role::MenuItemCheckBox, _) => false,
            (Role::Label | Role::Status, Some(Value::Text(text))) => !text.trim().is_empty(),
            (Role::Label | Role::Status, _) => false,
            _ => true,
        };
        // A label and a status are read by their text (the role table): a
        // status is no interactive element, so rule 2 asks it for no name.
        let named = matches!(self.role, Role::Label | Role::Status) || !self.name.trim().is_empty();
        if !named {
            Some(Problem::NoName)
        } else if !value_fits {
            Some(Problem::NoValue)
        } else if self.role.is_operable()
            // A list box option is operated by being highlighted, as a
            // field's active descendant (rule 27), so Click is its own to
            // offer: an option that cannot be picked, such as a file that
            // does not read, is listed with none and stays enabled.
            && self.role != Role::ListBoxOption
            && self.actions.is_empty()
            && !focusable
            && !self.is_disabled()
            && !self.states.read_only
        {
            Some(Problem::NotOperable)
        } else {
            None
        }
    }

    /// The AccessKit node for it, with no bounds or children yet. A focus
    /// stop offers Focus; a turned-off element offers no action, and is no
    /// stop.
    pub(crate) fn node(&self, focusable: bool) -> Node {
        let mut node = Node::new(self.role.kit());
        if !self.name.is_empty() {
            node.set_label(self.name.clone());
        }
        if let Some(description) = &self.description {
            node.set_description(description.clone());
        }
        match &self.value {
            Some(Value::Number { value, min, max, step }) => {
                node.set_numeric_value(*value);
                node.set_min_numeric_value(*min);
                node.set_max_numeric_value(*max);
                if let Some(step) = step {
                    node.set_numeric_value_step(*step);
                }
            }
            // A status's text is its label: every platform's adapter
            // announces a live node's label, and none its value (section 7,
            // rule 33). One with a name of its own is announced by that.
            Some(Value::Text(text)) if self.role == Role::Status && self.name.is_empty() => {
                node.set_label(text.clone());
            }
            Some(Value::Text(text)) => node.set_value(text.clone()),
            Some(Value::On(on)) => node.set_toggled(if *on { Toggled::True } else { Toggled::False }),
            None => {}
        }
        if self.role == Role::Status {
            node.set_live(accesskit::Live::Polite);
        }
        if self.role == Role::Toolbar {
            node.set_orientation(accesskit::Orientation::Horizontal);
        }
        if self.states.disabled {
            node.set_disabled();
        }
        if self.states.selected {
            node.set_selected(true);
        } else if self.many && self.role == Role::ListBoxOption {
            node.set_selected(false);
        }
        if self.many && self.role == Role::ListBox {
            node.set_multiselectable();
        }
        if let Some(expanded) = self.states.expanded {
            node.set_expanded(expanded);
        }
        if self.opens_menu {
            node.set_has_popup(accesskit::HasPopup::Menu);
        }
        if self.states.invalid {
            node.set_invalid(accesskit::Invalid::True);
        }
        if self.states.modal {
            node.set_modal();
        }
        if self.states.read_only {
            node.set_read_only();
        }
        if self.states.current {
            node.set_aria_current(accesskit::AriaCurrent::Page);
        }
        if let Some(position) = self.position {
            node.set_position_in_set(position);
        }
        if let Some(size) = self.size {
            node.set_size_of_set(size);
        }
        if let Some(level) = self.level {
            node.set_level(level);
        }
        if !self.states.disabled {
            for action in &self.actions {
                node.add_action(action.kit());
            }
        }
        if focusable {
            node.add_action(KitAction::Focus);
        }
        node
    }
}

#[cfg(test)]
mod tests;
