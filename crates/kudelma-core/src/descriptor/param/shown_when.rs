//! When a parameter's control shows (ADR-0030).

/// A condition on one choice parameter of the same module, or on either of
/// two (ADR-0030; `docs/design/panels.md`, Hidden controls).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownWhen {
    /// The choice parameter's name.
    pub param: &'static str,
    /// The choices, by index from 0, under which the widget shows.
    pub choices: &'static [u32],
    /// A second choice parameter with its choices. The widget shows when
    /// either condition holds. Set with [`ParamSpec::or_when`](super::ParamSpec::or_when).
    pub or: Option<(&'static str, &'static [u32])>,
}

impl ShownWhen {
    /// A condition on one choice parameter.
    pub(crate) const fn new(param: &'static str, choices: &'static [u32]) -> Self {
        Self {
            param,
            choices,
            or: None,
        }
    }

    /// Each choice parameter it reads, with the choices that show the
    /// widget. Any one of them is enough.
    pub fn conditions(self) -> impl Iterator<Item = (&'static str, &'static [u32])> {
        std::iter::once((self.param, self.choices)).chain(self.or)
    }
}
