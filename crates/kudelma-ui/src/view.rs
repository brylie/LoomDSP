//! How the app describes its window: panels, by key.
//!
//! This is the first, small part of `view` (ui-layer.md, section 3). Each
//! panel has a key, a layer, and a model, which the view takes by value.
//! The runtime keeps the last view, and works out once a turn which
//! panels' models differ from it ([`View::changes`]), so a turn that
//! changes nothing a panel shows does not redraw it (section 3, rule 2).
//!
//! A panel added with [`View::panel_with`] also says how its model becomes
//! elements. The runtime builds them only when the model changed, and lays
//! them out (`window.rs`). A panel added with [`View::panel`] has none: it
//! is drawn by other code, such as the app's own layers.
//!
//! What is not here yet, and arrives in phase 3: focus and the
//! accessibility tree. `View` then gains the app's message type.

use crate::element::Element;
use kudelma_ui_core::{IdKey, UiId};
use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;

/// A stacking level of the window, from the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    /// The patch canvas, or another custom element under everything.
    Canvas,
    /// The panels around and over the canvas.
    Panels,
    /// Pop-ups and overlays above the panels.
    Overlays,
    /// A question that holds the whole window.
    Question,
}

/// A panel's model, compared with its last one.
trait Model: Any {
    /// True when `other` is a model of the same type with the same value.
    fn same_as(&self, other: &dyn Model) -> bool;
    /// The model, to downcast.
    fn as_any(&self) -> &dyn Any;
}

impl<T: PartialEq + 'static> Model for T {
    fn same_as(&self, other: &dyn Model) -> bool {
        other.as_any().downcast_ref::<T>() == Some(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Makes a panel's elements from its model.
type Build = Box<dyn Fn(&dyn Model) -> Element>;

/// One panel as `view` described it.
struct Panel {
    key: UiId,
    layer: Layer,
    model: Box<dyn Model>,
    build: Option<Build>,
    texts: BTreeMap<IdKey, String>,
}

/// How a view differs from the last one ([`View::changes`]).
pub(crate) struct Changes {
    /// For each panel, in view order, whether the last view had it with
    /// the same layer, kind, and model.
    same: Vec<bool>,
    /// How many panels the last view had that this one lacks.
    removed: usize,
}

impl Changes {
    /// How many panels differ: added, moved to another layer, or with
    /// another model, plus those the last view had and this one lacks.
    pub(crate) fn count(&self) -> usize {
        self.same.iter().filter(|same| !**same).count() + self.removed
    }
}

/// The window, as one call to `view` describes it.
#[derive(Default)]
pub struct View {
    panels: Vec<Panel>,
}

impl View {
    /// An empty description.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a panel. `key` names it across turns, `layer` says where it
    /// stacks, and `model` is everything it shows.
    ///
    /// # Panics
    ///
    /// In a debug build, if another panel in this view already has `key`:
    /// a key names one panel, and comparing with the last view relies on it.
    pub fn panel<T: PartialEq + 'static>(&mut self, key: UiId, layer: Layer, model: T) {
        self.push(Panel {
            key,
            layer,
            model: Box::new(model),
            build: None,
            texts: BTreeMap::new(),
        });
    }

    /// Registers a panel under its unique key.
    fn push(&mut self, panel: Panel) {
        debug_assert!(
            !self.panels.iter().any(|old| old.key == panel.key),
            "panel key {} is used twice in one view",
            panel.key
        );
        self.panels.push(panel);
    }

    /// Adds a panel, as [`View::panel`] does, whose elements `build` makes
    /// from its model. `build` is a plain function, so the model is all it
    /// reads (section 3, rule 3).
    ///
    /// # Panics
    ///
    /// As [`View::panel`].
    pub fn panel_with<T: PartialEq + 'static>(&mut self, key: UiId, layer: Layer, model: T, build: fn(&T) -> Element) {
        self.panel_with_texts(key, layer, model, build, BTreeMap::new());
    }

    /// Adds a panel with text values that can change independently of its
    /// element tree. Its builder reads these by their panel-local keys with
    /// [`Element::bound_text`] and [`Element::described_by_text`]. A changed
    /// text is measured again at its real width.
    pub fn panel_with_texts<T: PartialEq + 'static>(
        &mut self,
        key: UiId,
        layer: Layer,
        model: T,
        build: fn(&T) -> Element,
        texts: BTreeMap<IdKey, String>,
    ) {
        self.push(Panel {
            key,
            layer,
            model: Box::new(model),
            texts,
            build: Some(Box::new(move |model| {
                build(
                    model
                        .as_any()
                        .downcast_ref::<T>()
                        .expect("a panel's builder takes its own model"),
                )
            })),
        });
    }

    /// The text values declared with each panel, in view order.
    pub(crate) fn texts(&self) -> impl Iterator<Item = (&UiId, &BTreeMap<IdKey, String>)> {
        self.panels.iter().map(|panel| (&panel.key, &panel.texts))
    }

    /// How this view differs from `last`, worked out once per turn: each
    /// panel is looked up in `last` by its key, and its model compared,
    /// once. With no `last`, every panel is new.
    pub(crate) fn changes(&self, last: Option<&Self>) -> Changes {
        let Some(last) = last else {
            return Changes {
                same: vec![false; self.panels.len()],
                removed: 0,
            };
        };
        let old: BTreeMap<&UiId, &Panel> = last.panels.iter().map(|panel| (&panel.key, panel)).collect();
        let same = self
            .panels
            .iter()
            .map(|panel| {
                old.get(&panel.key).is_some_and(|old| {
                    old.layer == panel.layer
                        && old.build.is_some() == panel.build.is_some()
                        && panel.model.same_as(old.model.as_ref())
                })
            })
            .collect();
        let kept: std::collections::BTreeSet<&UiId> = self.panels.iter().map(|panel| &panel.key).collect();
        let removed = last.panels.iter().filter(|old| !kept.contains(&old.key)).count();
        Changes { same, removed }
    }

    /// Each panel that has elements, in view order: its key, its layer,
    /// and its elements, built only when `changes` says it is not the same
    /// as last time.
    pub(crate) fn built(&self, changes: &Changes) -> Vec<(UiId, Layer, Option<Element>)> {
        self.panels
            .iter()
            .zip(&changes.same)
            .filter_map(|(panel, same)| {
                let build = panel.build.as_ref()?;
                Some((
                    panel.key.clone(),
                    panel.layer,
                    (!same).then(|| build(panel.model.as_ref())),
                ))
            })
            .collect()
    }

    /// The panels' keys and layers, in the order they were added.
    pub fn panels(&self) -> impl Iterator<Item = (&UiId, Layer)> {
        self.panels.iter().map(|panel| (&panel.key, panel.layer))
    }

    /// How many panels there are.
    pub fn len(&self) -> usize {
        self.panels.len()
    }

    /// True when there are no panels.
    pub fn is_empty(&self) -> bool {
        self.panels.is_empty()
    }
}

impl fmt::Debug for View {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.panels()).finish()
    }
}

#[cfg(test)]
mod tests;
