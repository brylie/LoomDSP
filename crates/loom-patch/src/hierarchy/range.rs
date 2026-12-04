//! Gives an exposed item a narrower range (`docs/design/panels.md`, Edit,
//! the Low and High rows).

use super::panels::KnownItems;
use super::*;
use crate::data::name::shown;
use loom_core::{Node, ParamRange, ParamSpec};

/// What the Low and High of an exposed item are set on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemRange {
    /// The flat module whose parameter the item stands for.
    pub module: ModuleId,
    /// That parameter's index.
    pub index: usize,
    /// The narrower range the surface gives it, or `None` for none.
    pub range: Option<(f32, f32)>,
    /// What an empty Low and High stand for: the range a level further in
    /// gives, or the parameter's full one.
    pub ends: (f32, f32),
}

/// A new range of an exposed item.
///
/// The caller selects [`RangeChange::control`], syncs, commits, and then
/// sets [`Hierarchy::value_to_set`]. A stack plays copies of the module: the
/// control range reaches them with the sync, and the value needs setting on
/// each. *Why in this order:* until the commit's
/// schedule plays, a MIDI control still sweeps the old range, and it could
/// put a value that was set before it outside the new one again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeChange {
    /// The item as it is now.
    pub item: ItemRange,
    /// False when the range is the one there was.
    pub changed: bool,
    /// True when the Low given was past the end it can have.
    pub low_moved: bool,
    /// True when the High given was past the end it can have.
    pub high_moved: bool,
    /// The control range to select, when the one selected does not hold the
    /// new range (control-ranges.md).
    pub control: Option<ParamRange>,
}

impl ItemRange {
    /// The range the surface control spans by this level and those inside.
    pub fn span(&self) -> (f32, f32) {
        self.range.unwrap_or(self.ends)
    }
}

/// Why an exposed item keeps the range it has. The text is what the player
/// reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeRefusal {
    /// The item has no range to set: it is gone, a display, a choice of
    /// names, on or off, the Member control of a select, or stands for
    /// nothing with a unit.
    NoRange,
    /// Low is not below High.
    Crossed,
}

impl std::fmt::Display for RangeRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoRange => "That control has no range to set.",
            Self::Crossed => "Low must be below High.",
        })
    }
}

impl std::error::Error for RangeRefusal {}

/// A range that an edit left nothing of, so it is cleared: the range an
/// outer surface gave an item of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClearedRange {
    /// The item's name on that surface.
    pub item: String,
    /// What a sentence calls that surface.
    pub surface: String,
}

impl std::fmt::Display for ClearedRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (item, surface) = (shown(&self.item), shown(&self.surface));
        write!(f, "{item}: its range on {surface} is cleared.")
    }
}

/// What the edits cleared, and the ranges that had nothing left before them.
/// Bookkeeping, not state: two hierarchies are equal whatever it holds.
#[derive(Debug, Clone, Default)]
pub(super) struct RangeNotes {
    cleared: Vec<ClearedRange>,
    /// The items whose range meets none further in, as the last sync left
    /// them, by the key of their definition, or `None` for the front panel.
    apart: BTreeMap<Option<String>, KnownItems>,
}

impl RangeNotes {
    /// Takes the definition `key` as one that has just come, with its ranges.
    pub(super) fn arrived(&mut self, key: &str) {
        self.apart.remove(&Some(key.to_string()));
    }
}

impl PartialEq for RangeNotes {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// True for a parameter whose surface control can have a narrower range.
fn has_range(spec: &ParamSpec) -> bool {
    let switch = spec.options.integer && spec.min == 0.0 && spec.max == 1.0;
    spec.options.choices.is_empty() && !switch && !spec.is_transient()
}

/// The control range to select so that `low` to `high` of parameter `index`
/// fits, or `None` when the one selected holds it. The other parameter of a
/// range widget gets the same one, so its value and its own narrower range
/// must fit too.
fn control_for(node: &Node, index: usize, (low, high): (f32, f32)) -> Option<ParamRange> {
    let selected = node.range(index)?;
    let spec = &node.descriptor.params[index];
    let mut inside = vec![low, high];
    if selected.contains(low) && selected.contains(high) {
        return None;
    }
    if let Some(partner) = node.descriptor.range_partner(index) {
        inside.push(node.params[partner]);
        inside.extend(node.limit(partner).into_iter().flat_map(|limit| [limit.min, limit.max]));
    }
    let holds = |range: &ParamRange| inside.iter().all(|&value| range.contains(value));
    let listed = spec.options.ranges.iter().copied().find(holds);
    Some(listed.unwrap_or(ParamRange::new(spec.min, spec.max)))
}

impl Hierarchy {
    /// The range of the item called `name` on the surface of `level`, the
    /// front panel's at the root, or `None` for an item that has none.
    pub fn item_range(&self, graph: &Graph, level: &ModulePath, name: &str) -> Option<ItemRange> {
        let exposed = self.surface_items(level).iter().find(|e| e.name == name)?;
        if !level.is_root() && Self::is_member_entry(exposed) {
            return None;
        }
        let (module, param) = self.resolve_exposed(level, exposed)?;
        let node = graph.node(module).filter(|node| node.unknown.is_none())?;
        let index = node.descriptor.param_index(&param)?;
        let spec = node.descriptor.params.get(index).filter(|spec| has_range(spec))?;
        let full = (spec.min, spec.max);
        let ends = fold_ranges(self.further_ranges(level, exposed))
            .map(|(min, max)| (min.max(full.0), max.min(full.1)))
            .filter(|&ends| is_span(ends))
            .unwrap_or(full);
        Some(ItemRange {
            module,
            index,
            range: exposed.range.filter(|range| is_span(*range)),
            ends,
        })
    }

    /// Gives the item called `name` on the surface of `level` the range
    /// `low` to `high`, in the parameter's own unit. `None` is the end it
    /// would have with no range. A whole number is rounded, and an end past
    /// the one it can have is moved to that. A range that is the one with
    /// both ends empty is no range. See [`RangeChange`] for what the caller
    /// does then.
    ///
    /// # Errors
    ///
    /// A range that cannot be given changes nothing.
    pub fn set_exposed_range(
        &mut self,
        graph: &Graph,
        level: &ModulePath,
        name: &str,
        low: Option<f32>,
        high: Option<f32>,
    ) -> Result<RangeChange, RangeRefusal> {
        let was = self.item_range(graph, level, name).ok_or(RangeRefusal::NoRange)?;
        let node = graph.node(was.module).ok_or(RangeRefusal::NoRange)?;
        let integer = node.descriptor.params[was.index].options.integer;
        // The end to use, and whether the one given was past it.
        let end = |given: Option<f32>, empty: f32| {
            let Some(given) = given else { return (empty, false) };
            let given = if integer { given.round() } else { given };
            let moved = given.clamp(was.ends.0, was.ends.1);
            (moved, moved != given)
        };
        let (low, low_moved) = end(low, was.ends.0);
        let (high, high_moved) = end(high, was.ends.1);
        // Written so that a number that is none is refused too.
        if !is_span((low, high)) {
            return Err(RangeRefusal::Crossed);
        }
        let range = Some((low, high)).filter(|range| *range != was.ends);
        let changed = range != was.range;
        if changed {
            self.put_range(level, name, range);
        }
        let item = ItemRange { range, ..was };
        Ok(RangeChange {
            item,
            changed,
            low_moved,
            high_moved,
            control: range.and_then(|range| control_for(node, was.index, range)),
        })
    }

    /// Writes `range` on the item called `name` on the surface of `level`.
    fn put_range(&mut self, level: &ModulePath, name: &str, range: Option<(f32, f32)>) {
        let items = match self.instances.get(level).map(|i| i.key.clone()) {
            Some(key) => self.definitions.get_mut(&key).map(|d| &mut d.exposed),
            None => level.is_root().then_some(&mut self.top.exposed),
        };
        if let Some(item) = items.and_then(|items| items.iter_mut().find(|e| e.name == name)) {
            item.range = range;
        }
    }

    /// The value to set on the item called `name` on the surface of `level`
    /// once its new range is committed: the nearest one inside its range and
    /// those of the surfaces around it. `None` when it is inside, and no MIDI
    /// control can have moved it since. The caller runs
    /// [`loom_core::Controller::sync_midi`] first, so that the graph has the
    /// value that plays, and sets the value on every copy of a stack.
    pub fn value_to_set(&self, graph: &Graph, level: &ModulePath, name: &str) -> Option<f32> {
        let item = self.item_range(graph, level, name)?;
        let now = graph.node(item.module)?.params[item.index];
        let outer = self
            .surface_tile(level)
            .filter(|_| !level.is_root())
            .and_then(|tile| self.outermost_surface(tile, name))
            .and_then(|(surface, index)| self.exposed_target(surface, index)?.range);
        let value = clamp_exposed(clamp_exposed(now, outer), Some(item.span()));
        // What a control sent just before the new range played is not here
        // yet, so a mapped value is set again.
        let mapped = graph.midi_mapping_of(item.module, item.index).is_some();
        (mapped || value != now).then_some(value)
    }

    /// Clears every outer range that an edit left nothing of (panels.md,
    /// Edit): one that met what a level further in gives at the last sync,
    /// and meets none of it now. A file can hold ranges that never met, and
    /// those stay as they are.
    pub(super) fn clear_ranges_apart(&mut self, graph: &Graph) {
        self.look_for_ranges_apart(graph, true);
    }

    /// Takes the ranges that meet nothing further in as they are, so that
    /// only a later one is cleared.
    pub(super) fn note_ranges_apart(&mut self, graph: &Graph) {
        self.look_for_ranges_apart(graph, false);
    }

    /// Looks at each range, the innermost level first, since a range that is
    /// cleared gives way to what is inside it. With `clear`, clears those
    /// that are apart now and were not before.
    fn look_for_ranges_apart(&mut self, graph: &Graph, clear: bool) {
        let mut levels: Vec<ModulePath> = self.instances.keys().cloned().collect();
        levels.sort_by_key(|level| std::cmp::Reverse(level.0.len()));
        levels.push(ModulePath::root());
        let mut before = std::mem::take(&mut self.range_notes.apart);
        for level in levels {
            let key = self.instances.get(&level).map(|instance| instance.key.clone());
            let before = before.remove(&key);
            let knew = |item: &Exposed| before.as_ref().is_some_and(|before| before.knows(item));
            // What cannot be judged stays as it was known.
            let apart: Vec<Exposed> = (self.surface_items(&level).iter())
                .filter(|item| self.is_apart(graph, &level, item).unwrap_or_else(|| knew(item)))
                .cloned()
                .collect();
            let mut now = KnownItems::default();
            for item in apart {
                // A surface that was not there came with its ranges.
                if clear && before.is_some() && !knew(&item) {
                    self.put_range(&level, &item.name, None);
                    let surface = match self.definition_at(&level) {
                        Some(definition) => definition.metadata.name.clone(),
                        None => FRONT_PANEL_TEXT.to_string(),
                    };
                    let item = item.name;
                    self.range_notes.cleared.push(ClearedRange { item, surface });
                } else {
                    now.add(&item);
                }
            }
            self.range_notes.apart.insert(key, now);
        }
    }

    /// True when the range of `item`, on the surface of `level`, has nothing
    /// in common with what a level further in gives, or else with the
    /// parameter's full range. `None` where an empty slot, or an unknown
    /// module, hides what is further in.
    fn is_apart(&self, graph: &Graph, level: &ModulePath, item: &Exposed) -> Option<bool> {
        let Some((low, high)) = item.range.filter(|range| is_span(*range)) else {
            return Some(false);
        };
        if Self::is_member_entry(item) {
            return Some(false);
        }
        let member = level.child(item.module);
        let select = self.modes_at(&member).filter(|modes| modes.mode == Mode::Select);
        if item.param() == Some(MEMBER_PARAM)
            && let Some(modes) = select
            && modes.members.len() <= 1
        {
            // A select with one member has no range, only its 1.
            return Some(!(low..=high).contains(&1.0));
        }
        let meets = |(min, max): (f32, f32)| is_span((low.max(min), high.min(max)));
        if let Some(item) = self.item_range(graph, level, &item.name) {
            return Some(!meets(item.ends));
        }
        let seen = fold_ranges(self.further_ranges(level, item))?;
        (!meets(seen)).then_some(true)
    }

    /// The ranges the edits since the last call cleared, in the order they
    /// were.
    pub fn take_cleared_ranges(&mut self) -> Vec<ClearedRange> {
        std::mem::take(&mut self.range_notes.cleared)
    }
}
