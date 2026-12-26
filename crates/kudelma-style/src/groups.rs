//! The groups of the style definition, by what reads them, each in a file
//! of its own (visual-system.md, How the definition is built). A group's
//! values for the dark theme are in the file of the same name under
//! `dark/`, so the issues that fill different groups never edit one file.

mod buttons;
mod canvas;
mod chrome;
mod faces;
mod icons;
mod picture;
mod roles;
mod surfaces;
mod swatches;
mod type_scale;

pub use buttons::{ButtonRole, ButtonState, Buttons};
pub use canvas::{
    Badge, Bands, Cable, Canvas, CanvasText, ClockMark, Controls, Detail, FocusShape, Hover, Jack, Knob, Map,
    ModulationLines, PanelEdit, Ring, RowHover, SelectPopup, Selection, Tile, TraceLines, TypedField,
};
pub use chrome::{
    Bars, Button, Check, Chrome, Dialog, Field, Focus, Hint, Menu, Panels, Radii, Scroll, Select, Shadow, Sidebar,
    Slider, Space, Stats, Toolbar, Window,
};
pub use faces::{
    CurveLines, CutoffLine, FaceBar, FaceBody, FaceChain, FaceContour, FaceCurve, FaceFan, FaceFork, FaceHandle,
    FaceKeys, FaceLamp, FaceLegend, FaceLevels, FaceLine, FaceMinimums, FaceNotes, FaceParts, FacePortMeter, FaceRing,
    FaceRows, FaceSlice, FaceSplits, FaceStack, FaceState, FaceStems, FaceTaps, FaceTrace, FaceVoices, FaceWell, Faces,
};
pub use icons::Icons;
pub use picture::Picture;
pub use roles::Roles;
pub use surfaces::Surfaces;
pub use swatches::{SwatchBase, Swatches};
pub use type_scale::TypeScale;
