//! What a patch's top level shows: its tiles, and the pairs of tiles that
//! are connected. Where the canvas has them does not matter here: the
//! picture has a layout of its own.

use kudelma_core::{Controller, Graph, ModuleId, ModuleNames, ModuleRole, Node, OutputRef, SignalType};
use kudelma_patch::hierarchy::behind::Behind;
use kudelma_patch::hierarchy::{Hidden, ModuleNumbers};
use kudelma_patch::{Direction, Hierarchy, ModulePath, PreparedPatch, Tile};
use kudelma_style::{Icon, SignalRole, Style};
use std::collections::BTreeMap;

/// What a tile's square shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileIcon {
    /// The own icon of the module with this ID, which has no version, and
    /// for a module with an icon for each choice of a parameter, the choice
    /// that is set, such as "Saw" (ADR-0110).
    Module(&'static str, Option<&'static str>),
    /// The one icon of every sub-patch.
    SubPatch,
    /// A module this build does not have.
    Unknown,
    /// A slot with nothing in it.
    Empty,
}

impl TileIcon {
    /// The icon of `node`, or a question mark's for a module this build does
    /// not have.
    fn of(node: &Node) -> Self {
        match node.unknown {
            None => Self::Module(node.descriptor.id, set_choice(node)),
            Some(_) => Self::Unknown,
        }
    }

    /// The icon of the module on tile `id` of a running patch as it is now:
    /// the module itself, or the one in a slot. `None` for a tile with no
    /// module behind it. An app that shows the level follows a choice with
    /// it, without reading the level again.
    pub fn now(controller: &Controller, hierarchy: &Hierarchy, id: u32) -> Option<Self> {
        let graph = controller.graph();
        let id = ModuleId(id);
        let node = graph.node(id).or_else(|| graph.node(hierarchy.part_of_slot(id)?))?;
        Some(Self::of(node))
    }

    /// The choice that picks it, as the player reads it.
    pub fn choice(self) -> Option<&'static str> {
        match self {
            Self::Module(_, choice) => choice,
            Self::SubPatch | Self::Unknown | Self::Empty => None,
        }
    }

    /// Its drawing. `None` for an empty slot, which has none.
    pub fn drawing(self, style: &Style) -> Option<Icon> {
        match self {
            Self::Module(id, choice) => Some(
                choice
                    .and_then(|choice| kudelma_style::choice_icon(id, choice))
                    .or_else(|| kudelma_style::module_icon(id))
                    .unwrap_or(style.icons.unknown),
            ),
            Self::SubPatch => Some(style.icons.sub_patch),
            Self::Unknown => Some(style.icons.unknown),
            Self::Empty => None,
        }
    }
}

/// The choice that picks `node`'s icon, as the player set it: modulation does
/// not count, since a picture shows how the patch is built.
fn set_choice(node: &Node) -> Option<&'static str> {
    let picks = kudelma_style::icon_param(node.descriptor.id)?;
    let mut params = node.descriptor.params.iter().zip(&node.params);
    let (spec, value) = params.find(|(spec, _)| spec.name == picks)?;
    spec.choice_name(*value)
}

/// The icon of `node`'s set choice, for a module whose icon follows one, such
/// as an Oscillator's Shape. `None` for any other (ADR-0110).
pub fn set_choice_icon(node: &Node) -> Option<Icon> {
    kudelma_style::choice_icon(node.descriptor.id, set_choice(node)?)
}

/// One tile of the level.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelTile {
    /// Its module's ID in the running graph.
    pub id: u32,
    /// Its name, without the number.
    pub name: String,
    /// The number that tells it from another module of its type.
    pub number: Option<u32>,
    /// What its square shows.
    pub icon: TileIcon,
    /// True where the sound or the signal leaves the level: an audio output
    /// and a Sub-patch Output.
    pub sink: bool,
    /// True for a sub-patch.
    pub sub_patch: bool,
}

impl LevelTile {
    /// The whole name, such as "Filter" or "Envelope 5", with the choice its
    /// icon shows in brackets, such as "Oscillator 3 (Saw)". Brackets and no
    /// comma, since the words list names.
    pub fn title(&self) -> String {
        let name = match self.number {
            Some(number) => format!("{} {number}", self.name),
            None => self.name.clone(),
        };
        match self.icon.choice() {
            Some(choice) => format!("{name} ({choice})"),
            None => name,
        }
    }
}

/// What connects two tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkKind {
    /// Cables, of the first one's signal.
    Cable {
        /// True when any of them carries stereo.
        stereo: bool,
    },
    /// Modulation.
    Modulation {
        /// True when any of it is on.
        enabled: bool,
    },
}

/// A pair of connected tiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    /// The source tile.
    pub from: u32,
    /// The target tile.
    pub to: u32,
    /// What connects them.
    pub kind: LinkKind,
    /// The signal of the source, which colours a cable.
    pub signal: SignalRole,
}

/// One level of a patch, the top one unless it says otherwise.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Level {
    /// Its tiles, by ID.
    pub tiles: Vec<LevelTile>,
    /// One link per pair of tiles joined by cables, then one per pair
    /// joined by modulation, each in the order of their IDs.
    pub links: Vec<Link>,
}

/// Reads the facts one level's tiles and links come from.
struct Reader<'a> {
    controller: &'a Controller,
    graph: &'a Graph,
    hierarchy: &'a Hierarchy,
    hidden: Hidden<'a>,
    behind: Behind<'a>,
    level: ModulePath,
}

impl Level {
    /// Reads the top level of a prepared patch.
    pub fn new(prepared: &PreparedPatch) -> Self {
        Self::of(&prepared.parts.controller, &prepared.hierarchy, ModulePath::root())
    }

    /// Reads the level `level` of a running patch: the one the app shows,
    /// for icons view (zoom-to-icons.md).
    pub fn of(controller: &Controller, hierarchy: &Hierarchy, level: ModulePath) -> Self {
        let graph = controller.graph();
        let reader = Reader {
            controller,
            graph,
            hierarchy,
            hidden: hierarchy.hidden(),
            behind: Behind::new(hierarchy, graph),
            level,
        };
        Self {
            tiles: reader.tiles(),
            links: reader.links(),
        }
    }
}

impl Reader<'_> {
    /// Every tile the level shows, by ID.
    fn tiles(&self) -> Vec<LevelTile> {
        let names = ModuleNumbers::new(self.graph, self.hierarchy);
        let mut tiles: Vec<LevelTile> = Vec::new();
        for (id, node) in self.graph.nodes() {
            if self.hierarchy.level_of(id) != self.level || self.hidden.contains(id) {
                continue;
            }
            let (name, number) = names.parts(id);
            tiles.push(LevelTile {
                id: id.0,
                name,
                number,
                icon: TileIcon::of(node),
                sink: matches!(node.descriptor.role, ModuleRole::AudioOutput(_)),
                sub_patch: false,
            });
        }
        for (id, tile) in self.hierarchy.structural_tiles(&self.level) {
            if !self.hidden.contains(id) && tile != Tile::Module {
                tiles.push(self.structural(id, &tile));
            }
        }
        tiles.sort_by_key(|tile| tile.id);
        tiles
    }

    /// A sub-patch's, a port's, or a slot's tile.
    #[expect(clippy::disallowed_methods, reason = "edge: reads a port tile's kind (ADR-0080)")]
    fn structural(&self, id: ModuleId, tile: &Tile) -> LevelTile {
        let icon = match tile {
            Tile::Instance(_) => TileIcon::SubPatch,
            Tile::Port(direction, _) => {
                let d = self.controller.registry().resolve(direction.kind());
                d.map_or(TileIcon::Unknown, |d| TileIcon::Module(d.id, None))
            }
            Tile::Slot(_) => match self.hierarchy.part_of_slot(id) {
                None => TileIcon::Empty,
                Some(part) => self.graph.node(part).map_or(TileIcon::SubPatch, TileIcon::of),
            },
            Tile::Module => TileIcon::Unknown,
        };
        LevelTile {
            id: id.0,
            name: self.hierarchy.tile_name(id).unwrap_or_default(),
            number: None,
            icon,
            sink: matches!(tile, Tile::Port(Direction::Output, _)),
            sub_patch: matches!(tile, Tile::Instance(_)),
        }
    }

    /// The tile an end of a cable is on, and its port's place there.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: reads the port names a patch saves (ADR-0080)"
    )]
    fn port(&self, (lid, name): &(u32, String), input: bool) -> Option<(u32, usize)> {
        let id = self.hierarchy.id_at(&self.level, *lid)?;
        let index = if let Some(node) = self.graph.node(id) {
            if input {
                node.input_index(name)
            } else {
                node.output_index(name)
            }
        } else {
            match self.hidden.tile(self.graph, id)? {
                Tile::Instance(_) => {
                    let (inputs, outputs) = self.hierarchy.instance_ports(id);
                    let ports = if input { inputs } else { outputs };
                    ports.iter().position(|(_, port)| port == name)
                }
                Tile::Slot(_) => {
                    let role = self.hierarchy.slot(id)?.role;
                    let ports = if input { role.inputs } else { role.outputs };
                    ports.iter().position(|port| port.name == name)
                }
                Tile::Port(direction, _) => (matches!(direction, Direction::Output) == input).then_some(0),
                Tile::Module => None,
            }
        };
        Some((id.0, index?))
    }

    /// The module output that a cable's source end stands for.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: reads the port names a patch saves (ADR-0080)"
    )]
    fn source(&self, end: &(u32, String)) -> Option<OutputRef> {
        let (module, name) = self.behind.source(&self.level, end)?;
        Some(OutputRef {
            module,
            port: self.graph.node(module)?.output_index(&name)?,
        })
    }

    /// The signal a cable's source end carries, as the canvas colours it.
    fn signal(&self, end: &(u32, String)) -> SignalRole {
        let slot = self.hierarchy.id_at(&self.level, end.0).and_then(|id| {
            let role = self.hierarchy.slot(id)?.role;
            role.outputs
                .iter()
                .find(|port| port.name == end.1)
                .map(|port| port.signal)
        });
        let signal = slot.or_else(|| {
            let source = self.source(end)?;
            let outputs = self.graph.node(source.module)?.descriptor.outputs;
            outputs.get(source.port).map(|port| port.signal)
        });
        match signal.unwrap_or(SignalType::Modulation) {
            SignalType::Audio => SignalRole::Audio,
            SignalType::Modulation => SignalRole::Modulation,
            SignalType::Pitch => SignalRole::Pitch,
            SignalType::Gate => SignalRole::Gate,
            SignalType::Phase => SignalRole::Phase,
        }
    }

    /// The pairs of connected tiles.
    fn links(&self) -> Vec<Link> {
        let mut cables: BTreeMap<(u32, u32), Link> = BTreeMap::new();
        for cable in self.hierarchy.level_cables(self.graph, &self.level) {
            let (Some((from, _)), Some((to, _))) = (self.port(&cable.from, false), self.port(&cable.to, true)) else {
                continue;
            };
            let report = self.controller.last_report();
            let wide = self
                .source(&cable.from)
                .is_some_and(|source| report.width(source).sides == 2);
            let link = cables.entry((from, to)).or_insert_with(|| Link {
                from,
                to,
                kind: LinkKind::Cable { stereo: false },
                signal: self.signal(&cable.from),
            });
            if let LinkKind::Cable { stereo } = &mut link.kind {
                *stereo |= wide;
            }
        }
        let mut modulation: BTreeMap<(u32, u32), Link> = BTreeMap::new();
        for (_, assignment, shown) in self.hierarchy.level_assignments(self.graph, &self.level) {
            let (Some((from, _)), Some(to)) = (
                self.port(&shown.source, false),
                self.hierarchy.id_at(&self.level, shown.target.0),
            ) else {
                continue;
            };
            let link = modulation.entry((from, to.0)).or_insert_with(|| Link {
                from,
                to: to.0,
                kind: LinkKind::Modulation { enabled: false },
                signal: self.signal(&shown.source),
            });
            if let LinkKind::Modulation { enabled } = &mut link.kind {
                *enabled |= assignment.enabled;
            }
        }
        cables.into_values().chain(modulation.into_values()).collect()
    }
}
