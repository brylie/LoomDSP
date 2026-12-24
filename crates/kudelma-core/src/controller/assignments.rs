//! Modulation assignments: one group of [`Controller`]'s methods.

use super::*;

/// # Modulation assignments
///
/// Adding, removing, and changing modulation assignments
/// (`docs/design/modulation.md`). Adding, removing, or retargeting one takes
/// effect at the next [`commit`](Controller::commit); depth, polarity, and the
/// enabled flag take effect at the next buffer.
impl Controller {
    /// Assigns an output to a parameter. Depth is clamped to -1..1.
    /// Takes effect on the next [`Controller::commit`].
    ///
    /// The new assignment follows the source output's polarity and starts
    /// enabled, with the given depth.
    pub fn add_assignment(
        &mut self,
        source: OutputRef,
        target: ModuleId,
        param: usize,
        depth: f32,
    ) -> Result<AssignmentId, KudelmaError> {
        self.add_assignment_with(Assignment {
            source,
            target,
            param,
            depth,
            polarity: None,
            enabled: true,
        })
    }

    /// Stages a complete modulation assignment, including its initial polarity
    /// and enabled state, for the next schedule commit.
    pub fn add_assignment_with(&mut self, assignment: Assignment) -> Result<AssignmentId, KudelmaError> {
        let id = AssignmentId(self.next_assignment);
        self.restore_assignment(id, assignment)?;
        Ok(id)
    }

    /// Puts an assignment back under its old id, for undo. The id must be
    /// free. Assignments on one parameter are summed in id order, so a
    /// restored assignment must keep its place in that order.
    /// Takes effect on the next [`Controller::commit`].
    pub fn restore_assignment(&mut self, id: AssignmentId, assignment: Assignment) -> Result<(), KudelmaError> {
        if self.graph.assignments.contains_key(&id) {
            return Err(KudelmaError::DuplicateAssignmentId(id));
        }
        self.check_output(assignment.source)?;
        self.check_modulation_target(assignment.target, assignment.param)?;
        self.next_assignment = self.next_assignment.max(id.0 + 1);
        self.graph.assignments.insert(
            id,
            Assignment {
                depth: clamp_depth(assignment.depth),
                ..assignment
            },
        );
        self.mark_dirty();
        Ok(())
    }

    /// Gives an assignment a fresh id, the next one, and keeps everything
    /// else about it: its endpoints, depth, polarity, and enabled state.
    /// Assignments on one parameter are summed in id order, so this moves
    /// it behind every other one. Only the graph changes, so it cannot
    /// fail on a full command queue; it takes effect on the next
    /// [`Controller::commit`].
    pub fn renumber_assignment(&mut self, id: AssignmentId) -> Result<AssignmentId, KudelmaError> {
        let assignment = self
            .graph
            .assignments
            .remove(&id)
            .ok_or(KudelmaError::UnknownAssignment(id))?;
        let fresh = AssignmentId(self.next_assignment);
        self.next_assignment += 1;
        self.graph.assignments.insert(fresh, assignment);
        self.mark_dirty();
        Ok(fresh)
    }

    /// Assigns output `output` of `source` to parameter `param` of `target`,
    /// by typed keys (ADR-0080). Fails with [`KudelmaError::WrongModuleType`]
    /// when a key belongs to another module type.
    pub fn assign(
        &mut self,
        source: ModuleId,
        output: OutputKey,
        target: ModuleId,
        param: ParamKey,
        depth: f32,
    ) -> Result<AssignmentId, KudelmaError> {
        let source = self.output(source, output)?;
        let param = self.param(target, param)?;
        self.add_assignment(source, target, param, depth)
    }

    /// Assigns an output to a parameter, both named. An edge (ADR-0080): for
    /// names that come from outside the program. Code uses
    /// [`assign`](Self::assign).
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the by-name API, for names read from a patch file (ADR-0080)"
    )]
    pub fn add_assignment_named(
        &mut self,
        source: ModuleId,
        output: &str,
        target: ModuleId,
        param: &str,
        depth: f32,
    ) -> Result<AssignmentId, KudelmaError> {
        let source = self.output_ref(source, output)?;
        let param = self.param_index(target, param)?;
        self.add_assignment(source, target, param, depth)
    }

    /// Removes one modulation assignment. Takes effect on the next commit.
    pub fn remove_assignment(&mut self, id: AssignmentId) -> Result<Assignment, KudelmaError> {
        let removed = self
            .graph
            .assignments
            .remove(&id)
            .ok_or(KudelmaError::UnknownAssignment(id))?;
        self.mark_dirty();
        Ok(removed)
    }

    /// Changes an assignment's endpoints without changing its id or place
    /// in the application order. The new graph takes effect on commit.
    pub fn retarget_assignment(
        &mut self,
        id: AssignmentId,
        source: OutputRef,
        target: ModuleId,
        param: usize,
    ) -> Result<(), KudelmaError> {
        self.graph.assignment(id).ok_or(KudelmaError::UnknownAssignment(id))?;
        self.check_output(source)?;
        self.check_modulation_target(target, param)?;
        let assignment = self.graph.assignments.get_mut(&id).expect("checked assignment");
        if (assignment.source, assignment.target, assignment.param) != (source, target, param) {
            assignment.source = source;
            assignment.target = target;
            assignment.param = param;
            self.mark_dirty();
        }
        Ok(())
    }

    /// Sets an assignment's depth, clamped to -1..1. Takes effect at the next
    /// buffer, without recompiling.
    pub fn set_assignment_depth(&mut self, id: AssignmentId, depth: f32) -> Result<f32, KudelmaError> {
        let depth = clamp_depth(depth);
        self.update_assignment(id, |a| a.depth = depth)?;
        Ok(depth)
    }

    /// Forces an assignment's polarity, or `None` to follow the source output.
    /// Takes effect at the next buffer, without recompiling.
    pub fn set_assignment_polarity(
        &mut self,
        id: AssignmentId,
        polarity: Option<Polarity>,
    ) -> Result<(), KudelmaError> {
        self.update_assignment(id, |a| a.polarity = polarity)
    }

    /// Turns an assignment on or off. The scheduling edge stays, so this does
    /// not recompile. Takes effect at the next buffer.
    pub fn set_assignment_enabled(&mut self, id: AssignmentId, enabled: bool) -> Result<(), KudelmaError> {
        self.update_assignment(id, |a| a.enabled = enabled)
    }

    /// Sends the changed assignment first, then writes the graph. A full
    /// queue then changes nothing, so the graph and the engine never
    /// disagree, as in [`Controller::set_params`].
    fn update_assignment(
        &mut self,
        id: AssignmentId,
        change: impl FnOnce(&mut Assignment),
    ) -> Result<(), KudelmaError> {
        let mut assignment = *self
            .graph
            .assignments
            .get(&id)
            .ok_or(KudelmaError::UnknownAssignment(id))?;
        change(&mut assignment);
        self.send(Command::UpdateAssignment {
            id,
            depth: assignment.depth,
            enabled: assignment.enabled,
            polarity: assignment.polarity,
        })?;
        self.graph.assignments.insert(id, assignment);
        Ok(())
    }
}

/// Clamps a modulation depth to -1..1. NaN becomes 0, which adds nothing.
fn clamp_depth(depth: f32) -> f32 {
    if depth.is_nan() { 0.0 } else { depth.clamp(-1.0, 1.0) }
}
