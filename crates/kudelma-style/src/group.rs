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
//! | `name: Size` (also `Spacing`, `Radius`, `Stroke`, `Rule`, `Ratio`, `Angle`, `Duration`) | that kind | `f32` |
//! | `name: Weight` | [`Kind::Weight`] | `Weight` |
//! | `name: Icon` | [`Kind::Icon`] | [`Icon`] |
//! | `name: FontFamily` | [`Kind::FontFamily`] | `&'static str` |
//! | `name: (Other)` | a nested group | `Other` |
//! | `name: [Size; 2]` | a list, each item by its index | `[f32; 2]` |
//!
//! A list whose items have names is a nested group, so each item's path
//! carries its name (`swatches.base.red`).
//!
//! *Why a declarative macro and not a derive:* a derive needs a procedural
//! macro crate, which would be this crate's second dependency.

use kudelma_ui_core::{Color, Weight};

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
    /// A time, in milliseconds: how long a pointer rests before something
    /// opens or closes.
    Duration,
    /// A text weight.
    Weight,
    /// An icon's path data.
    Icon,
    /// A font family's name, such as the interface's.
    FontFamily,
}

/// An icon's path data: two strings, kind [`Kind::Icon`]. The family icons
/// and the warning triangles fill them ([#944]).
///
/// [#944]: https://github.com/brylie/Kudelma/issues/944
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
    /// A font family's name.
    FontFamily(&'static str),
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

/// The function [`Group::describe_in`] calls once for each field, a
/// token's or a group's, with its doc comment's lines, each ending in a
/// newline.
pub type Describer<'a> = dyn FnMut(&Path, &'static str) + 'a;

/// A group of tokens: a struct [`group!`](crate::group!) wrote.
pub trait Group {
    /// How many tokens the group holds, list items and nested groups'
    /// tokens counted one by one. The field count test compares it with the
    /// walk.
    const LEAVES: usize;

    /// Calls `visit` once for every token in the group, each with its path
    /// under `path`.
    fn visit_in(&self, path: &mut Path, visit: &mut Visitor<'_>);

    /// Calls `describe` once for every field of the group, and of each
    /// group inside it, with its path under `path` and its doc comment: the
    /// token export's descriptions. A list's items share their field's.
    fn describe_in(&self, path: &mut Path, describe: &mut Describer<'_>);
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
    (FontFamily) => {
        &'static str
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
    (Duration) => {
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
    (FontFamily, $value:expr, $path:ident, $visit:ident) => {
        $visit($path, $crate::Kind::FontFamily, $crate::Value::FontFamily($value))
    };
    ($kind:ident, $value:expr, $path:ident, $visit:ident) => {
        $visit($path, $crate::Kind::$kind, $crate::Value::Number($value))
    };
}

/// Describes one field's insides, from its kind: a group's fields, or
/// each group in a list.
#[doc(hidden)]
#[macro_export]
macro_rules! token_describe {
    (($group:ty), $value:expr, $path:ident, $describe:ident) => {
        $crate::Group::describe_in(&$value, $path, $describe)
    };
    ([$kind:tt ; $n:literal], $value:expr, $path:ident, $describe:ident) => {
        for (index, item) in $value.iter().enumerate() {
            $path.push_index(index);
            $crate::token_describe!($kind, *item, $path, $describe);
            $path.pop();
        }
    };
    // A leaf has no insides to describe. Naming its value keeps a list's
    // loop variable used.
    ($kind:ident, $value:expr, $path:ident, $describe:ident) => {
        let _ = &$value;
    };
}

/// Writes a group's struct and its [`Group`] impl from one list of fields,
/// each `name: Kind` (see the module's table). Doc comments on the struct
/// and each field are kept, and each field's is handed to
/// [`Group::describe_in`] too, so a field takes only doc comments.
#[macro_export]
macro_rules! group {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $(
                $(#[doc = $doc:literal])*
                $field:ident : $kind:tt
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            $(
                $(#[doc = $doc])*
                pub $field: $crate::token_type!($kind),
            )*
        }

        impl $crate::Group for $name {
            const LEAVES: usize = 0 $(+ $crate::token_leaves!($kind))*;

            fn visit_in(&self, path: &mut $crate::Path, visit: &mut $crate::Visitor<'_>) {
                // A group with no fields uses neither argument.
                let _ = (&path, &visit);
                $(
                    path.push(stringify!($field));
                    $crate::token_visit!($kind, self.$field, path, visit);
                    path.pop();
                )*
            }

            fn describe_in(&self, path: &mut $crate::Path, describe: &mut $crate::Describer<'_>) {
                // A group with no fields uses neither argument.
                let _ = (&path, &describe);
                $(
                    path.push(stringify!($field));
                    describe(path, concat!($($doc, "\n"),*));
                    $crate::token_describe!($kind, self.$field, path, describe);
                    path.pop();
                )*
            }
        }
    };
}

#[cfg(test)]
mod tests;
