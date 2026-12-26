//! Which widget an exposed item is, and which others can stand in for it
//! (`docs/design/panels.md`, Exposed controls in a sub-patch, The same
//! widget on both sides; `docs/design/panel-widgets.md`, The baseline set).
//!
//! The rule is one function, `facts`, asked of two things that hold a
//! sub-patch in different forms: a file, and the live patch. Each says only
//! what lies behind an item (`ItemKinds`), so the two cannot come to
//! different answers.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: kudelma-patch works on the names a patch file saves (ADR-0080)"
)]

use super::{DesignedPanel, PanelKind};
use crate::hierarchy::MEMBER_LID;
use crate::level::known_module;
use crate::modes::{MEMBER_KIND, MEMBER_PARAM};
use crate::{Exposed, ItemKind, ItemRef, Mode, Patch, PatchModule, SubPatch, shown_item};
use kudelma_core::{MAX_SELECT_VALUES, ModuleDescriptor, ModuleKind, Registry, WidgetKind};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// How deep a chain of exposures is followed. A patch that plays is never
/// deeper, and a file that contains itself ends here.
const DEEPEST: usize = 64;

/// The width, in grid units, of the readout a display value with its own
/// words takes when its module's panel shows it in no widget: room for
/// "1/8 dotted, 375 ms", as the Delay's Echo time readout had.
const TEXT_READOUT_WIDTH: u8 = 12;

/// The readout an exposed face draws for a place counted from 1: the
/// size of a module's own number readout.
const NUMBER_READOUT: WidgetKind = WidgetKind::Readout {
    width: 3,
    height: 3,
    text: None,
    empty: None,
    status: None,
    strip: false,
    lines: 0,
};

/// True when `widget` is a face that stands for a place counted from 1,
/// a lamp column's or a counter's step, not for a level or a trigger.
fn shows_a_number(widget: &kudelma_core::Widget) -> bool {
    matches!(
        widget.face_spec().map(|face| face.draws),
        Some(kudelma_core::FaceDraw::Lamps(_) | kudelma_core::FaceDraw::Bar(kudelma_core::BarDraw::Steps { .. }))
    )
}

/// What is known about an exposed item, whatever surface it is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemFacts {
    /// The widget it has with nothing else said: the one it has inside.
    pub own: WidgetKind,
    /// What kind of thing it is.
    pub item: ItemKind,
    /// How many choice names it has.
    pub choices: usize,
    /// How many values a whole number has, or 0 for any other value.
    pub values: usize,
    /// True for a whole number from 0 to 1.
    pub switch: bool,
    /// True for a whole number with exactly two names, neither held back,
    /// which a two-way box can show (panel-widgets.md, Two-way box).
    pub two_way: bool,
    /// True for a display value that holds one-sample triggers.
    pub trigger: bool,
}

impl ItemFacts {
    /// An item with nothing readable behind it: in an empty slot, through a
    /// slot, or of a module this build does not have.
    fn plain(item: ItemKind) -> Self {
        Self {
            own: match item {
                ItemKind::Param => WidgetKind::Knob,
                ItemKind::Display => WidgetKind::Light,
                ItemKind::Output => WidgetKind::Meter,
                // Never drawn: a grid with nothing readable behind it is
                // held (`ItemFacts::is_held`).
                ItemKind::Control => WidgetKind::Knob,
            },
            item,
            choices: 0,
            values: 0,
            switch: false,
            two_way: false,
            trigger: false,
        }
    }

    /// The item `item` of a module described by `descriptor`.
    fn of(descriptor: &ModuleDescriptor, item: &ItemRef) -> Self {
        let mut facts = Self::plain(item.kind);
        match item.kind {
            ItemKind::Param => {
                let Some(spec) = descriptor.param_index(&item.name).map(|i| &descriptor.params[i]) else {
                    return facts;
                };
                facts.own = descriptor
                    .panel
                    .widgets
                    .iter()
                    .find(|w| w.is_control() && w.binds(&item.name) && w.params().count() == 1)
                    .map_or_else(|| WidgetKind::derived(spec), |w| w.kind);
                facts.choices = spec.options.choices.len();
                if spec.options.integer {
                    facts.values = spec.value_count();
                    facts.switch = spec.min == 0.0 && spec.max == 1.0;
                    facts.two_way = facts.values == 2 && facts.choices > 0 && spec.left_out_choices().is_empty();
                }
            }
            ItemKind::Display | ItemKind::Output => {
                if let Some(widget) = descriptor
                    .panel
                    .widgets
                    .iter()
                    .find(|w| shown_item(descriptor, w).as_ref() == Some(item))
                {
                    // A face that stands for a level or a trigger draws it
                    // as a light where it is exposed; one that stands for a
                    // place counted from 1, a lamp column's or a counter's
                    // step, as a readout of the number.
                    facts.own = match widget.kind {
                        WidgetKind::Face { .. } if shows_a_number(widget) => NUMBER_READOUT,
                        WidgetKind::Face { .. } => WidgetKind::Light,
                        kind => kind,
                    };
                } else if let Some(text) = descriptor
                    .displays
                    .iter()
                    .find(|d| item.kind == ItemKind::Display && d.name == item.name)
                    .and_then(|d| d.text)
                {
                    // A display value with its own words, which no widget
                    // on its module's panel shows, reads as those words, as
                    // the Delay's Echo time does now that its face shows
                    // the time (delay-effect.md, When the face is built).
                    facts.own = WidgetKind::Readout {
                        width: TEXT_READOUT_WIDTH,
                        height: 2,
                        text: Some(text),
                        empty: None,
                        status: None,
                        strip: false,
                        lines: 0,
                    };
                }
                facts.trigger = item.kind == ItemKind::Display
                    && descriptor
                        .displays
                        .iter()
                        .any(|d| d.name == item.name && d.kind.latches());
            }
            // A whole grid is one widget, the module's own crossing grid.
            ItemKind::Control => {
                if let Some(spec) = descriptor.crossing_grid(&item.name) {
                    facts.own = WidgetKind::Crossings { spec };
                }
            }
        }
        facts
    }

    /// True for a whole crossing grid that cannot be drawn, because nothing
    /// readable is behind it, as on a module this build does not have. Its
    /// widget on a designed panel is kept as it is, and none is added.
    pub fn is_held(&self) -> bool {
        self.item == ItemKind::Control && !matches!(self.own, WidgetKind::Crossings { .. })
    }

    /// The widget a saved `kind` stands for on this item, or `None` when it
    /// is from another group (panels.md, Arranging, Show as).
    pub fn shown_as(&self, kind: PanelKind) -> Option<WidgetKind> {
        let shown = match kind {
            PanelKind::Knob => WidgetKind::Knob,
            // A fader keeps its own meter, as a number keeps its symbol;
            // a surface draws it as a plain fader.
            PanelKind::Fader => match self.own {
                WidgetKind::Fader { vertical: true, .. } => self.own,
                _ => WidgetKind::Fader {
                    vertical: true,
                    meters: None,
                },
            },
            PanelKind::HorizontalFader => match self.own {
                WidgetKind::Fader { vertical: false, .. } => self.own,
                _ => WidgetKind::Fader {
                    vertical: false,
                    meters: None,
                },
            },
            // A number keeps its own symbol; another control shown as a
            // number has none.
            PanelKind::Number => match self.own {
                WidgetKind::Number { .. } => self.own,
                _ => WidgetKind::Number { symbol: None },
            },
            PanelKind::Toggle => WidgetKind::Toggle,
            PanelKind::Select => WidgetKind::Select,
            PanelKind::TwoWay => WidgetKind::TwoWay,
            PanelKind::Button => match self.own {
                WidgetKind::Button { .. } => self.own,
                _ => return None,
            },
            PanelKind::Light => WidgetKind::Light,
            PanelKind::Readout => match self.own {
                WidgetKind::Readout { .. } => self.own,
                _ => WidgetKind::Readout {
                    width: 3,
                    height: 2,
                    text: None,
                    empty: None,
                    status: None,
                    strip: false,
                    lines: 0,
                },
            },
            PanelKind::Meter => WidgetKind::Meter,
            PanelKind::Scope => WidgetKind::Scope,
            // Only a grid is shown as a grid, and nothing else as one.
            PanelKind::Crossings => match self.own {
                WidgetKind::Crossings { .. } => self.own,
                _ => return None,
            },
            PanelKind::Unknown => return None,
        };
        let own = kind_of(&self.own) == kind;
        (own || self.can_show(kind)).then_some(shown)
    }

    /// True when the item can be shown as `kind`, its own kind included.
    fn can_show(&self, kind: PanelKind) -> bool {
        match (self.item, &self.own) {
            (ItemKind::Param, WidgetKind::Knob | WidgetKind::Fader { .. } | WidgetKind::Number { .. }) => matches!(
                kind,
                PanelKind::Knob | PanelKind::Fader | PanelKind::HorizontalFader | PanelKind::Number
            ),
            (ItemKind::Param, WidgetKind::Toggle | WidgetKind::Select | WidgetKind::TwoWay) => match kind {
                PanelKind::Toggle => self.switch,
                PanelKind::Select => (1..=MAX_SELECT_VALUES).contains(&self.values),
                PanelKind::TwoWay => self.two_way,
                _ => false,
            },
            (ItemKind::Display, _) if self.trigger => kind == PanelKind::Light,
            (ItemKind::Display, _) => matches!(kind, PanelKind::Light | PanelKind::Readout | PanelKind::Meter),
            (ItemKind::Output, _) => matches!(kind, PanelKind::Meter | PanelKind::Scope),
            _ => false,
        }
    }

    /// How large the widget is, for the kind it is shown as.
    pub fn size(&self, shown: &WidgetKind) -> (u8, u8) {
        shown.size()
    }
}

/// The saved name of a widget's kind. A kind no surface can show has none.
pub fn kind_of(kind: &WidgetKind) -> PanelKind {
    match kind {
        WidgetKind::Knob => PanelKind::Knob,
        WidgetKind::Fader { vertical: true, .. } => PanelKind::Fader,
        WidgetKind::Fader { vertical: false, .. } => PanelKind::HorizontalFader,
        WidgetKind::Number { .. } => PanelKind::Number,
        WidgetKind::Toggle => PanelKind::Toggle,
        WidgetKind::Select => PanelKind::Select,
        WidgetKind::TwoWay => PanelKind::TwoWay,
        WidgetKind::Button { .. } => PanelKind::Button,
        WidgetKind::Light => PanelKind::Light,
        WidgetKind::Readout { .. } => PanelKind::Readout,
        WidgetKind::Meter => PanelKind::Meter,
        WidgetKind::Scope => PanelKind::Scope,
        WidgetKind::Crossings { .. } => PanelKind::Crossings,
        _ => PanelKind::Unknown,
    }
}

/// True for a widget that can be made larger than its own size (panels.md,
/// Arranging).
pub fn grows(kind: &WidgetKind) -> bool {
    matches!(kind, WidgetKind::Meter | WidgetKind::Scope)
}

/// What lies one step behind an exposed item.
pub(crate) enum Behind<L> {
    /// A module.
    Module(&'static ModuleDescriptor),
    /// Another surface: the level it is the surface of, its own entry for
    /// the item, and the kind its panel shows it as.
    Surface(L, Exposed, Option<PanelKind>),
    /// Nothing that says which widget it has.
    Nothing,
}

/// Something that holds sub-patches and can say what lies behind an exposed
/// item.
pub(crate) trait ItemKinds {
    /// How it names the inside of a sub-patch.
    type Level;

    /// What lies behind `exposed`, an item on the surface of `level`.
    fn behind(&self, level: &Self::Level, exposed: &Exposed) -> Behind<Self::Level>;
}

/// The facts of `exposed`, an item on the surface of `level`. An item of a
/// nested surface takes the widget it has there.
pub(crate) fn facts<K: ItemKinds>(kinds: &K, level: &K::Level, exposed: &Exposed) -> ItemFacts {
    facts_within(kinds, level, exposed, DEEPEST)
}

/// [`facts`] through at most `steps` more surfaces.
fn facts_within<K: ItemKinds>(kinds: &K, level: &K::Level, exposed: &Exposed, steps: usize) -> ItemFacts {
    match kinds.behind(level, exposed) {
        Behind::Module(descriptor) => ItemFacts::of(descriptor, &exposed.item),
        Behind::Surface(inner, entry, shown) if steps > 0 => {
            let facts = facts_within(kinds, &inner, &entry, steps - 1);
            let own = shown.and_then(|kind| facts.shown_as(kind)).unwrap_or(facts.own);
            ItemFacts { own, ..facts }
        }
        Behind::Surface(..) | Behind::Nothing => ItemFacts::plain(exposed.item.kind),
    }
}

/// The entry of the Member control, which a select definition has on its
/// surface and no file holds (sub-patches.md, The editor for modes).
pub(crate) fn member_entry(members: usize) -> Exposed {
    let count = members.max(1) as f32;
    Exposed {
        hover: None,
        name: MEMBER_PARAM.to_string(),
        module: MEMBER_LID,
        item: ItemRef::param(MEMBER_PARAM),
        range: (count > 1.0).then_some((1.0, count)),
        grid: None,
    }
}

/// The items on a definition's surface, in order, as the live patch lists
/// them: what the file exposes, after the Member control of a select.
pub(crate) fn surface_items(definition: &SubPatch) -> Vec<Exposed> {
    let member = (definition.mode == Mode::Select).then(|| member_entry(definition.members.len()));
    member.into_iter().chain(definition.exposed.iter().cloned()).collect()
}

/// Counts surface entries that a search looked at, for the tests that bound
/// how many an edit looks at.
pub(crate) fn look(entries: usize) {
    #[cfg(test)]
    LOOKED.with(|looked| looked.set(looked.get() + entries));
    #[cfg(not(test))]
    let _ = entries;
}

#[cfg(test)]
thread_local! {
    /// The entries [`look`] counted on this thread.
    pub(crate) static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A surface's entries and widgets, to find one by what it stands for or by
/// its name.
pub(crate) struct SurfaceIndex<'a> {
    entries: HashMap<(ItemKind, &'a str), &'a Exposed>,
    shown: HashMap<&'a str, PanelKind>,
}

impl<'a> SurfaceIndex<'a> {
    /// The surface that exposes `exposed`, with the designed panel `panel`.
    fn new(exposed: &'a [Exposed], panel: Option<&'a DesignedPanel>) -> Self {
        let mut index = Self {
            entries: HashMap::new(),
            shown: HashMap::new(),
        };
        look(exposed.len());
        for entry in exposed {
            index.entries.entry((entry.item.kind, &entry.name)).or_insert(entry);
        }
        for widget in panel.into_iter().flat_map(|panel| &panel.widgets) {
            index.shown.entry(&widget.bind).or_insert(widget.kind);
        }
        index
    }

    /// The entry that `item` names from outside.
    pub fn entry(&self, item: &ItemRef) -> Option<&'a Exposed> {
        look(1);
        self.entries.get(&(item.kind, item.name.as_str())).copied()
    }

    /// The kind the panel shows the entry `name` as.
    pub fn shown(&self, name: &str) -> Option<PanelKind> {
        self.shown.get(name).copied()
    }
}

/// The index of each surface that was asked for, by its definition's key.
/// Built once for a pass over a whole patch, because a patch can have a
/// surface with thousands of items on another with thousands.
#[derive(Default)]
pub(crate) struct Indexes<'a>(RefCell<HashMap<&'a str, Rc<SurfaceIndex<'a>>>>);

impl<'a> Indexes<'a> {
    /// The index of the definition called `key`.
    pub fn of(&self, key: &'a str, exposed: &'a [Exposed], panel: Option<&'a DesignedPanel>) -> Rc<SurfaceIndex<'a>> {
        let mut made = self.0.borrow_mut();
        let index = made
            .entry(key)
            .or_insert_with(|| Rc::new(SurfaceIndex::new(exposed, panel)));
        Rc::clone(index)
    }
}

/// A patch file, as [`ItemKinds`].
pub(crate) struct FileKinds<'a> {
    /// The modules it can hold.
    registry: &'a Registry,
    /// Its definitions.
    table: &'a BTreeMap<String, SubPatch>,
    indexes: Indexes<'a>,
    /// Where each module is in its level, by the level's first module.
    places: RefCell<HashMap<*const PatchModule, HashMap<u32, usize>>>,
}

impl<'a> FileKinds<'a> {
    /// The file that holds the definitions `table`.
    pub fn new(registry: &'a Registry, table: &'a BTreeMap<String, SubPatch>) -> Self {
        Self {
            registry,
            table,
            indexes: Indexes::default(),
            places: RefCell::default(),
        }
    }

    /// The module `id` of `level`. A file can have thousands, so the search
    /// is built once for a level. The table and its levels are borrowed for
    /// as long as this is, so a level stays where it is.
    fn module(&self, level: &'a [PatchModule], id: u32) -> Option<&'a PatchModule> {
        let mut places = self.places.borrow_mut();
        let of_level = places.entry(level.as_ptr()).or_insert_with(|| {
            look(level.len());
            let mut first = HashMap::new();
            for (index, module) in level.iter().enumerate() {
                first.entry(module.id).or_insert(index);
            }
            first
        });
        look(1);
        of_level.get(&id).and_then(|index| level.get(*index))
    }
}

impl<'a> ItemKinds for FileKinds<'a> {
    type Level = &'a [PatchModule];

    /// Looks the module up in the file.
    fn behind(&self, level: &Self::Level, exposed: &Exposed) -> Behind<Self::Level> {
        if exposed.module == MEMBER_LID {
            return self
                .registry
                .resolve(MEMBER_KIND)
                .map_or(Behind::Nothing, Behind::Module);
        }
        let Some(module) = self.module(level, exposed.module) else {
            return Behind::Nothing;
        };
        let key = module.subpatch.as_deref();
        if let Some((key, definition)) = key.and_then(|key| self.table.get_key_value(key)) {
            let index = self.indexes.of(key, &definition.exposed, definition.panel.as_ref());
            let member = || {
                let entry = member_entry(definition.members.len());
                (definition.mode == Mode::Select && entry.is_outward(&exposed.item)).then_some(entry)
            };
            return match member().or_else(|| index.entry(&exposed.item).cloned()) {
                Some(entry) => {
                    let shown = index.shown(&entry.name);
                    Behind::Surface(&definition.modules, entry, shown)
                }
                None => Behind::Nothing,
            };
        }
        ModuleKind::parse(&module.kind)
            .ok()
            .and_then(|kind| known_module(self.registry, &kind))
            .map_or(Behind::Nothing, Behind::Module)
    }
}

impl Patch {
    /// The facts of every item on the surface of the definition called
    /// `key`, by name and in order.
    pub fn item_facts(&self, registry: &Registry, key: &str) -> Vec<(String, ItemFacts)> {
        let Some(definition) = self.subpatches.get(key) else {
            return Vec::new();
        };
        let kinds = FileKinds::new(registry, &self.subpatches);
        named_facts(&kinds, &&definition.modules[..], &surface_items(definition))
    }
}

/// The items a designed panel holds a widget for, by name and in order: a
/// crossing grid is one item under its own name, where its first part is,
/// whether `items` is a file's list or a level's opened one. So a panel
/// settles the same when it is loaded and after every edit (panels.md,
/// A crossing grid on a designed panel).
///
/// The list goes by name, never by position in `items`: a grid's parts
/// are one item here. [`named_facts`] is the list by position.
pub(crate) fn panel_facts<K: ItemKinds>(kinds: &K, level: &K::Level, items: &[Exposed]) -> Vec<(String, ItemFacts)> {
    named_facts(kinds, level, &crate::hierarchy::grids::close(items))
}

/// The facts of `items`, the surface of `level`, with their names.
pub(crate) fn named_facts<K: ItemKinds>(kinds: &K, level: &K::Level, items: &[Exposed]) -> Vec<(String, ItemFacts)> {
    items.iter().map(|e| (e.name.clone(), facts(kinds, level, e))).collect()
}

#[cfg(test)]
mod tests;
