//! A busy window for the browser and matrix benchmark
//! (`benches/browser_matrix.rs`, ui-layer.md, phase 3): a generated patch,
//! a full modulation matrix, and the module browser over many entries.
//!
//! The benchmark lives outside the crate, where the app's messages cannot
//! be named, so these methods send them for it. Every input is generated:
//! no file outside the repository is read, and no device is opened.

use super::Ui;
use crate::Message;
use crate::browser::{self, LibraryItem};
use crate::matrix::{self, Event as MatrixEvent, Tab};
use loom_core::ModuleId;
use std::path::PathBuf;

/// The search text every generated library entry matches and no module,
/// abstraction, or slot does, so the list shows only the generated entries.
const ENTRY_PREFIX: &str = "zz-bench";

#[cfg(test)]
mod tests;

impl Ui {
    /// Opens a patch of about `modules` generated modules, as `--generate`
    /// builds it, with no preferences file, audio, MIDI, or recovery copies.
    /// The library folder is set to a folder that does not exist, so the
    /// browser reads no real library and lists only what
    /// [`Ui::open_browser_with`] gives it.
    pub fn generated(modules: usize) -> Result<Self, String> {
        let args = <crate::Args as clap::Parser>::try_parse_from([
            "loom-app".to_string(),
            "--generate".to_string(),
            modules.to_string(),
            "--no-recovery".to_string(),
        ])
        .map_err(|e| e.to_string())?;
        let mut app = crate::snapshot::headless(&args)?;
        let mut preferences = app.rig.store.saved().clone();
        preferences.library = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("benches/no-library-here"));
        // With no preferences file the save fails, but the values are kept
        // for this run, which is all the benchmark needs.
        let _ = app.rig.store.save(preferences);
        Ok(Self::with_app(app))
    }

    /// Fills the modulation matrix: one assignment from the first source
    /// the matrix's Add form offers to every target it offers, except the
    /// source's own module, as one undo step. Then shows the matrix tab and
    /// draws a frame. Returns the number of matrix rows.
    pub fn fill_matrix(&mut self) -> usize {
        let app = self.app_mut();
        let (sources, targets) = {
            let graph = app.session.controller.graph();
            (
                matrix::sources(graph, &app.session.hierarchy, &app.session.level),
                matrix::targets(graph, &app.session.hierarchy, &app.session.level),
            )
        };
        let source = sources.first().expect("the generated patch has a source").output;
        app.edit(|app| {
            for target in targets.iter().filter(|t| t.module != source.module) {
                app.assign(source, target.module, target.param);
            }
        });
        self.send(Message::Matrix(MatrixEvent::Tab(Tab::Matrix)));
        let _ = self.redraw();
        self.matrix_rows()
    }

    /// Opens the module browser and gives it `entries` generated library
    /// entries, as the background read of the library folder would, then
    /// searches for them, so the list shows exactly `entries` rows, and
    /// draws the frame. Returns the number of rows the list shows.
    pub fn open_browser_with(&mut self, entries: usize) -> usize {
        self.send(Message::OpenBrowser);
        let _ = self.redraw();
        let library = (0..entries)
            .map(|i| {
                let file = format!("{ENTRY_PREFIX} {i:04}.ron");
                LibraryItem {
                    path: PathBuf::from(&file),
                    library: file,
                    name: format!("{ENTRY_PREFIX} {i:04}"),
                    roles: Vec::new(),
                    group: false,
                }
            })
            .collect();
        self.send(Message::Browser(browser::Message::Library(library)));
        self.send(Message::Browser(browser::Message::Query(ENTRY_PREFIX.to_string())));
        let _ = self.redraw();
        self.browser_rows().unwrap_or(0)
    }

    /// The rows the module browser lists, or `None` while it is closed.
    pub fn browser_rows(&self) -> Option<usize> {
        self.app().overlays.browser().map(|b| b.model().rows.len())
    }

    /// The modulation matrix's rows, whether or not its tab is showing.
    pub fn matrix_rows(&self) -> usize {
        self.app().matrix_model().rows.len()
    }

    /// True while the right-hand panel shows the matrix.
    pub fn matrix_showing(&self) -> bool {
        self.app().right_tab == Tab::Matrix
    }

    /// The first filter's cutoff in the patch, as a module and parameter
    /// index, for [`Ui::set_value`].
    pub fn first_cutoff(&self) -> Option<(u32, usize)> {
        let graph = self.app().session.controller.graph();
        graph.nodes().find_map(|(id, node)| {
            (node.descriptor.id == "loom.filter.multimode")
                .then(|| node.descriptor.param_index("cutoff").map(|index| (id.0, index)))
                .flatten()
        })
    }

    /// The value a parameter holds in the graph.
    pub fn value(&self, module: u32, index: usize) -> Option<f32> {
        let graph = self.app().session.controller.graph();
        graph.node(ModuleId(module)).and_then(|n| n.params.get(index).copied())
    }

    /// Sets one parameter's value as the control channel's `set` does (one
    /// change, then let go, so one undo step), and draws the frame that
    /// shows it: the turns that apply it, then layout. No GPU draws.
    pub fn set_value(&mut self, module: u32, index: usize, value: f32) {
        self.send(Message::Inspector(crate::inspector::Message::ParamValue {
            module,
            index,
            value,
        }));
        self.send(Message::SliderReleased);
        let _ = self.redraw();
    }

    /// Runs the idle engine for one block, so it takes the commands the
    /// last changes queued and the queue never fills.
    pub fn run_engine_block(&mut self) {
        let block = self.app().session.controller.config().max_block;
        self.app_mut().process(block);
    }
}
