//! What the app does with one update from the telemetry thread: it takes
//! each kind of reading in turn (`monitor.rs`, docs/design/telemetry.md).

use crate::{App, Message};

impl App {
    /// Takes one telemetry update: the traces, histories, spectra, XY
    /// points, time traces, captured cycles, images, and peaks; which outputs carry a signal; and the
    /// meters' levels, as a [`Message::Meters`].
    pub(crate) fn take_telemetry(&mut self, update: crate::monitor::Update) {
        self.take_traces(update.traces);
        self.take_histories(update.histories);
        self.take_spectra(update.spectra);
        self.take_xy(update.xy);
        self.take_time_traces(update.time_traces);
        self.take_waves(update.waves);
        self.take_images(update.images);
        self.take_peaks(update.peaks);
        for (probe, carrying) in update.activity {
            if let Some(output) = self.session.engine.live.output_of(probe) {
                if carrying {
                    self.session.carrying.insert(output);
                } else {
                    self.session.carrying.remove(&output);
                }
            }
        }
        if !update.levels.is_empty() {
            self.handle(Message::Meters(update.levels));
        }
    }
}
