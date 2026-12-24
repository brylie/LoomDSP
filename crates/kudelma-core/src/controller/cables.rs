//! Cables: one group of [`Controller`]'s methods.

use super::*;

/// # Cables
///
/// Connecting and disconnecting ports, and finding ports by name.
/// Cable edits take effect at the next [`commit`](Controller::commit).
impl Controller {
    /// Connects an output to an input. Any cable already on that input is
    /// replaced and returned.
    pub fn connect(&mut self, from: OutputRef, to: InputRef) -> Result<Option<OutputRef>, KudelmaError> {
        self.check_output(from)?;
        self.check_input(to)?;
        self.mark_dirty();
        Ok(self.graph.cables.insert(to, from))
    }

    /// Connects output `output` of module `from` to input `input` of module
    /// `to`, by typed keys (ADR-0080). Fails with
    /// [`KudelmaError::WrongModuleType`] when a key belongs to another module
    /// type. Any cable already on that input is replaced and returned.
    pub fn connect_ports(
        &mut self,
        from: ModuleId,
        output: OutputKey,
        to: ModuleId,
        input: InputKey,
    ) -> Result<Option<OutputRef>, KudelmaError> {
        let from = self.output(from, output)?;
        let to = self.input(to, input)?;
        self.connect(from, to)
    }

    /// The output `key` of `module`, checked to be of the module's type
    /// (ADR-0080).
    pub fn output(&self, module: ModuleId, key: OutputKey) -> Result<OutputRef, KudelmaError> {
        self.check_key(module, key.descriptor(), "output")?;
        Ok(OutputRef {
            module,
            port: key.index(),
        })
    }

    /// The input `key` of `module`, checked to be of the module's type
    /// (ADR-0080).
    pub fn input(&self, module: ModuleId, key: InputKey) -> Result<InputRef, KudelmaError> {
        self.check_key(module, key.descriptor(), "input")?;
        Ok(InputRef {
            module,
            port: key.index(),
        })
    }

    /// Connects ports by name. An edge (ADR-0080): for names that come from
    /// outside the program. Code uses [`connect_ports`](Self::connect_ports).
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the by-name API, for names read from a patch file (ADR-0080)"
    )]
    pub fn connect_named(
        &mut self,
        from: ModuleId,
        output: &str,
        to: ModuleId,
        input: &str,
    ) -> Result<Option<OutputRef>, KudelmaError> {
        let from = self.output_ref(from, output)?;
        let to = self.input_ref(to, input)?;
        self.connect(from, to)
    }

    /// Removes the cable on an input. Returns where it came from.
    pub fn disconnect(&mut self, to: InputRef) -> Result<Option<OutputRef>, KudelmaError> {
        self.check_input(to)?;
        let removed = self.graph.cables.remove(&to);
        if removed.is_some() {
            self.mark_dirty();
        }
        Ok(removed)
    }

    /// Resolves an output port by name.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: looks up a name the caller read from data (ADR-0080)"
    )]
    pub fn output_ref(&self, module: ModuleId, name: &str) -> Result<OutputRef, KudelmaError> {
        let node = self.node(module)?;
        let port = node.output_index(name).ok_or_else(|| KudelmaError::NoSuchPort {
            module,
            direction: "output",
            port: name.to_string(),
        })?;
        Ok(OutputRef { module, port })
    }

    /// Resolves an input port by name.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: looks up a name the caller read from data (ADR-0080)"
    )]
    pub fn input_ref(&self, module: ModuleId, name: &str) -> Result<InputRef, KudelmaError> {
        let node = self.node(module)?;
        let port = node.input_index(name).ok_or_else(|| KudelmaError::NoSuchPort {
            module,
            direction: "input",
            port: name.to_string(),
        })?;
        Ok(InputRef { module, port })
    }
}
