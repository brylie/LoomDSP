//! How a group of tokens is written: one declarative macro, [`group!`](crate::group!),
//! gives each group its struct and the visitor that walks it, from one
//! list of fields, so no field can be added without both
//! (visual-system.md, How the definition is built).
//!
//! Each field names its kind, and the kind picks the field's Rust type:
//!
//! | Written | Kind | Type |
//! |---|---|---|
//! | `name: Colour` | [`Kind::Colour`] | `Color` |
//! | `name: Size` (also `Spacing`, `Radius`, `Stroke`, `Rule`, `Ratio`, `Angle`) | that kind | `f32` |
//! | `name: Weight` | [`Kind::Weight`] | `Weight` |
//! | `name: Icon` | [`Kind::Icon`] | [`Icon`] |
//! | `name: (Other)` | a nested group | `Other` |
//! | `name: [Size; 2]` | a list, each item by its index | `[f32; 2]` |
//!
//! A list whose items have names is a nested group, so each item's path
//! carries its name (`swatches.base.red`).
//!
//! *Why a declarative macro and not a derive:* a derive needs a procedural
//! macro crate, which would be this crate's second dependency.

use loom_ui_core::{Color, Weight};

/// What a token is (visual-system.md, How the definition is built, the
/// kinds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A colour, with its alpha.
    Colour,
    /// A length at 100% zoom: a text size, a height, an offset, a blur.
    Size,
    /// Room between two things, or inside one: padding, a gap.
    Spacing,
    /// A corner radius.
    Radius,
    /// The width of a line that is a mark, which carries meaning.
    Stroke,
    /// The width of a line that only separates.
    Rule,
    /// A number with no unit: an opacity, a mix, a line height.
    Ratio,
    /// An angle, in radians.
    Angle,
    /// A text weight.
    Weight,
    /// An icon's path data.
    Icon,
}

/// An icon's path data: two strings, kind [`Kind::Icon`]. The family icons
/// and the warning triangles fill them ([#944]).
///
/// [#944]: https://github.com/brylie/LoomDSP/issues/944
pub type Icon = (&'static str, &'static str);

/// A token's value, as [`Style::visit`](crate::Style::visit) hands it out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    /// A colour.
    Colour(Color),
    /// A number of any of the number kinds.
    Number(f32),
    /// A text weight.
    Weight(Weight),
    /// An icon's path data.
    Icon(Icon),
}

impl Value {
    /// The colour, if this is one.
    pub fn colour(self) -> Option<Color> {
        match self {
            Self::Colour(colour) => Some(colour),
            _ => None,
        }
    }

    /// The number, if this is one.
    pub fn number(self) -> Option<f32> {
        match self {
            Self::Number(number) => Some(number),
            _ => None,
        }
    }
}

/// One part of a token's path: a field's name, or a list item's index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// A field of a group.
    Name(&'static str),
    /// An item of a list.
    Index(usize),
}

/// Where a token is in the definition: its group and field joined by dots,
/// such as `roles.audio` or `canvas.marquee_dash.0`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Path(Vec<Part>);

impl Path {
    /// Goes into a field.
    #[doc(hidden)]
    pub fn push(&mut self, name: &'static str) {
        self.0.push(Part::Name(name));
    }

    /// Goes into a list item.
    #[doc(hidden)]
    pub fn push_index(&mut self, index: usize) {
        self.0.push(Part::Index(index));
    }

    /// Comes back out of the last field or item.
    #[doc(hidden)]
    pub fn pop(&mut self) {
        self.0.pop();
    }

    /// The first part: the token's group, such as `roles`.
    pub fn group(&self) -> Option<&'static str> {
        match self.0.first() {
            Some(Part::Name(name)) => Some(name),
            _ => None,
        }
    }
}

impl std::fmt::Display for Path {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, part) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(".")?;
            }
            match part {
                Part::Name(name) => f.write_str(name)?,
                Part::Index(index) => write!(f, "{index}")?,
            }
        }
        Ok(())
    }
}

/// The function [`Group::visit_in`] calls once for each token.
pub type Visitor<'a> = dyn FnMut(&Path, Kind, Value) + 'a;

/// A group of tokens: a struct [`group!`](crate::group!) wrote.
pub trait Group {
    /// How many tokens the group holds, list items and nested groups'
    /// tokens counted one by one. The field count test compares it with the
    /// walk.
    const LEAVES: usize;

    /// Calls `visit` once for every token in the group, each with its path
    /// under `path`.
    fn visit_in(&self, path: &mut Path, visit: &mut Visitor<'_>);
}

/// The Rust type of a field, from its kind.
#[doc(hidden)]
#[macro_export]
macro_rules! token_type {
    (Colour) => {
        $crate::__Color
    };
    (Weight) => {
        $crate::__Weight
    };
    (Icon) => {
        $crate::Icon
    };
    (Size) => {
        f32
    };
    (Spacing) => {
        f32
    };
    (Radius) => {
        f32
    };
    (Stroke) => {
        f32
    };
    (Rule) => {
        f32
    };
    (Ratio) => {
        f32
    };
    (Angle) => {
        f32
    };
    (($group:ty)) => {
        $group
    };
    ([$kind:tt ; $n:literal]) => {
        [$crate::token_type!($kind); $n]
    };
}

/// How many tokens a field holds, from its kind.
#[doc(hidden)]
#[macro_export]
macro_rules! token_leaves {
    (($group:ty)) => {
        <$group as $crate::Group>::LEAVES
    };
    ([$kind:tt ; $n:literal]) => {
        $n * $crate::token_leaves!($kind)
    };
    ($kind:ident) => {
        1
    };
}

/// Visits one field, from its kind.
#[doc(hidden)]
#[macro_export]
macro_rules! token_visit {
    (($group:ty), $value:expr, $path:ident, $visit:ident) => {
        $crate::Group::visit_in(&$value, $path, $visit)
    };
    ([$kind:tt ; $n:literal], $value:expr, $path:ident, $visit:ident) => {
        for (index, item) in $value.iter().enumerate() {
            $path.push_index(index);
            $crate::token_visit!($kind, *item, $path, $visit);
            $path.pop();
        }
    };
    (Colour, $value:expr, $path:ident, $visit:ident) => {
        $visit($path, $crate::Kind::Colour, $crate::Value::Colour($value))
    };
    (Weight, $value:expr, $path:ident, $visit:ident) => {
        $visit($path, $crate::Kind::Weight, $crate::Value::Weight($value))
    };
    (Icon, $value:expr, $path:ident, $visit:ident) => {
        $visit($path, $crate::Kind::Icon, $crate::Value::Icon($value))
    };
    ($kind:ident, $value:expr, $path:ident, $visit:ident) => {
        $visit($path, $crate::Kind::$kind, $crate::Value::Number($value))
    };
}

/// Writes a group's struct and its [`Group`] impl from one list of fields,
/// each `name: Kind` (see the module's table). Doc comments on the struct
/// and each field are kept.
#[macro_export]
macro_rules! group {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $(
                $(#[$field_meta:meta])*
                $field:ident : $kind:tt
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            $(
                $(#[$field_meta])*
                pub $field: $crate::token_type!($kind),
            )*
        }

        impl $crate::Group for $name {
            const LEAVES: usize = 0 $(+ $crate::token_leaves!($kind))*;

            #[allow(unused_variables)]
            fn visit_in(&self, path: &mut $crate::Path, visit: &mut $crate::Visitor<'_>) {
                $(
                    path.push(stringify!($field));
                    $crate::token_visit!($kind, self.$field, path, visit);
                    path.pop();
                )*
            }
        }
    };
}

#[cfg(test)]
mod tests;
