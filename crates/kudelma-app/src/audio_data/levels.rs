//! Building the levels of the patch's wavetables off the UI thread
//! (`docs/design/wavetables.md`, rules 13 and 14), and what is said of a
//! build the player waits on (Words).

use super::{Done, Job};
use crate::App;
use kudelma_core::{KudelmaError, ModuleId, TableKey};
use kudelma_host_desktop::audio_file::LoadError;
use kudelma_patch::data::name;
use std::time::{Duration, Instant};

/// How long a build may run and say nothing: one that runs longer is said.
/// *Why:* the old table plays
/// meanwhile, and two messages for a change the player just made are noise
/// for a screen reader.
pub(crate) const SAY_AFTER: Duration = Duration::from_millis(250);

/// A build that the player waits on, of one wavetable place.
#[derive(Debug)]
pub(crate) struct Build {
    /// The module.
    module: ModuleId,
    /// Its wavetable slot.
    index: usize,
    /// The table the change put there. Once the slot holds another, as after
    /// an undo, the build is replaced, and says nothing.
    key: TableKey,
    /// When the change was made.
    since: Instant,
    /// Whether `Building` was said.
    said: bool,
    /// The Loaded message of a load, said once the table plays, and whether
    /// it is a warning. A load says no Building of its own.
    loaded: Option<(String, bool)>,
}

impl App {
    /// Starts building the levels of a table that some wavetable slot holds and
    /// does not play yet. The old table plays meanwhile. False when there is
    /// none, or each failed already.
    pub(super) fn start_levels(&mut self) -> bool {
        let waiting = self.session.controller.levels_to_build();
        // A table the patch no longer holds is let go, with its audio.
        let unbuilt = &mut self.session.audio.unbuilt;
        unbuilt.retain(|(key, _)| waiting.contains(key));
        let next = waiting
            .into_iter()
            .find(|key| !unbuilt.iter().any(|(failed, _)| failed == key));
        let Some(key) = next else {
            return false;
        };
        let build = key.clone();
        self.start_job(Job::Levels(key), move |stop| {
            build.build(stop).map(Done::Levels).map_err(LoadError::from)
        });
        true
    }

    /// Plays the levels built from `key` in every place that holds that table
    /// now. A build that failed keeps the old table playing, and is not tried
    /// again while the patch holds it.
    ///
    /// # Errors
    ///
    /// When the command queue is full, so the levels wait.
    pub(super) fn levels_arrived(
        &mut self,
        key: &TableKey,
        result: &Result<Done, LoadError>,
    ) -> Result<(), KudelmaError> {
        match result {
            Ok(Done::Levels(levels)) => {
                self.session.controller.set_levels(key, levels)?;
                // A face that draws the table's waves reads the one that
                // plays, which this changed.
                self.refresh_values();
                Ok(())
            }
            Ok(Done::Audio(_)) => {
                let why = "it is not a table".to_string();
                self.session.audio.unbuilt.push((key.clone(), why));
                Ok(())
            }
            Err(error) => {
                self.session.audio.unbuilt.push((key.clone(), error.to_string()));
                Ok(())
            }
        }
    }

    /// Why the levels of wavetable slot `index` of `module` could not be
    /// built, or `None` when they were, or wait.
    pub(crate) fn build_failure(&self, module: ModuleId, index: usize) -> Option<&str> {
        let key = self.session.controller.table_key(module, index)?;
        let unbuilt = &self.session.audio.unbuilt;
        unbuilt
            .iter()
            .find(|(failed, _)| *failed == key)
            .map(|(_, why)| why.as_str())
    }

    /// Says what becomes of the build of slot `index` of `module`, which a
    /// change the player made started: `loaded` once it plays, for a load, and
    /// otherwise `Building` past [`SAY_AFTER`] and then `Built`. A build that
    /// a later change of the same place replaces says nothing.
    pub(super) fn wait_for_build(&mut self, module: ModuleId, index: usize, loaded: Option<(String, bool)>) {
        let Some(key) = self.session.controller.table_key(module, index) else {
            return;
        };
        let builds = &mut self.session.audio.builds;
        let before = builds
            .iter()
            .position(|build| (build.module, build.index) == (module, index));
        // A load that a change replaces before its table plays still says
        // that it was loaded, first.
        if let Some(Build {
            loaded: Some((text, warning)),
            ..
        }) = before.map(|at| builds.remove(at))
        {
            self.say_chosen(&text, warning);
        }
        self.session.audio.builds.push(Build {
            module,
            index,
            key,
            since: self.clock.now(),
            said: false,
            loaded,
        });
        self.say_builds();
    }

    /// The moment the first build not yet said is due to be said: just
    /// past [`SAY_AFTER`], as a build of exactly that long says nothing.
    pub(crate) fn build_deadline(&self) -> Option<Instant> {
        if self.quit {
            return None;
        }
        let builds = self.session.audio.builds.iter();
        let waiting = builds.filter(|build| !build.said && build.loaded.is_none());
        waiting.map(|build| due(build.since)).min()
    }

    /// Says what has become of each build the player waits on: its Loaded
    /// message or `Built` once it plays, a warning once it fails, and
    /// `Building` once it has run for [`SAY_AFTER`]. A build whose place
    /// is gone, or holds another table now, as after an undo, says nothing.
    pub(super) fn say_builds(&mut self) {
        if self.session.audio.builds.is_empty() {
            return;
        }
        let now = self.clock.now();
        let builds = std::mem::take(&mut self.session.audio.builds);
        let mut kept = Vec::new();
        for mut build in builds {
            let (module, index) = (build.module, build.index);
            let controller = &self.session.controller;
            let Some(label) = controller
                .graph()
                .node(module)
                .and_then(|node| node.descriptor.data.get(index))
                .map(|spec| spec.label)
            else {
                continue;
            };
            let slot = name::quoted(label);
            if self.session.controller.table_key(module, index).as_ref() != Some(&build.key) {
                continue;
            }
            if let Some(why) = self.build_failure(module, index).map(str::to_string) {
                if let Some((text, warning)) = build.loaded {
                    self.say_chosen(&text, warning);
                }
                self.alerts.warn(format!(
                    "Could not build {slot}: {why}. It plays the table it played before."
                ));
                continue;
            }
            if !self.session.controller.levels_wait(module, index) {
                match build.loaded {
                    Some((text, warning)) => self.say_chosen(&text, warning),
                    None if build.said => self.alerts.announce(format!("Built {slot}")),
                    None => {}
                }
                continue;
            }
            if build.loaded.is_none() && !build.said && now >= due(build.since) {
                self.alerts.announce(format!("Building {slot}"));
                build.said = true;
            }
            kept.push(build);
        }
        self.session.audio.builds = kept;
    }
}

/// When a build that began at `since` is said: 1 ms past [`SAY_AFTER`].
fn due(since: Instant) -> Instant {
    since + SAY_AFTER + Duration::from_millis(1)
}
