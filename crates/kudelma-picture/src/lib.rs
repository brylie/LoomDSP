//! A still picture of a patch (docs/design/patch-library.md, The picture):
//! its modules as small squares with an icon and a name, its cables and
//! modulation as lines, and the same structure in words.
//!
//! [`Level`] reads what the patch's top level shows. `layout` gives each
//! tile a column and a height, and each line its way between them.
//! [`Drawing`] turns that into placed squares, lines, and text, which a
//! file writer or an app draws as it is. [`describe`] says the structure in
//! words.
//!
//! Nothing here opens a file or reads a clock, so the same patch always
//! gives the same picture. Text widths are estimated, never measured with a
//! font, so it is the same on every machine too.

mod curve;
mod drawing;
mod layout;
mod level;
mod tight;
mod words;

pub use drawing::{Drawing, DrawnLine, DrawnTile, SITE_WIDTH, Step};
pub use level::{Level, LevelTile, Link, LinkKind, TileIcon, set_choice_icon};
pub use tight::{Room as TightRoom, Tight};
pub use words::describe;

#[cfg(test)]
mod tests;
