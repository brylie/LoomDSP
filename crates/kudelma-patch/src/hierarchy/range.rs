//! Gives an exposed item a narrower range (`docs/design/panels.md`, Edit,
//! the Low and High rows).

#![expect(
    clippy::disallowed_methods,
    reason = "edge: kudelma-patch works on the names a patch file saves (ADR-0080)"
)]

use super::*;
use crate::data::name::shown;
use kudelma_core::{Node, ParamRange, ParamSpec};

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
#[derive(Debug, Clone, PartialEq)]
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
    /// The ranges further out that it left nothing of, innermost first.
    pub cleared: Vec<ClearedRange>,
}

/// A range that a new one further in left nothing of, so it is cleared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClearedRange {
    /// The item's name on the surface that gave it.
    pub item: String,
    /// What a sentence calls that surface.
    pub surface: String,
}

impl std::fmt::Display for ClearedRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.sentence(None))
    }
}

impl ClearedRange {
    /// What the player reads of it, after a new range of the item `of`. One
    /// of the same name is not named again.
    pub fn sentence(&self, of: Option<&str>) -> String {
        let surface = match self.surface.as_str() {
            FRONT_PANEL_TEXT => "The front panel".to_string(),
            name => shown(name),
        };
        let item = match of {
            Some(of) if of == self.item => String::new(),
            _ => format!(" of {}", shown(&self.item)),
        };
        format!("{surface}'s range{item} did not meet it, so it is cleared.")
    }
}

impl ItemRange {
    /// The range this level sets, or else the ends it stands for: what the
    /// Low and High fields show and edit. It is not always what the control
    /// spans. If this level sets 100 to 500 Hz and a level further in sets
    /// 200 to 2000 Hz, the control spans 200 to 500 Hz. For that span, use
    /// [`Hierarchy::exposed_range`].
    pub fn span(&self) -> (f32, f32) {
        self.range.unwrap_or(self.ends)
    }
}

/// Why an exposed item keeps the range it has. The text is what the player
/// reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeRefusal {
    /// The item has no range to set: it is gone, a display, a choice of
    /// names, on or off, the Member control of a select, a part of a whole
    /// crossing grid, or stands for nothing with a unit.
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
    Some(smallest_holding(spec, &inside))
}

/// The smallest control range `spec` offers that holds every value of
/// `inside`, or its full range when none does.
pub(crate) fn smallest_holding(spec: &ParamSpec, inside: &[f32]) -> ParamRange {
    let holds = |range: &ParamRange| inside.iter().all(|&value| range.contains(value));
    let listed = spec.options.ranges.iter().copied().find(holds);
    listed.unwrap_or(ParamRange::new(spec.min, spec.max))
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
    /// both ends empty is no range. A range further out that this leaves
    /// nothing of is cleared. One that had nothing in common with it before
    /// stays, as another part in a slot can leave it. See [`RangeChange`] for
    /// what the caller does then.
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
        // Every cell of a grid uses its parameter's full range
        // (sub-patches.md, Exposing a whole crossing grid).
        if self
            .surface_items(level)
            .iter()
            .any(|e| e.name == name && e.grid.is_some())
        {
            return Err(RangeRefusal::NoRange);
        }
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
        let mut cleared = Vec::new();
        if changed {
            let levels = self.levels_outward();
            let before: Vec<Vec<String>> = levels.iter().map(|level| self.ranges_apart(graph, level)).collect();
            self.put_range(level, name, range);
            // The innermost first, since a range that is cleared gives way
            // to what is inside it.
            for (level, before) in levels.iter().zip(before) {
                for item in self.ranges_apart(graph, level) {
                    if before.contains(&item) {
                        continue;
                    }
                    self.put_range(level, &item, None);
                    let surface = match self.definition_at(level) {
                        Some(definition) => definition.metadata.name.clone(),
                        None => FRONT_PANEL_TEXT.to_string(),
                    };
                    cleared.push(ClearedRange { item, surface });
                }
            }
        }
        let item = ItemRange { range, ..was };
        Ok(RangeChange {
            item,
            changed,
            low_moved,
            high_moved,
            control: range.and_then(|range| control_for(node, was.index, range)),
            cleared,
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

    /// Every level, the innermost first and the root last.
    fn levels_outward(&self) -> Vec<ModulePath> {
        let mut levels: Vec<ModulePath> = self.instances.keys().cloned().collect();
        levels.sort_by_key(|level| std::cmp::Reverse(level.0.len()));
        levels.push(ModulePath::root());
        levels
    }

    /// The items on the surface of `level` whose range has nothing in common
    /// with what a level further in gives. A range that stands for nothing
    /// now, as with an empty slot, cannot be judged and is not one.
    fn ranges_apart(&self, graph: &Graph, level: &ModulePath) -> Vec<String> {
        let apart = |item: &&Exposed| {
            let Some((low, high)) = item.range.filter(|range| is_span(*range)) else {
                return false;
            };
            let further_in = self.item_range(graph, level, &item.name).map(|item| item.ends);
            further_in.is_some_and(|(min, max)| !is_span((low.max(min), high.min(max))))
        };
        let items = self.surface_items(level).iter().filter(apart);
        items.map(|item| item.name.clone()).collect()
    }

    /// The value to set on the item called `name` on the surface of `level`
    /// once its new range is committed: the nearest one inside its range and
    /// those of the surfaces around it. `None` when it is inside, and no MIDI
    /// control can have moved it since. The caller runs
    /// [`kudelma_core::Controller::sync_midi`] first, so that the graph has the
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
}
