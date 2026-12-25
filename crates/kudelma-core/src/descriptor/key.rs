//! Typed keys: a port, parameter, data slot, or display of one module type,
//! named through its descriptor and checked when the code is built
//! (ADR-0080).
//!
//! Code gets a key from the [`input!`](crate::input), [`output!`](crate::output),
//! [`param!`](crate::param), [`data!`](crate::data), and
//! [`display!`](crate::display) macros. Each one runs the lookup in a
//! `const` block, so a wrong name stops the build at that line. The lookup
//! functions themselves are on Clippy's `disallowed_methods` list, so code
//! cannot call them outside the macros, where they would run late and panic.

use super::{DataSlotSpec, DisplaySpec, ModuleDescriptor, ParamSpec, PortSpec, port_position, same_name};

macro_rules! key {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy)]
        pub struct $name {
            descriptor: &'static ModuleDescriptor,
            index: usize,
        }

        impl $name {
            /// The module type this key belongs to.
            pub const fn descriptor(self) -> &'static ModuleDescriptor {
                self.descriptor
            }

            /// The position in the descriptor's list. A `const fn`, so a
            /// module can keep it in a `const`.
            pub const fn index(self) -> usize {
                self.index
            }

            /// True when `descriptor` is the module type of this key: the
            /// same static, not only the same ID.
            pub fn is_of(self, descriptor: &ModuleDescriptor) -> bool {
                std::ptr::eq(self.descriptor, descriptor)
            }
        }

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                std::ptr::eq(self.descriptor, other.descriptor) && self.index == other.index
            }
        }

        impl Eq for $name {}
    };
}

key!(
    /// An input of one module type. Get one with [`input!`](crate::input).
    InputKey
);
key!(
    /// An output of one module type. Get one with [`output!`](crate::output).
    OutputKey
);
key!(
    /// A parameter of one module type. Get one with [`param!`](crate::param).
    ParamKey
);
key!(
    /// A data slot of one module type. Get one with [`data!`](crate::data).
    DataKey
);
key!(
    /// A display of one module type. Get one with [`display!`](crate::display).
    DisplayKey
);

/// The name each kind of key has in its descriptor.
macro_rules! named {
    ($name:ident, $list:ident, $spec:ty, $keys:ident) => {
        impl $name {
            /// The spec this key names.
            pub fn spec(self) -> &'static $spec {
                &self.descriptor.$list[self.index]
            }

            /// The stable name, as a patch file writes it.
            pub fn name(self) -> &'static str {
                self.spec().name
            }
        }

        /// Shows the module type and the name, `core.filter.multimode.cutoff`,
        /// not the whole descriptor.
        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                write!(f, "{}.{}", self.descriptor.id, self.name())
            }
        }

        /// Shows the stable name, for messages.
        impl core::fmt::Display for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.pad(self.name())
            }
        }

        impl ModuleDescriptor {
            /// Every key of this kind, in descriptor order: for code that
            /// visits each one, such as a check run over every module.
            pub fn $keys(&'static self) -> impl Iterator<Item = $name> {
                (0..self.$list.len()).map(move |index| $name {
                    descriptor: self,
                    index,
                })
            }
        }
    };
}

named!(InputKey, inputs, PortSpec, input_keys);
named!(OutputKey, outputs, PortSpec, output_keys);
named!(ParamKey, params, ParamSpec, param_keys);
named!(DataKey, data, DataSlotSpec, data_keys);
named!(DisplayKey, displays, DisplaySpec, display_keys);

impl ModuleDescriptor {
    /// The input with this name. Use [`input!`](crate::input), which runs
    /// this at compile time; a call anywhere else is refused by Clippy.
    ///
    /// # Panics
    ///
    /// When the module has no input of that name. In a `const` block the
    /// panic is a build error.
    pub const fn input_key(&'static self, name: &str) -> InputKey {
        match port_position(self.inputs, name) {
            Some(index) => InputKey {
                descriptor: self,
                index,
            },
            None => panic!("the module has no input of this name"),
        }
    }

    /// The output with this name. Use [`output!`](crate::output).
    ///
    /// # Panics
    ///
    /// When the module has no output of that name.
    pub const fn output_key(&'static self, name: &str) -> OutputKey {
        match port_position(self.outputs, name) {
            Some(index) => OutputKey {
                descriptor: self,
                index,
            },
            None => panic!("the module has no output of this name"),
        }
    }

    /// The parameter with this name. Use [`param!`](crate::param).
    ///
    /// # Panics
    ///
    /// When the module has no parameter of that name.
    pub const fn param_key(&'static self, name: &str) -> ParamKey {
        let mut index = 0;
        while index < self.params.len() {
            if same_name(self.params[index].name, name) {
                return ParamKey {
                    descriptor: self,
                    index,
                };
            }
            index += 1;
        }
        panic!("the module has no parameter of this name")
    }

    /// The data slot with this name. Use [`data!`](crate::data).
    ///
    /// # Panics
    ///
    /// When the module has no data slot of that name.
    pub const fn data_key(&'static self, name: &str) -> DataKey {
        let mut index = 0;
        while index < self.data.len() {
            if same_name(self.data[index].name, name) {
                return DataKey {
                    descriptor: self,
                    index,
                };
            }
            index += 1;
        }
        panic!("the module has no data slot of this name")
    }

    /// The display with this name. Use [`display!`](crate::display).
    ///
    /// # Panics
    ///
    /// When the module has no display of that name.
    pub const fn display_key(&'static self, name: &str) -> DisplayKey {
        let mut index = 0;
        while index < self.displays.len() {
            if same_name(self.displays[index].name, name) {
                return DisplayKey {
                    descriptor: self,
                    index,
                };
            }
            index += 1;
        }
        panic!("the module has no display of this name")
    }
}

/// The input `name` of module type `descriptor`, as an [`InputKey`]
/// (ADR-0080). The lookup runs when the code is built, so a wrong name is a
/// build error:
///
/// ```
/// # static SVF: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
/// #     id: "doc.svf", version: 1, name: "Multimode Filter", category: "Doc", family: kudelma_core::Family::FiltersAndEffects, description: "",
/// #     inputs: &[kudelma_core::PortSpec {
/// #         name: "in", label: "In", signal: kudelma_core::SignalType::Audio, description: "",
/// #         default: kudelma_core::PortDefault::Value(0.0), range: kudelma_core::PortRange::Signal,
/// #         channels: kudelma_core::Channels::Downmix,
/// #     }],
/// #     outputs: &[], params: &[], role: kudelma_core::ModuleRole::UnitDelay, panel: kudelma_core::Panel::EMPTY,
/// #     displays: &[], data: &[], roles: &[],
/// # };
/// const IN: kudelma_core::InputKey = kudelma_core::input!(SVF, "in");
/// assert_eq!(IN.index(), 0);
/// ```
///
/// ```compile_fail
/// # static SVF: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
/// #     id: "doc.svf", version: 1, name: "Multimode Filter", category: "Doc", family: kudelma_core::Family::FiltersAndEffects, description: "",
/// #     inputs: &[kudelma_core::PortSpec {
/// #         name: "in", label: "In", signal: kudelma_core::SignalType::Audio, description: "",
/// #         default: kudelma_core::PortDefault::Value(0.0), range: kudelma_core::PortRange::Signal,
/// #         channels: kudelma_core::Channels::Downmix,
/// #     }],
/// #     outputs: &[], params: &[], role: kudelma_core::ModuleRole::UnitDelay, panel: kudelma_core::Panel::EMPTY,
/// #     displays: &[], data: &[], roles: &[],
/// # };
/// let wrong = kudelma_core::input!(SVF, "nope");
/// ```
#[macro_export]
macro_rules! input {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: $crate::InputKey = $descriptor.input_key($name);
        KEY
    }};
}

/// The output `name` of module type `descriptor`, as an [`OutputKey`]
/// checked when the code is built (ADR-0080). See [`input!`].
#[macro_export]
macro_rules! output {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: $crate::OutputKey = $descriptor.output_key($name);
        KEY
    }};
}

/// The parameter `name` of module type `descriptor`, as a [`ParamKey`]
/// checked when the code is built (ADR-0080). See [`input!`]. In a module:
/// `const CUTOFF: usize = param!(SVF, "cutoff").index();`.
#[macro_export]
macro_rules! param {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: $crate::ParamKey = $descriptor.param_key($name);
        KEY
    }};
}

/// The data slot `name` of module type `descriptor`, as a [`DataKey`]
/// checked when the code is built (ADR-0080). See [`input!`].
#[macro_export]
macro_rules! data {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: $crate::DataKey = $descriptor.data_key($name);
        KEY
    }};
}

/// The display `name` of module type `descriptor`, as a [`DisplayKey`]
/// checked when the code is built (ADR-0080). See [`input!`].
#[macro_export]
macro_rules! display {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: $crate::DisplayKey = $descriptor.display_key($name);
        KEY
    }};
}

/// The index of input `name` of module type `descriptor`, as a `usize`
/// checked when the code is built (ADR-0080). A module keeps one in a
/// `const`: `const IN: usize = input_index!(SVF, "in");`. The block holds no
/// reference to the descriptor, so a descriptor whose own fields read the
/// constant (a face, a panel) builds without a cycle.
#[macro_export]
macro_rules! input_index {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: usize = $descriptor.input_key($name).index();
        KEY
    }};
}

/// The index of output `name`, checked when the code is built (ADR-0080).
/// See [`input_index!`].
#[macro_export]
macro_rules! output_index {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: usize = $descriptor.output_key($name).index();
        KEY
    }};
}

/// The index of parameter `name`, checked when the code is built
/// (ADR-0080): `const CUTOFF: usize = param_index!(SVF, "cutoff");`. See
/// [`input_index!`].
#[macro_export]
macro_rules! param_index {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: usize = $descriptor.param_key($name).index();
        KEY
    }};
}

/// The index of data slot `name`, checked when the code is built
/// (ADR-0080). See [`input_index!`].
#[macro_export]
macro_rules! data_index {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: usize = $descriptor.data_key($name).index();
        KEY
    }};
}

/// The index of display `name`, checked when the code is built
/// (ADR-0080). See [`input_index!`].
#[macro_export]
macro_rules! display_index {
    ($descriptor:path, $name:literal) => {{
        // A named `const` item, not an inline `const { … }` block:
        // it is evaluated when the code is checked, so `cargo check`
        // and clippy stop at a wrong name too.
        #[expect(
            clippy::disallowed_methods,
            reason = "the macro checks a literal name when it builds (ADR-0080)"
        )]
        const KEY: usize = $descriptor.display_key($name).index();
        KEY
    }};
}
