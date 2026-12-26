//! The checks each kind of face makes on its own drawing: the outputs,
//! inputs, displays, and parameters it names must exist and be read, and
//! its axes must be well formed (module-faces.md, A face as a panel
//! widget). `check_face` makes the checks every face shares.

use super::*;
use crate::{BarDraw, DataKind, WaveCycle};

impl ModuleDescriptor {
    /// Checks what `face`'s kind of drawing needs of this module, and
    /// gives the first problem found.
    pub(super) fn check_face_draws(&self, face: &FaceSpec) -> Result<(), String> {
        match face.draws {
            FaceDraw::Transfer(_) => self.check_transfer_draw(face)?,
            FaceDraw::Bar(_) => self.check_bar_draw(face)?,
            FaceDraw::Lamps(_) => self.check_lamps_draw(face)?,
            FaceDraw::Fork(_) => self.check_fork_draw(face)?,
            FaceDraw::TimeTrace(draw) => draw.check(self, face)?,
            FaceDraw::Split(draw) => draw.check(self, face)?,
            FaceDraw::Slopes(draw) => draw.check(self, face)?,
            FaceDraw::Sweep(draw) => draw.check(self, face)?,
            FaceDraw::StateSpace(draw) => draw.check(self, face)?,
            FaceDraw::Splits(draw) => draw.check(self, face)?,
            FaceDraw::Waveform(_) => self.check_waveform_draw(face)?,
            FaceDraw::Contour(_) => self.check_contour_draw(face)?,
            FaceDraw::Notes(_) => self.check_notes_draw(face)?,
            FaceDraw::Body { .. } => self.check_body_draw(face)?,
            FaceDraw::Fan(draw) => {
                if self.param_index(draw.amount).is_none() {
                    return Err(format!("a voice fan spreads by `{}`: no such parameter", draw.amount));
                }
                let one = matches!(face.handles, [h] if h.along == draw.amount && h.across.is_none() && !h.level);
                if !one {
                    return Err(format!("a voice fan has one handle, on `{}`", draw.amount));
                }
            }
            FaceDraw::Voices(draw) => {
                if draw.words == 0 || draw.words > crate::MAX_READOUT {
                    return Err(format!(
                        "voice cells read 1 to {} words, not {}",
                        crate::MAX_READOUT,
                        draw.words
                    ));
                }
                if !face.handles.is_empty() {
                    return Err("voice cells have no handles: the voices come from inputs".to_string());
                }
            }
            FaceDraw::Parts(draw) => self.check_parts_draw(face, draw)?,
            FaceDraw::Slice(draw) => self.check_slice_draw(face, &draw)?,
            FaceDraw::Stems(draw) => self.check_stems_draw(face, &draw)?,
            FaceDraw::Chain { words, .. } => {
                if words == 0 || words > crate::MAX_READOUT {
                    return Err(format!(
                        "a chain face reads 1 to {} words, not {words}",
                        crate::MAX_READOUT
                    ));
                }
                if !face.handles.is_empty() {
                    return Err("a chain face has no handles: its table is learned".to_string());
                }
            }
            FaceDraw::Rows(draw) => self.check_rows_draw(face, draw)?,
            FaceDraw::ChordKeys {
                words, widens, root, ..
            } => {
                if self.input_index(root).is_none() {
                    return Err(format!("a chord keyboard's root `{root}`: no such input"));
                }
                if let Some(name) = widens.iter().find(|name| self.param_index(name).is_none()) {
                    return Err(format!("a chord keyboard widens with `{name}`: no such parameter"));
                }
                if words == 0 || words > crate::MAX_READOUT {
                    return Err(format!(
                        "a chord keyboard reads 1 to {} words, not {words}",
                        crate::MAX_READOUT
                    ));
                }
                if !face.handles.is_empty() {
                    return Err("a chord keyboard has no handles: its controls set the chord".to_string());
                }
            }
            FaceDraw::ResponseCurve { responses, .. } => {
                if responses.is_empty() {
                    return Err("a response curve names at least one response".to_string());
                }
                if let Some(missing) = responses.iter().find(|r| !self.outputs.iter().any(|p| p.name == **r)) {
                    return Err(format!("response `{missing}`: no such output"));
                }
            }
            FaceDraw::Measured { output } => {
                if !self.outputs.iter().any(|p| p.name == output) {
                    return Err(format!("measures `{output}`: no such output"));
                }
            }
            FaceDraw::NumberLine { form } => {
                if let Some(missing) = form
                    .inputs()
                    .into_iter()
                    .find(|i| !self.inputs.iter().any(|p| p.name == *i))
                {
                    return Err(format!("draws input `{missing}`: no such input"));
                }
                if !self.outputs.iter().any(|p| p.name == form.output()) {
                    return Err(format!("draws output `{}`: no such output", form.output()));
                }
                if let crate::LineForm::Pitch(draw) = form
                    && let Some(slot) = draw
                        .own_scale
                        .filter(|slot| !self.data.iter().any(|data| data.name == *slot))
                {
                    return Err(format!("draws the scale in `{slot}`: no such data slot"));
                }
                if let Some(handle) = face.handles.iter().find(|h| h.across.is_some()) {
                    return Err(format!(
                        "handle on `{}`: a number line's handles have one axis",
                        handle.along
                    ));
                }
            }
            FaceDraw::Taps { .. } => self.check_taps_draw(face)?,
            FaceDraw::PhaseRing { form } => {
                if let Some(input) = form.input().filter(|i| !self.inputs.iter().any(|p| p.name == *i)) {
                    return Err(format!("ring on input `{input}`: no such input"));
                }
                if let Some(gate) = form.running().filter(|g| !self.outputs.iter().any(|p| p.name == *g)) {
                    return Err(format!("ring that runs with `{gate}`: no such output"));
                }
                if let Some(output) = form
                    .outputs()
                    .into_iter()
                    .find(|o| !self.outputs.iter().any(|p| p.name == *o))
                {
                    return Err(format!("ring on output `{output}`: no such output"));
                }
                if let Some(read) = form.reads().into_iter().find(|r| !face.reads.contains(r)) {
                    return Err(format!("a phase ring draws `{read}`, so it must read it"));
                }
                if let Some(handle) = face.handles.iter().find(|h| h.across.is_some()) {
                    return Err(format!(
                        "handle on `{}`: a phase ring's handles have one axis",
                        handle.along
                    ));
                }
            }
        }
        Ok(())
    }

    /// Checks a slice face: it reads the value that says it moves, and each
    /// handle is a time (module-faces.md, The slice form).
    fn check_slice_draw(&self, face: &FaceSpec, draw: &crate::SliceDraw) -> Result<(), String> {
        if !face.reads.contains(&draw.moving) {
            return Err(format!("a slice face moves by `{}`, so it must read it", draw.moving));
        }
        if face.handles.iter().any(|h| h.across.is_some() || h.level) {
            return Err("each handle of a slice face is a time, along the axis".to_string());
        }
        Ok(())
    }

    /// Checks a stems face: it reads what moves it, what it writes beside
    /// the readout is a parameter, and its one handle goes up and down
    /// (module-faces.md, The response curve's stems form).
    fn check_stems_draw(&self, face: &FaceSpec, draw: &crate::StemsDraw) -> Result<(), String> {
        for name in [draw.pitch, draw.moving] {
            if !face.reads.contains(&name) {
                return Err(format!("a stems face moves by `{name}`, so it must read it"));
            }
        }
        if let Some(missing) = draw.beside.iter().find(|name| self.param_index(name).is_none()) {
            return Err(format!("writes `{missing}` beside the readout: no such parameter"));
        }
        if !matches!(face.handles, [handle] if handle.level && handle.across.is_none()) {
            return Err("a stems face has one handle, up and down: how long the tones ring".to_string());
        }
        Ok(())
    }

    /// Checks a body face: it reads what it draws, its glow is a parameter,
    /// and it has one handle at most, on one axis (module-faces.md, The body
    /// form).
    fn check_body_draw(&self, face: &FaceSpec) -> Result<(), String> {
        let FaceDraw::Body {
            glow,
            swing,
            rings,
            rattle,
            moves,
            ..
        } = face.draws
        else {
            return Ok(());
        };
        for name in [Some(swing), Some(rings), rattle, moves].into_iter().flatten() {
            if !face.reads.contains(&name) {
                return Err(format!("a body face draws `{name}`, so it must read it"));
            }
        }
        if let Some(glow) = glow
            && self.param_index(glow).is_none()
        {
            return Err(format!("the body glows with `{glow}`: no such parameter"));
        }
        // One handle, on one axis: along the body, or a level, as a
        // hi-hat's top plate (module-faces.md, The body form).
        if face.handles.len() > 1 || face.handles.iter().any(|h| h.across.is_some()) {
            return Err("a body face has one handle at most, on one axis".to_string());
        }
        Ok(())
    }

    /// Checks a rows face: its words, no handles, the step it reads, and the
    /// whole-number parameter it counts its steps with.
    fn check_rows_draw(&self, face: &FaceSpec, draw: crate::RowsDraw) -> Result<(), String> {
        if draw.words == 0 || draw.words > crate::MAX_READOUT {
            return Err(format!(
                "a rows face reads 1 to {} words, not {}",
                crate::MAX_READOUT,
                draw.words
            ));
        }
        if !face.handles.is_empty() {
            return Err("a rows face has no handles: its rows are grown".to_string());
        }
        if !face.reads.contains(&draw.step) {
            return Err(format!("a rows face draws `{}`, so it must read it", draw.step));
        }
        let steps = self.param_index(draw.steps).map(|i| &self.params[i]);
        if !steps.is_some_and(|p| p.options.integer && p.min >= 1.0 && p.max <= super::super::ROW_STEPS as f32) {
            return Err(format!(
                "a rows face counts `{}`: no whole-number parameter from 1 to {}",
                draw.steps,
                super::super::ROW_STEPS
            ));
        }
        Ok(())
    }

    /// Checks a taps face: its time axis, the displays it reads, and its handles.
    fn check_taps_draw(&self, face: &FaceSpec) -> Result<(), String> {
        let FaceDraw::Taps {
            axis,
            follows_tempo,
            beats,
            edge,
            sweep,
            ..
        } = face.draws
        else {
            return Ok(());
        };
        if let Some(copy) = sweep
            .iter()
            .flat_map(|sweep| sweep.copies)
            .find(|copy| !face.reads.contains(copy))
        {
            return Err(format!("a taps face draws a copy from `{copy}`, so it must read it"));
        }
        if !(axis[0].is_finite() && axis[1].is_finite() && 0.0 < axis[0] && axis[0] < axis[1]) {
            return Err(format!("time axis {axis:?}: needs two positive ends, low then high"));
        }
        if beats && !follows_tempo {
            return Err("draws beat ticks, but does not follow the tempo".to_string());
        }
        if let Some(edge) = edge
            && !face.reads.contains(&edge)
        {
            return Err(format!("a taps face draws its edge from `{edge}`, so it must read it"));
        }
        if !face.reads.contains(&crate::shared_names::taps::TIME_NOW) {
            return Err("a taps face reads `time_now`, the time its band runs to".to_string());
        }
        for handle in face.handles {
            let spec = self.param_index(handle.along).map(|i| &self.params[i]);
            let in_seconds = spec.is_some_and(|s| s.unit == "s");
            let choice = spec.is_some_and(|s| !s.options.choices.is_empty());
            if handle.across.is_some() {
                return Err(format!(
                    "handle on `{}`: a taps face's handles have one axis",
                    handle.along
                ));
            }
            let swept = sweep.is_some_and(|sweep| sweep.depth == handle.along);
            if !(handle.level || in_seconds || choice || swept) {
                return Err(format!(
                    "handle on `{}`: a taps face's handle runs along a time in seconds, a placed choice, a sweep's depth, or a level",
                    handle.along
                ));
            }
        }
        self.check_choice_place(face)
    }

    /// Checks that a face which places choices has a handle on one.
    fn check_choice_place(&self, face: &FaceSpec) -> Result<(), String> {
        if face.choice_place().is_some()
            && !face.handles.iter().any(|h| {
                self.param_index(h.along)
                    .is_some_and(|i| !self.params[i].options.choices.is_empty())
            })
        {
            return Err("places choices, but no handle is on a choice".to_string());
        }
        Ok(())
    }

    /// Checks a note picture: each handle moves along time only, and its own
    /// scale is a pattern slot of the module.
    fn check_notes_draw(&self, face: &FaceSpec) -> Result<(), String> {
        let FaceDraw::Notes(draw) = face.draws else {
            return Ok(());
        };
        if let Some(handle) = face.handles.iter().find(|h| h.across.is_some() || h.level) {
            return Err(format!(
                "handle on `{}`: a note picture's handle moves along time only",
                handle.along
            ));
        }
        if draw.readout > crate::MAX_READOUT {
            return Err(format!(
                "a note picture reads at most {} words, not {}",
                crate::MAX_READOUT,
                draw.readout
            ));
        }
        if let Some(slot) = draw.own_scale
            && !self
                .data
                .iter()
                .any(|data| data.name == slot && matches!(data.kind, crate::DataKind::Pattern(_)))
        {
            return Err(format!("own scale in `{slot}`: no such pattern slot"));
        }
        self.check_choice_place(face)
    }

    /// Checks a contour face: its stages, the displays it reads, and its handles.
    fn check_contour_draw(&self, face: &FaceSpec) -> Result<(), String> {
        let FaceDraw::Contour(draw) = face.draws else {
            return Ok(());
        };
        if !face.reads.contains(&draw.place) {
            return Err(format!("a contour face draws `{}`, so it must read it", draw.place));
        }
        if let Some(level) = draw.level
            && self
                .display_index(level)
                .is_none_or(|i| self.displays[i].kind != DisplayKind::Level)
        {
            return Err(format!(
                "a contour face stands for `{level}`, which must be a level display"
            ));
        }
        if draw.parts.len() != face.handles.len() {
            return Err("a contour face names one stage for each handle".to_string());
        }
        for (handle, &part) in face.handles.iter().zip(draw.parts) {
            // The sustain moves its level up and down; every other
            // corner moves its time along the axis.
            let sustain = part == crate::descriptor::ContourPart::Sustain;
            let seconds = self
                .param_index(handle.along)
                .is_some_and(|i| self.params[i].unit == "s");
            if handle.across.is_some() || handle.level != sustain || !(sustain || seconds) {
                return Err(format!(
                    "handle on `{}`: a contour's sustain moves its level, and each other corner its time in seconds",
                    handle.along
                ));
            }
        }
        Ok(())
    }

    /// Checks a bar face: the displays it reads, and for a count of steps,
    /// its count parameter.
    fn check_bar_draw(&self, face: &FaceSpec) -> Result<(), String> {
        let FaceDraw::Bar(draw) = face.draws else {
            return Ok(());
        };
        let reads = match draw {
            BarDraw::Transport { place, running, .. } => [place, running],
            BarDraw::Steps { step, .. } => [step, step],
        };
        for name in reads {
            if !face.reads.contains(&name) {
                return Err(format!("a bar face draws `{name}`, so it must read it"));
            }
        }
        if let Some(beat) = draw.beat()
            && self
                .display_index(beat)
                .is_none_or(|i| self.displays[i].kind != DisplayKind::Trigger)
        {
            return Err(format!(
                "a bar face stands for `{beat}`, which must be a trigger display"
            ));
        }
        if let BarDraw::Steps { steps, .. } = draw
            && self
                .param_index(steps)
                .is_none_or(|i| !self.params[i].options.integer || self.params[i].min < 1.0)
        {
            return Err(format!("a bar face counts by `{steps}`, a whole number from 1"));
        }
        if let BarDraw::Steps { fires: Some(fires), .. } = draw
            && self
                .param_index(fires)
                .is_none_or(|i| !self.params[i].options.integer || self.params[i].min != 0.0)
        {
            return Err(format!("a bar face lets `{fires}` through, a whole number from 0"));
        }
        // The row's end is the count, and the pulse that goes through is its
        // own cell: nothing else on the row has a place to hold.
        let held = match draw {
            BarDraw::Transport { .. } => [None, None],
            BarDraw::Steps { steps, fires, .. } => [Some(steps), fires],
        };
        if let Some(handle) = face
            .handles
            .iter()
            .find(|h| h.level || h.across.is_some() || !held.contains(&Some(h.along)))
        {
            return Err(format!(
                "handle on `{}`: a bar face's handles are its count and the pulse it lets through, and the \
                 transport moves its own",
                handle.along
            ));
        }
        Ok(())
    }

    /// Checks a transfer face: its axis, the displays it draws, and its one-axis handles.
    fn check_transfer_draw(&self, face: &FaceSpec) -> Result<(), String> {
        let FaceDraw::Transfer(draw) = face.draws else {
            return Ok(());
        };
        let [low, high] = draw.range;
        if !(low.is_finite() && high.is_finite() && low < high) {
            return Err(format!("level axis {:?}: needs two ends, low then high", draw.range));
        }
        for name in draw.form.reads() {
            if !face.reads.contains(&name) {
                return Err(format!("a transfer face draws `{name}`, so it must read it"));
            }
        }
        if let Some(handle) = face.handles.iter().find(|h| h.across.is_some()) {
            return Err(format!(
                "handle on `{}`: a transfer face's handles have one axis",
                handle.along
            ));
        }
        Ok(())
    }

    /// A waveform face reads its phase, writes a voices display, captures
    /// from ports the module has, has an axis that runs up, and fills its
    /// row from one source (module-faces.md, The Waveform face).
    fn check_waveform_draw(&self, face: &FaceSpec) -> Result<(), String> {
        let FaceDraw::Waveform(draw) = face.draws else {
            return Ok(());
        };
        if let Some(read) = [draw.phase, draw.out]
            .into_iter()
            .flatten()
            .find(|read| !face.reads.contains(read))
        {
            return Err(format!("a waveform face draws `{read}`, so it must read it"));
        }
        if let Some(notes) = draw.notes
            && self
                .display_index(notes)
                .is_none_or(|i| self.displays[i].kind != DisplayKind::Voices)
        {
            return Err(format!(
                "a waveform face writes `{notes}`, which must be a voices display"
            ));
        }
        if let Some(capture) = draw.capture
            && (self.input_index(capture.input).is_none()
                || self.output_index(capture.phase).is_none()
                || self.output_index(capture.out).is_none())
        {
            return Err("a waveform face captures from ports the module has".to_string());
        }
        if let WaveCycle::Drawn(drawn) = draw.wave {
            let is_pattern = self
                .data_index(drawn.slot)
                .is_some_and(|slot| matches!(self.data[slot].kind, DataKind::Pattern(_)));
            if !is_pattern || drawn.steps == 0 || draw.phase.is_some() {
                return Err(format!(
                    "a waveform face draws `{}`, which must be a pattern slot, in at least one step and with no dot",
                    drawn.slot
                ));
            }
        }
        let [low, high] = draw.range;
        if !(low.is_finite() && high.is_finite() && low < high) {
            return Err("a waveform face's axis is finite and runs up".to_string());
        }
        if draw.words_left && (draw.words.is_none() || draw.notes.is_some() || draw.place.is_some()) {
            return Err("a waveform face's row starts with one text: its own words, which it must have".to_string());
        }
        self.check_wave_stack(face, draw.stack)
    }

    /// Checks a waveform face's stack of waves: its table is a wavetable
    /// slot, and its one handle is a level one on its position, which runs
    /// from 0 to 1.
    fn check_wave_stack(&self, face: &FaceSpec, stack: Option<crate::WaveStack>) -> Result<(), String> {
        let Some(stack) = stack else {
            return Ok(());
        };
        if !self.data.iter().any(|slot| {
            slot.name == stack.table && matches!(slot.kind, crate::DataKind::Buffer(limits) if limits.wavetable)
        }) {
            return Err(format!(
                "a stack of waves reads `{}`: no such wavetable slot",
                stack.table
            ));
        }
        if !self
            .params
            .iter()
            .any(|p| p.name == stack.position && p.min == 0.0 && p.max == 1.0)
        {
            return Err(format!(
                "a stack of waves is placed by `{}`: no such parameter from 0 to 1",
                stack.position
            ));
        }
        match face.handles {
            [handle] if handle.level && handle.along == stack.position => Ok(()),
            _ => Err("a stack of waves has one level handle, on its position".to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
