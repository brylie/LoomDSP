//! The second value of a control with two: an XY pad's or a range's,
//! worked out from its own parameter as the first is from its own.

use super::{LiveSource, PartValue, control_position};
use crate::modulation::Reach;
use kudelma_core::{Controller, ModuleId};

/// A module's parameter, by its index.
type Param = (ModuleId, usize);

/// The reach of every assignment on each parameter.
type Reaches = std::collections::BTreeMap<Param, Vec<Reach>>;

/// The second value of widget `w` of module `id`, an XY pad's or a range's,
/// worked out from its own parameter as the first is from its own: its
/// position and text, the reach of its assignments (only `dragged`'s while
/// one is dragged), and its live value while an assignment is on.
pub(super) fn second_value(
    controller: &Controller,
    (id, node, w): (ModuleId, &kudelma_core::Node, &kudelma_core::Widget),
    (reaches, dragged): (&Reaches, Option<&(Param, Reach)>),
    source: &mut LiveSource<'_>,
) -> Option<PartValue> {
    let q = node.descriptor.param_index(w.second()?)?;
    let spec = node.spec(q)?;
    let all = reaches.get(&(id, q)).map_or(&[][..], Vec::as_slice);
    let assigned = match dragged {
        Some((key, reach)) if *key == (id, q) => std::slice::from_ref(reach),
        _ => all,
    };
    let value = node.params[q];
    Some(PartValue {
        position: control_position(w.kind, &spec, value),
        text: crate::param::format(&spec, value),
        modulation: crate::modulation::mark(w.kind, &spec, value, assigned),
        live: all
            .iter()
            .any(|r| r.enabled)
            .then(|| source.position(controller, id, q))
            .flatten(),
    })
}
