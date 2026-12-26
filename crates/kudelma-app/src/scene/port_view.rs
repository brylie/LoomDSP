//! A port's row on a tile: its label, its hover text, and its signal.

use super::{append_width, signal_role, signal_shape};
use kudelma_canvas::{HoverText, PortView};
use kudelma_core::{ModuleDescriptor, PortSpec};

/// The tile's view of port `spec` of module `d` at these parameter values,
/// with its width hint. `label` is what the port is called now: an input's
/// can follow a mode ([`ModuleDescriptor::input_label`]).
pub(super) fn port_view(
    label: &str,
    spec: &PortSpec,
    d: &ModuleDescriptor,
    params: &[f32],
    width: kudelma_core::Width,
) -> PortView {
    // A range that follows a choice reads the held choice's span (ADR-0095).
    let (min, max) = spec.range_at(d, params);
    let mut hover = HoverText::new(
        label,
        &format!("{} Usually {min} to {max}.", spec.description),
        spec.name,
    );
    append_width(&mut hover, width);
    PortView {
        label: label.to_string(),
        hover,
        signal: signal_role(spec.signal),
        shape: signal_shape(spec.signal),
        badge: 0,
        follows_transport: None,
        unused: false,
    }
}

/// The index of each of module `d`'s outputs named in `names`, as an XY
/// pad's corners name them. The registry checked that each names an output.
pub(super) fn output_indexes<const N: usize>(d: &ModuleDescriptor, names: [&str; N]) -> [usize; N] {
    names.map(|name| {
        d.outputs
            .iter()
            .position(|port| port.name == name)
            .unwrap_or(usize::MAX)
    })
}
