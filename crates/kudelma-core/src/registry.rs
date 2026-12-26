//! The set of module types available to patches.

use crate::descriptor::{Channels, ModuleDescriptor, ModuleRole, ParamMapping, ParamSpec, PortDefault};
use crate::error::KudelmaError;
use crate::role::RoleDescriptor;
use std::collections::{BTreeMap, BTreeSet};

/// A parsed `"id@version"` module kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleKind {
    /// Module ID, for example `"core.osc.oscillator"`.
    pub id: String,
    /// Version number.
    pub version: u32,
}

impl ModuleKind {
    /// Parses `"id@version"`. A missing version means version 1.
    pub fn parse(kind: &str) -> Result<Self, KudelmaError> {
        match kind.rsplit_once('@') {
            Some((id, version)) => {
                let version = version
                    .parse()
                    .map_err(|_| KudelmaError::InvalidKind(kind.to_string()))?;
                if id.is_empty() {
                    return Err(KudelmaError::InvalidKind(kind.to_string()));
                }
                Ok(Self {
                    id: id.to_string(),
                    version,
                })
            }
            None if !kind.is_empty() => Ok(Self {
                id: kind.to_string(),
                version: 1,
            }),
            None => Err(KudelmaError::InvalidKind(kind.to_string())),
        }
    }
}

/// Something to fix in a registered module that does not stop it from
/// loading, such as a port with no description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryNote {
    /// Module ID.
    pub module: &'static str,
    /// What to fix.
    pub message: String,
}

impl std::fmt::Display for RegistryNote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.module, self.message)
    }
}

/// Module types by stable ID.
#[derive(Debug, Default)]
pub struct Registry {
    modules: BTreeMap<&'static str, &'static ModuleDescriptor>,
    /// Roles by id: the ones registered on their own and the ones a module
    /// declares (sub-patches.md, Roles).
    roles: BTreeMap<&'static str, &'static RoleDescriptor>,
    /// Modules the editor adds itself and never offers to the player, such
    /// as the swap fade. They are registered like any module, so the file
    /// and the engine know them, but the browser and the help pages leave
    /// them out.
    internal: BTreeSet<&'static str>,
    notes: Vec<RegistryNote>,
}

impl Registry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a module type. Fails on duplicate IDs or invalid descriptors.
    ///
    /// A port or parameter with no label or description does not stop the
    /// module from loading: it adds a note to [`Registry::notes`]. *Why:*
    /// missing help text is worth fixing, but not worth refusing a patch.
    pub fn register(&mut self, descriptor: &'static ModuleDescriptor) -> Result<(), KudelmaError> {
        let invalid = |reason: &str| KudelmaError::InvalidDescriptor {
            id: descriptor.id.to_string(),
            reason: reason.to_string(),
        };
        if descriptor.inputs.len() > 64 {
            return Err(invalid("more than 64 inputs"));
        }
        if descriptor.inputs.iter().chain(descriptor.outputs).any(|port| {
            matches!(port.range, crate::PortRange::Span(min, max) if !min.is_finite() || !max.is_finite() || min >= max)
        }) {
            return Err(invalid("a port range must have finite, increasing bounds"));
        }
        // A port range or value bounds that follow a choice (ADR-0095).
        let follows = |param: &str, count: usize, what: &str| -> Result<(), KudelmaError> {
            let choice = descriptor
                .params
                .iter()
                .find(|p| p.name == param)
                .ok_or_else(|| invalid(&format!("{what} follows `{param}`, which the module does not have")))?;
            if !choice.options.shapes_graph || choice.options.choices.is_empty() || choice.default != choice.min {
                return Err(invalid(&format!(
                    "{what} follows `{param}`, which must be a graph-shaping choice whose default is its first"
                )));
            }
            if choice.options.choices.len() != count {
                return Err(invalid(&format!("{what} needs one span for each choice of `{param}`")));
            }
            Ok(())
        };
        let increasing = |&(min, max): &(f32, f32)| min.is_finite() && max.is_finite() && min < max;
        for port in descriptor.inputs.iter().chain(descriptor.outputs) {
            if let crate::PortRange::PerChoice { param, spans } = port.range {
                follows(param, spans.len(), &format!("port `{}`", port.name))?;
                if !spans.iter().all(increasing) {
                    return Err(invalid("a port range must have finite, increasing bounds"));
                }
            }
        }
        for param in descriptor.params {
            if let Some(crate::BoundsPerChoice { param: choice, spans }) = param.options.bounds {
                follows(choice, spans.len(), &format!("parameter `{}`", param.name))?;
                // A choice with bounds of its own would resolve through
                // itself, so a chain or a loop is refused.
                if descriptor
                    .params
                    .iter()
                    .any(|other| other.name == choice && other.options.bounds.is_some())
                {
                    return Err(invalid(&format!(
                        "parameter `{}` follows `{choice}`, whose own bounds follow a choice",
                        param.name
                    )));
                }
                if !spans.iter().all(|span| {
                    increasing(span)
                        && span.0 >= param.min
                        && span.1 <= param.max
                        && (span.0..=span.1).contains(&param.default)
                }) {
                    return Err(invalid(&format!(
                        "parameter `{}`: each span must increase, lie inside its min and max, and hold its default",
                        param.name
                    )));
                }
            }
        }
        if descriptor
            .inputs
            .iter()
            .any(|port| matches!(port.default, PortDefault::Value(value) if !value.is_finite()))
        {
            return Err(invalid("an input default must be a finite number"));
        }
        // Own phase (oscillators.md, rule 8): only a phase input can stand
        // in for the module's own phase.
        if descriptor
            .inputs
            .iter()
            .any(|port| port.default == PortDefault::OwnPhase && port.signal != crate::SignalType::Phase)
        {
            return Err(invalid("only a phase input can default to the module's own phase"));
        }
        for param in descriptor.params {
            if param.options.shapes_graph && (!param.options.integer || param.is_transient()) {
                return Err(invalid(
                    "a graph-shaping parameter must be a non-transient whole number",
                ));
            }
            // Transient parameters (transient-params.md, rules 1 and 2): a
            // hold or a press, which starts in the safe "nothing" state.
            if param.is_transient() && !param.options.integer {
                return Err(invalid("a transient parameter must be a whole number"));
            }
            if param.options.unmodulated && param.options.choices.is_empty() {
                return Err(invalid("only a parameter with choice names can be unmodulated"));
            }
            if param.is_transient() && param.default != 0.0 {
                return Err(invalid("a transient parameter must default to 0"));
            }
            if param.options.mapping == ParamMapping::Logarithmic {
                if param.options.integer {
                    return Err(invalid("a whole-number parameter cannot be logarithmic"));
                }
                if param.min.is_nan() || param.min <= 0.0 {
                    return Err(invalid("a logarithmic parameter needs a minimum above 0"));
                }
            }
            if param.options.mapping == ParamMapping::Fader {
                if param.options.integer {
                    return Err(invalid("a whole-number parameter cannot be on a fader taper"));
                }
                if param.min != 0.0 {
                    return Err(invalid("a parameter on a fader taper needs a minimum of 0"));
                }
                if param.max.is_nan() || param.max <= 1.0 {
                    return Err(invalid("a parameter on a fader taper needs a maximum above 1"));
                }
                if !param.options.ranges.is_empty() {
                    return Err(invalid("a parameter on a fader taper cannot have control ranges"));
                }
            }
            if let ParamMapping::Decibels { floor } = param.options.mapping {
                if param.options.integer {
                    return Err(invalid("a whole-number parameter cannot be in decibels"));
                }
                if param.min != 0.0 {
                    return Err(invalid("a parameter in decibels needs a minimum of 0"));
                }
                if param.max.is_nan() || param.max <= 0.0 {
                    return Err(invalid("a parameter in decibels needs a maximum above 0"));
                }
                if !param.options.ranges.is_empty() {
                    return Err(invalid("a parameter in decibels cannot have control ranges"));
                }
                if !floor.is_finite() || floor >= kudelma_dsp::decibels::gain_to_db(param.max) {
                    return Err(invalid("a parameter in decibels needs a floor below its maximum"));
                }
            }
            if let ParamMapping::Time { floor } = param.options.mapping {
                if param.options.integer {
                    return Err(invalid("a whole-number parameter cannot be a time mapping"));
                }
                if param.min != 0.0 {
                    return Err(invalid("a time mapping needs a minimum of 0"));
                }
                if !param.options.ranges.is_empty() {
                    return Err(invalid("a time mapping cannot have control ranges"));
                }
                if !(floor.is_finite() && floor > 0.0 && param.max.is_finite() && floor < param.max) {
                    return Err(invalid("a time mapping needs a floor above 0 and below its maximum"));
                }
                // `clamp` turns NaN into the default, so the default must be
                // a value the snap keeps.
                if param.default != 0.0 && param.default < floor {
                    return Err(invalid("a time mapping needs a default of 0 or at least its floor"));
                }
            }
            if !param.min.is_finite() || !param.max.is_finite() || param.min > param.max {
                return Err(invalid(&format!(
                    "parameter `{}`: the minimum and maximum must be finite and in order",
                    param.name
                )));
            }
            if !(param.min..=param.max).contains(&param.default) {
                return Err(invalid(&format!(
                    "parameter `{}`: the default must be within its bounds",
                    param.name
                )));
            }
        }
        // Stereo rules (ADR-0020, stereo spec rule 5). An output cannot
        // downmix, and a module that handles stereo itself is never copied,
        // so a `PerChannel` input on it would never be honoured.
        if descriptor.outputs.iter().any(|port| port.channels == Channels::Downmix) {
            return Err(invalid("an output cannot be Downmix"));
        }
        check_voice_ports(descriptor).map_err(invalid)?;
        let has_stereo_port = descriptor
            .inputs
            .iter()
            .chain(descriptor.outputs)
            .any(|port| port.channels == Channels::Stereo);
        if has_stereo_port
            && descriptor
                .inputs
                .iter()
                .any(|port| port.channels == Channels::PerChannel)
        {
            return Err(invalid("a module with a Stereo port needs Downmix or Stereo inputs"));
        }
        descriptor.check_panel().map_err(|reason| invalid(&reason))?;
        // Scale awareness (TR-08, scale-and-tuning.md): one Patch or Own
        // setting, which recompiles when flipped, so only Patch adds the
        // follow edge.
        let scale_settings: Vec<&ParamSpec> = descriptor.params.iter().filter(|p| p.options.patch_scale).collect();
        if scale_settings.len() > 1 {
            return Err(invalid("a module has at most one Patch or Own scale setting"));
        }
        if let Some(param) = scale_settings.first() {
            if !param.options.integer
                || !param.options.shapes_graph
                || param.min != 0.0
                || param.max != 1.0
                || param.default != 0.0
                || param.options.choices != ["Patch", "Own"]
            {
                return Err(invalid(&format!(
                    "parameter `{}`: a scale setting must be a graph-shaping whole number with the choices Patch and Own, Patch by default",
                    param.name
                )));
            }
            if descriptor.role.is_scale() {
                return Err(invalid("the Scale and Tuning module cannot follow the patch scale"));
            }
        }
        if let Some((output, _)) = descriptor.role.scale() {
            if self.iter().any(|other| other.role.is_scale()) {
                return Err(invalid("only one Scale and Tuning type can be registered"));
            }
            // It runs as one (width.rs), so a PerChannel output is mono.
            if descriptor
                .outputs
                .get(output)
                .is_none_or(|port| port.channels != Channels::PerChannel)
            {
                return Err(invalid(
                    "the Scale and Tuning module needs a PerChannel active-scale output at the declared index",
                ));
            }
            if descriptor.inputs.iter().chain(descriptor.outputs).any(|port| {
                matches!(
                    port.channels,
                    Channels::Voices | Channels::FixedVoices(_) | Channels::Stereo
                )
            }) {
                return Err(invalid(
                    "the Scale and Tuning module cannot have Voices or Stereo ports",
                ));
            }
        }
        if let Some(run_input) = descriptor.role.transport_run_input() {
            if self.transport().is_some() {
                return Err(invalid("only one Transport type can be registered"));
            }
            #[expect(
                clippy::disallowed_methods,
                reason = "edge: the Transport role's run input, on any Transport type (ADR-0080)"
            )]
            let run = descriptor.input_index(crate::shared_names::RUN);
            if run != Some(run_input) || descriptor.inputs[run_input].signal != crate::SignalType::Gate {
                return Err(invalid("the Transport needs a Run gate input at the declared index"));
            }
        }
        match descriptor.role {
            ModuleRole::UnitDelay if descriptor.inputs.len() != 1 || descriptor.outputs.len() != 1 => {
                return Err(invalid("a unit delay needs exactly one input and one output"));
            }
            ModuleRole::AudioOutput(_)
                if descriptor.inputs.len() != 1
                    || descriptor.inputs[0].channels != Channels::Stereo
                    || !descriptor.outputs.is_empty() =>
            {
                return Err(invalid("an audio output needs one stereo input and no outputs"));
            }
            ModuleRole::Link { end, .. } => {
                let (inputs, outputs) = match end {
                    crate::LinkEnd::Send => (1, 0),
                    crate::LinkEnd::Receive => (0, 1),
                };
                if descriptor.inputs.len() != inputs || descriptor.outputs.len() != outputs {
                    return Err(invalid(
                        "a Send needs one input and no outputs, and a Receive no inputs and one output",
                    ));
                }
                if !matches!(
                    descriptor.data.first().map(|slot| slot.kind),
                    Some(crate::DataKind::Text(_))
                ) {
                    return Err(invalid("a link's first data slot must be a text slot, its name"));
                }
            }
            _ => {}
        }
        // The compiler binds input defaults only for DSP modules. On a unit
        // delay or an audio output, an unconnected input reads 0, so any
        // other default would be accepted and then silently ignored.
        if matches!(descriptor.role, ModuleRole::UnitDelay | ModuleRole::AudioOutput(_))
            && let Some(port) = descriptor
                .inputs
                .iter()
                .find(|port| port.default != PortDefault::Value(0.0))
        {
            return Err(invalid(&format!(
                "input \"{}\" has a default that the engine ignores: only DSP modules can have a non-zero or transport default",
                port.name
            )));
        }
        // A role with no factory (a unit delay, a plain audio output) is run
        // by the engine itself, with no instance. Parameters, display values
        // and data slots all reach a module through its instance, so on
        // such a role they would load and then do nothing.
        if descriptor.role.factory().is_none() {
            if !descriptor.params.is_empty() || !descriptor.displays.is_empty() {
                return Err(invalid(
                    "a module the engine runs itself takes no parameters and shows no display values",
                ));
            }
            // Data slots (module-data.md).
            if !descriptor.data.is_empty() {
                return Err(invalid("only DSP modules can have data slots"));
            }
        }
        if descriptor.data.len() > crate::MAX_DATA_SLOTS {
            return Err(invalid("too many data slots"));
        }
        for (i, slot) in descriptor.data.iter().enumerate() {
            if let Some(reason) = slot.problem() {
                return Err(invalid(reason));
            }
            if descriptor.data[..i].iter().any(|other| other.name == slot.name) {
                return Err(invalid(&format!("data slot `{}` is declared twice", slot.name)));
            }
        }
        for (i, fills) in descriptor.roles.iter().enumerate() {
            fills.check(descriptor).map_err(|reason| invalid(&reason))?;
            let same_id_elsewhere = descriptor.roles[..i]
                .iter()
                .any(|other| other.role.id == fills.role.id && !std::ptr::eq(other.role, fills.role));
            if same_id_elsewhere
                || self
                    .roles
                    .get(fills.role.id)
                    .is_some_and(|known| !std::ptr::eq(*known, fills.role))
            {
                return Err(invalid(&format!(
                    "role {} is registered twice under one id",
                    fills.role.id
                )));
            }
        }
        if self.modules.contains_key(descriptor.id) {
            return Err(invalid("duplicate module ID"));
        }
        // Only an accepted module registers its roles.
        for fills in descriptor.roles {
            self.register_role(fills.role)?;
        }
        self.modules.insert(descriptor.id, descriptor);
        self.notes
            .extend(descriptor.undocumented().into_iter().map(|missing| RegistryNote {
                module: descriptor.id,
                message: missing.to_string(),
            }));
        Ok(())
    }

    /// Adds a module the editor uses itself and never offers to the player
    /// ([`Registry::is_internal`]). Checked and looked up like any module.
    pub fn register_internal(&mut self, descriptor: &'static ModuleDescriptor) -> Result<(), KudelmaError> {
        self.register(descriptor)?;
        self.internal.insert(descriptor.id);
        Ok(())
    }

    /// True for a module added with [`Registry::register_internal`].
    pub fn is_internal(&self, id: &str) -> bool {
        self.internal.contains(id)
    }

    /// The registered modules a player may add: every module that is not
    /// internal, sorted by id.
    pub fn browsable(&self) -> impl Iterator<Item = &'static ModuleDescriptor> + '_ {
        self.iter().filter(|d| !self.is_internal(d.id))
    }

    /// The modules a list offers to add: the browsable ones that are not
    /// held back ([`ModuleDescriptor::is_held_back`]), sorted by id. A held
    /// module stays browsable, so its help still opens from a patch.
    pub fn offered(&self) -> impl Iterator<Item = &'static ModuleDescriptor> + '_ {
        self.browsable().filter(|d| !d.is_held_back())
    }

    /// Adds a role (sub-patches.md, Roles). A role a module declares is
    /// added when the module is. The same descriptor twice is fine; two
    /// descriptors under one id are refused, and so is a thru role without
    /// a required audio `in` and `out` (ADR-0043).
    pub fn register_role(&mut self, role: &'static RoleDescriptor) -> Result<(), KudelmaError> {
        if role.thru && !role.can_be_thru() {
            return Err(KudelmaError::InvalidDescriptor {
                id: role.id.to_string(),
                reason: "a thru role needs a required audio input `in` and output `out`".to_string(),
            });
        }
        match self.roles.get(role.id) {
            Some(known) if std::ptr::eq(*known, role) => Ok(()),
            Some(_) => Err(KudelmaError::InvalidDescriptor {
                id: role.id.to_string(),
                reason: "duplicate role ID".to_string(),
            }),
            None => {
                self.roles.insert(role.id, role);
                Ok(())
            }
        }
    }

    /// The role with this id.
    pub fn role(&self, id: &str) -> Option<&'static RoleDescriptor> {
        self.roles.get(id).copied()
    }

    /// Resolves a role's `"id@version"` kind string, as
    /// [`Registry::resolve`] does a module's: an older version resolves, a
    /// newer one than the registry knows is an error.
    pub fn resolve_role(&self, kind: &str) -> Result<&'static RoleDescriptor, KudelmaError> {
        let parsed = ModuleKind::parse(kind)?;
        let role = self
            .role(&parsed.id)
            .ok_or_else(|| KudelmaError::UnknownRole(kind.to_string()))?;
        if parsed.version > role.version {
            return Err(KudelmaError::UnsupportedRoleVersion {
                kind: kind.to_string(),
                supported: role.version,
            });
        }
        Ok(role)
    }

    /// Every registered role, sorted by id.
    pub fn roles(&self) -> impl Iterator<Item = &'static RoleDescriptor> + '_ {
        self.roles.values().copied()
    }

    /// The registered Transport type, if this registry offers one.
    pub fn transport(&self) -> Option<&'static ModuleDescriptor> {
        self.iter().find(|descriptor| descriptor.role.is_transport())
    }

    /// Identifies a Transport by its registered role, regardless of the
    /// file version. The built-in ID remains reserved even in a registry
    /// without the module, for patch-wide placeholder checks.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: resolves a module ID read from saved data (ADR-0080)"
    )]
    pub fn is_transport_kind(&self, kind: &str) -> bool {
        let id = kind.split('@').next().unwrap_or(kind);
        self.get(id).map_or(id == crate::TRANSPORT_MODULE, |descriptor| {
            descriptor.role.is_transport()
        })
    }

    /// Identifies the Scale and Tuning module by its registered role,
    /// regardless of the file version (`docs/design/scale-and-tuning.md`).
    /// The built-in ID remains reserved even in a registry without the
    /// module, as the Transport's does.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: resolves a module ID read from saved data (ADR-0080)"
    )]
    pub fn is_scale_kind(&self, kind: &str) -> bool {
        let id = kind.split('@').next().unwrap_or(kind);
        self.get(id)
            .map_or(id == crate::SCALE_MODULE, |descriptor| descriptor.role.is_scale())
    }

    /// The modules that declare the role `role_id`, sorted by id, internal
    /// ones left out.
    pub fn parts_of(&self, role_id: &str) -> Vec<&'static ModuleDescriptor> {
        self.browsable().filter(|d| d.fills(role_id).is_some()).collect()
    }

    /// The offered modules that fill a role, sorted by name, then id: what a
    /// slot's Swap menu lists.
    pub fn parts_by_name(&self, role_id: &str) -> Vec<&'static ModuleDescriptor> {
        self.parts_by_name_with(role_id, None)
    }

    /// As [`Self::parts_by_name`], with `now` in its place by name though it
    /// is held back: the part a slot has already stays in its menu.
    pub fn parts_by_name_with(&self, role_id: &str, now: Option<&ModuleDescriptor>) -> Vec<&'static ModuleDescriptor> {
        let mut parts = self.parts_of(role_id);
        parts.retain(|d| !d.is_held_back() || now.is_some_and(|now| now.id == d.id));
        parts.sort_by_key(|d| (d.name, d.id));
        parts
    }

    /// Notes about registered modules, in the order they were registered.
    /// `kudelma check` prints them.
    pub fn notes(&self) -> &[RegistryNote] {
        &self.notes
    }

    /// Looks up a module by ID.
    pub fn get(&self, id: &str) -> Option<&'static ModuleDescriptor> {
        self.modules.get(id).copied()
    }

    /// Resolves an `"id@version"` kind string.
    ///
    /// A patch saved with an older version still resolves (migrations are
    /// the patch loader's job). A newer version than the registry knows is
    /// an error.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: resolves a module ID read from saved data (ADR-0080)"
    )]
    pub fn resolve(&self, kind: &str) -> Result<&'static ModuleDescriptor, KudelmaError> {
        let parsed = ModuleKind::parse(kind)?;
        let descriptor = self
            .get(&parsed.id)
            .ok_or_else(|| KudelmaError::UnknownModuleKind(kind.to_string()))?;
        if parsed.version > descriptor.version {
            return Err(KudelmaError::UnsupportedModuleVersion {
                kind: kind.to_string(),
                supported: descriptor.version,
            });
        }
        Ok(descriptor)
    }

    /// All registered modules, sorted by ID.
    pub fn iter(&self) -> impl Iterator<Item = &'static ModuleDescriptor> + '_ {
        self.modules.values().copied()
    }

    /// Number of registered modules.
    pub fn len(&self) -> usize {
        self.modules.len()
    }

    /// True if no modules are registered.
    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }
}

#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod tests;

/// The rules for ports that carry voices (polyphony spec, rules 3 to 5 and
/// 12): where a fixed width may be and how wide, which modules may read or
/// hand out voices, and the `voices` parameter that sets a `Voices` output's
/// width. Gives the reason when `descriptor` breaks one.
fn check_voice_ports(descriptor: &ModuleDescriptor) -> Result<(), &'static str> {
    if descriptor
        .inputs
        .iter()
        .any(|port| matches!(port.channels, Channels::FixedVoices(_)))
    {
        return Err("an input cannot be FixedVoices");
    }
    let fixed = descriptor.outputs.iter().filter_map(|port| match port.channels {
        Channels::FixedVoices(voices) => Some(voices),
        Channels::PerChannel | Channels::Downmix | Channels::Stereo | Channels::Voices => None,
    });
    if fixed.clone().any(|voices| !(1..=16).contains(&voices)) {
        return Err("a FixedVoices output has 1 to 16 voices");
    }
    if fixed.clone().next().is_some()
        && descriptor
            .params
            .iter()
            .any(|param| param.name == crate::shared_names::VOICES)
    {
        return Err("a module with a FixedVoices output hands out no voices, so it has no voices parameter");
    }
    if descriptor.role.factory().is_none()
        && descriptor
            .inputs
            .iter()
            .chain(descriptor.outputs)
            .any(|port| port.channels.is_voices())
    {
        return Err("only DSP modules can own Voices ports");
    }
    if descriptor.outputs.iter().any(|port| port.channels == Channels::Voices)
        && !descriptor.params.iter().any(|param| {
            param.name == crate::shared_names::VOICES
                && param.options.integer
                && param.options.shapes_graph
                && param.min == 1.0
                && param.max == 16.0
        })
    {
        return Err("a Voices output needs a graph-shaping integer voices parameter from 1 to 16");
    }
    if descriptor
        .inputs
        .iter()
        .chain(descriptor.outputs)
        .any(|port| port.channels.is_voices())
        && descriptor
            .inputs
            .iter()
            .any(|port| !matches!(port.channels, Channels::Voices | Channels::Downmix))
    {
        return Err("a module with a Voices port needs Voices or Downmix inputs");
    }
    Ok(())
}
