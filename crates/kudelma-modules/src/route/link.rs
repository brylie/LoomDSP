//! Send and Receive (MT-ROUTE-05): a named link, joined as a cable by the
//! control thread before the graph compiles (ADR-0083, routing.md, Send and
//! receive). Neither module runs while joined. An unjoined Receive runs, and
//! outputs 0.

use kudelma_core::{
    Channels, DataDefault, DataKind, DataSlotSpec, LinkEnd, LinkState, Module, ModuleDescriptor, ModuleRole, Panel,
    PanelRead, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, StatusLine, TextSpec, Widget,
};

/// The most characters a link's name holds.
pub const MAX_NAME: usize = 32;

/// The name of a new Send or Receive, so a new pair joins at once.
const DEFAULT_NAME: &str = "send";

/// The name slot both ends have, first.
const fn name_slot(description: &'static str) -> DataSlotSpec {
    DataSlotSpec {
        name: "name",
        label: "Name",
        description,
        kind: DataKind::Text(TextSpec { max_chars: MAX_NAME }),
        saved: true,
        default: DataDefault::Text(DEFAULT_NAME),
        shown_when: None,
    }
}

/// `core.route.send`: gives its input to every Receive of its name.
pub static SEND: ModuleDescriptor = ModuleDescriptor {
    id: "core.route.send",
    version: 1,
    name: "Send",
    category: "Route",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Passes its input, with no cable, to every Receive of the same name on this level of the patch. \
                  The name is set in the inspector.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "The signal every Receive of this name plays.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[],
    params: &[],
    role: ModuleRole::Link {
        create: |_| Box::new(SendEnd),
        end: LinkEnd::Send,
    },
    panel: Panel::new(
        12,
        3,
        &[Widget::readout_text(0, 0, 12, "name", name_readout)
            .with_status(send_status)
            .captioned("Name")
            .high(3)],
    )
    .spoken(send_spoken),
    displays: &[],
    data: &[name_slot(
        "The name of the link, at most 32 characters. Every Receive of this name on this level plays the input.",
    )],
    roles: &[],
};

/// `core.route.receive`: plays the input of the Send of its name.
pub static RECEIVE: ModuleDescriptor = ModuleDescriptor {
    id: "core.route.receive",
    version: 1,
    name: "Receive",
    category: "Route",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Plays the input of the Send of the same name on this level of the patch, as a cable would. \
                  With no Send of its name, it outputs 0.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "What the Send of this name takes in. 0 with no Send of the name.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Link {
        create: |_| Box::new(ReceiveEnd),
        end: LinkEnd::Receive,
    },
    panel: Panel::new(
        12,
        3,
        &[Widget::readout_text(0, 0, 12, "name", name_readout)
            .with_status(receive_status)
            .captioned("Name")
            .high(3)],
    )
    .spoken(receive_spoken),
    displays: &[],
    data: &[name_slot(
        "The name of the Send to play, at most 32 characters, on this level of the patch.",
    )],
    roles: &[],
};

/// The link's name: the slot's text, or the default while the slot is at
/// its default.
fn name_of<'a>(read: &PanelRead<'a>) -> &'a str {
    read.data
        .first()
        .and_then(kudelma_core::SlotData::text)
        .unwrap_or(DEFAULT_NAME)
}

/// The readout of either end: its name, so the box always says what the
/// link is called (routing.md, Send and receive, rule 10).
pub(crate) fn name_readout(read: &PanelRead<'_>) -> String {
    match read.link {
        Some(LinkState::NoName) => String::new(),
        _ => name_of(read).to_string(),
    }
}

/// The Send's status line: how many Receives play it, in muted text, or
/// what is wrong, as a warning (rule 10).
pub(crate) fn send_status(read: &PanelRead<'_>) -> StatusLine {
    match read.link {
        Some(LinkState::NoName) => StatusLine::warning("No name"),
        Some(LinkState::SendTaken) => StatusLine::warning("Another Send uses this name"),
        Some(LinkState::Send { receives: 0 }) => StatusLine::warning("No Receive with this name"),
        Some(LinkState::Send { receives: 1 }) => StatusLine::note("1 Receive"),
        Some(LinkState::Send { receives }) => StatusLine::note(format!("{receives} Receives")),
        _ => StatusLine::default(),
    }
}

/// The Send's spoken line: its name, then how many Receives play it, or
/// what is wrong (rule 10).
pub(crate) fn send_spoken(read: &PanelRead<'_>) -> String {
    let name = name_of(read);
    match read.link {
        Some(LinkState::NoName) => "Send: no name".to_string(),
        Some(LinkState::Send { receives: 1 }) => format!("Send {name}: 1 receive"),
        Some(LinkState::Send { receives }) if receives > 1 => format!("Send {name}: {receives} receives"),
        _ => format!("Send {name}: {}", lower_first(&send_status(read).text)),
    }
}

/// The Receive's status line: "No Send with this name" while it has no
/// Send on its level, and nothing when joined, since its name already
/// says where it plays from (rule 10).
pub(crate) fn receive_status(read: &PanelRead<'_>) -> StatusLine {
    match read.link {
        Some(LinkState::NoName) => StatusLine::warning("No name"),
        Some(LinkState::NoSend) => StatusLine::warning("No Send with this name"),
        _ => StatusLine::default(),
    }
}

/// The Receive's spoken line: its name, then its status (rule 10).
pub(crate) fn receive_spoken(read: &PanelRead<'_>) -> String {
    match read.link {
        Some(LinkState::NoName) => "Receive: no name".to_string(),
        Some(LinkState::NoSend) => format!("Receive {}: {}", name_of(read), lower_first(&receive_status(read).text)),
        _ => format!("Receive {}", name_of(read)),
    }
}

/// `text` with its first letter in lower case, to follow a colon.
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_lowercase().chain(chars).collect())
}

/// A Send, which has no outputs, so it never feeds anything.
#[derive(Clone)]
struct SendEnd;

impl Module for SendEnd {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, _io: &mut PortIo<'_>) {}
}

/// A Receive runs only while no Send plays to it, so it outputs 0 (rule 5).
#[derive(Clone)]
struct ReceiveEnd;

impl ReceiveEnd {
    const OUT: usize = kudelma_core::output_index!(RECEIVE, "out");
}

impl Module for ReceiveEnd {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        io.output(Self::OUT).fill(0.0);
    }
}

#[cfg(test)]
mod tests;
