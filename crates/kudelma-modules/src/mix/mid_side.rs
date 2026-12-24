//! `core.mix.mid-side-split` and `core.mix.mid-side-join` (MT-MIX-03): a stereo
//! cable as its mid and side parts, and back. Spec: `docs/design/stereo.md`,
//! The stereo tool.

use super::stereo_port;
use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, Module, ModuleDescriptor, ModuleRole, Panel, PortIo, ProcessContext, input_index, output_index,
};

/// `core.mix.mid-side-split`: the mid and side parts of a stereo cable.
pub static MID_SIDE_SPLIT: ModuleDescriptor = ModuleDescriptor {
    id: "core.mix.mid-side-split",
    version: 1,
    name: "Mid/Side Split",
    category: "Mix",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Turns a stereo cable into its mid part, what both sides share, and its side part, how they differ.",
    inputs: &[stereo_port("in", "In", "The stereo signal to split.", Channels::Stereo)],
    outputs: &[
        stereo_port(
            "mid",
            "Mid",
            "Half the sum of the sides: the same mean a stereo cable downmixes to.",
            Channels::PerChannel,
        ),
        stereo_port(
            "side",
            "Side",
            "Half the difference of the sides, left minus right.",
            Channels::PerChannel,
        ),
    ],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(MidSideSplit)),
    panel: Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// A stateless mid and side splitter.
#[derive(Clone)]
struct MidSideSplit;

impl MidSideSplit {
    const IN: usize = input_index!(MID_SIDE_SPLIT, "in");
    const MID: usize = output_index!(MID_SIDE_SPLIT, "mid");
    const SIDE: usize = output_index!(MID_SIDE_SPLIT, "side");
}

const _: () = assert!(MidSideSplit::MID == 0 && MidSideSplit::SIDE == 1);

impl Module for MidSideSplit {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let [left, right] = io.stereo_input(Self::IN);
        let ([], [mid, side]) = io.split::<0, 2>();
        for i in 0..mid.len() {
            // Halved before they are added, so two finite sides never overflow.
            mid[i] = left[i] * 0.5 + right[i] * 0.5;
            side[i] = left[i] * 0.5 - right[i] * 0.5;
        }
    }
}

/// `core.mix.mid-side-join`: a stereo cable from its mid and side parts.
pub static MID_SIDE_JOIN: ModuleDescriptor = ModuleDescriptor {
    id: "core.mix.mid-side-join",
    version: 1,
    name: "Mid/Side Join",
    category: "Mix",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Makes a stereo cable from a mid part and a side part: left is mid plus side, right is mid minus side.",
    inputs: &[
        stereo_port(
            "mid",
            "Mid",
            "What both sides share, as Mid/Side Split gives it.",
            Channels::Downmix,
        ),
        stereo_port(
            "side",
            "Side",
            "How the sides differ, as Mid/Side Split gives it.",
            Channels::Downmix,
        ),
    ],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The stereo signal: mid plus side on the left, mid minus side on the right.",
        Channels::Stereo,
    )],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(MidSideJoin)),
    panel: Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// A stateless mid and side joiner.
#[derive(Clone)]
struct MidSideJoin;

impl MidSideJoin {
    const MID: usize = input_index!(MID_SIDE_JOIN, "mid");
    const SIDE: usize = input_index!(MID_SIDE_JOIN, "side");
    const OUT: usize = output_index!(MID_SIDE_JOIN, "out");
}

impl Module for MidSideJoin {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let [mid, _] = io.stereo_input(Self::MID);
        let [side, _] = io.stereo_input(Self::SIDE);
        let [out_left, out_right] = io.stereo_output(Self::OUT);
        for i in 0..mid.len() {
            let (left, right) = (mid[i] + side[i], mid[i] - side[i]);
            // A sum of finite parts that overflows holds at the largest
            // finite value (ADR-0037).
            let finite = mid[i].is_finite() && side[i].is_finite();
            out_left[i] = if finite { hold_finite(left) } else { left };
            out_right[i] = if finite { hold_finite(right) } else { right };
        }
    }
}
