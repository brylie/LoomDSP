//! Named links (ADR-0083): a Send and a Receive of one name, on one level
//! of the patch, are joined as a cable. The control thread joins them in a
//! wired copy of the graph before it compiles, so the compiler, the stereo
//! and voice inference, and the cable fades see only ordinary cables.

use crate::telemetry::PairProbe;
use crate::{Graph, InputRef, LinkEnd, ModuleId, Node, OutputRef, ProbeId, ProbeKind, ProbeTarget};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// What a Send or a Receive is joined to, for its tile and its spoken line
/// (routing.md, Send and receive, rule 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    /// A Send that is the Send of its name, with how many Receives on its
    /// level name it.
    Send {
        /// Its Receives.
        receives: usize,
    },
    /// A Send whose name another Send on its level, with a lower id, has.
    /// It carries nothing.
    SendTaken,
    /// A Receive joined to the Send of its name.
    Joined,
    /// A Receive with no Send of its name on its level. It outputs 0.
    NoSend,
    /// A Send or a Receive with an empty name. It joins nothing.
    NoName,
}

/// The Send each name names on each level: the one with the lowest id
/// (rule 4).
fn sends(graph: &Graph) -> BTreeMap<(&[u32], &str), ModuleId> {
    let mut sends = BTreeMap::new();
    for (id, node) in graph.nodes() {
        if node.descriptor.role.link() == Some(LinkEnd::Send)
            && let Some(name) = node.link_name()
        {
            sends.entry((node.scope(), name)).or_insert(id);
        }
    }
    sends
}

/// The Send a Receive is joined to, if any.
fn send_of(sends: &BTreeMap<(&[u32], &str), ModuleId>, node: &Node) -> Option<ModuleId> {
    if node.descriptor.role.link() != Some(LinkEnd::Receive) {
        return None;
    }
    sends.get(&(node.scope(), node.link_name()?)).copied()
}

/// The output a Receive plays: what feeds its Send, followed through a
/// Receive that feeds that Send (rule 6). `None` for a Receive with no
/// Send, a Send with nothing at its input, and a chain that comes back to
/// itself.
fn source_of(graph: &Graph, sends: &BTreeMap<(&[u32], &str), ModuleId>, receive: ModuleId) -> Option<OutputRef> {
    let mut seen = BTreeSet::new();
    let mut at = receive;
    loop {
        if !seen.insert(at) {
            return None;
        }
        let send = send_of(sends, graph.node(at)?)?;
        let from = graph.source_of(InputRef { module: send, port: 0 })?;
        let feeder = graph.node(from.module)?;
        if feeder.descriptor.role.link() == Some(LinkEnd::Receive) {
            at = from.module;
        } else {
            return Some(from);
        }
    }
}

/// The graph as the compiler sees it (rule 1): each cable and assignment
/// out of a Receive that plays something starts at what its Send plays,
/// and no cable goes into a Send. The graph itself, borrowed, when it holds no link.
/// Each Receive that plays something, with the output it plays. One that
/// plays nothing keeps its cables, runs, and outputs 0 (rule 5).
pub(crate) fn joined(graph: &Graph) -> BTreeMap<ModuleId, OutputRef> {
    let sends = sends(graph);
    graph
        .nodes()
        .filter_map(|(id, _)| Some((id, source_of(graph, &sends, id)?)))
        .collect()
}

/// The probes and pairs as the wired copy reads them: one on a joined
/// Receive's output reads the output it plays, as a cable from it does, so
/// a probe or a cable's level there shows the signal (rule 1).
pub(crate) fn watched(
    graph: &Graph,
    probes: &BTreeMap<ProbeId, (ProbeTarget, ProbeKind)>,
    pairs: &BTreeMap<ProbeId, PairProbe>,
) -> (
    BTreeMap<ProbeId, (ProbeTarget, ProbeKind)>,
    BTreeMap<ProbeId, PairProbe>,
) {
    let joined = joined(graph);
    let output = |output: OutputRef| joined.get(&output.module).copied().unwrap_or(output);
    let probes = probes
        .iter()
        .map(|(&id, &(target, kind))| {
            let target = match target {
                ProbeTarget::Output(at) => ProbeTarget::Output(output(at)),
                other => other,
            };
            (id, (target, kind))
        })
        .collect();
    let pairs = pairs
        .iter()
        .map(|(&id, &pair)| {
            let pair = match pair {
                PairProbe::Ports { x, y, y_input } => PairProbe::Ports {
                    x: output(x),
                    y: output(y),
                    y_input,
                },
                // A state probe reads a module, not an output, so a link
                // leaves it as it is.
                state @ PairProbe::State(_) => state,
            };
            (id, pair)
        })
        .collect();
    (probes, pairs)
}

pub(crate) fn wired(graph: &Graph) -> Cow<'_, Graph> {
    let has_links = graph.nodes().any(|(_, node)| node.descriptor.role.link().is_some());
    if !has_links {
        return Cow::Borrowed(graph);
    }
    let joined = joined(graph);
    let is_send = |module: ModuleId| {
        graph
            .node(module)
            .is_some_and(|node| node.descriptor.role.link() == Some(LinkEnd::Send))
    };
    let mut wired = graph.clone();
    wired.cables = graph
        .cables
        .iter()
        .filter(|(to, _)| !is_send(to.module))
        .map(|(to, from)| (*to, joined.get(&from.module).copied().unwrap_or(*from)))
        .collect();
    for assignment in wired.assignments.values_mut() {
        if let Some(source) = joined.get(&assignment.source.module) {
            assignment.source = *source;
        }
    }
    Cow::Owned(wired)
}

impl Graph {
    /// The Receives joined to the Send `id`, in id order: those a rename of
    /// the Send takes with it (routing.md, Send and receive, rule 9). Empty
    /// for another module.
    pub fn receives_of(&self, id: ModuleId) -> Vec<ModuleId> {
        if self.node(id).and_then(|node| node.descriptor.role.link()) != Some(LinkEnd::Send) {
            return Vec::new();
        }
        let sends = sends(self);
        self.nodes()
            .filter(|(_, node)| send_of(&sends, node) == Some(id))
            .map(|(id, _)| id)
            .collect()
    }

    /// What the Send or Receive `id` is joined to (ADR-0083). `None` for
    /// another module, or one the graph does not hold.
    pub fn link_state(&self, id: ModuleId) -> Option<LinkState> {
        let node = self.node(id)?;
        let end = node.descriptor.role.link()?;
        let Some(name) = node.link_name() else {
            return Some(LinkState::NoName);
        };
        let sends = sends(self);
        Some(match end {
            LinkEnd::Send if sends.get(&(node.scope(), name)) != Some(&id) => LinkState::SendTaken,
            LinkEnd::Send => LinkState::Send {
                receives: self
                    .nodes()
                    .filter(|(_, other)| send_of(&sends, other) == Some(id))
                    .count(),
            },
            LinkEnd::Receive if send_of(&sends, node).is_some() => LinkState::Joined,
            LinkEnd::Receive => LinkState::NoSend,
        })
    }
}
