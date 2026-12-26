//! A meter's clip light and peak hold (`docs/design/panels.md`, Meter widget).
//!
//! A probe is view state and goes away whenever its meter leaves the screen,
//! so what the player expects to last cannot live with it. [`ClipHolds`], on
//! the UI thread, owns the state by module and widget. [`Peaks`], on the
//! telemetry thread, watches the raw readings and reports only what could
//! change what the UI holds.

use crate::surface::{DisplayWidget, SurfaceDisplays, moves};
use kudelma_core::{MeterReading, ProbeId};
use std::collections::HashMap;

/// The peak at which the light turns on: 1.0 is 0 dB, or 10 V. Cables are
/// never clipped, so this is what would clip if it reached the output.
const CLIP: f32 = 1.0;

/// How far a peak must rise before the UI hears of it: 0.1 dB, the readout's
/// step. A level step is too coarse for it, and every message redraws the
/// window.
const STEP_RATIO: f32 = 1.011_579_4;

/// A meter widget: its module and its widget index. Clip lights and peak
/// holds are kept by meter, not by probe, so two meters on one output keep
/// their own (`docs/design/panels.md`, Meter widget, Two meters on one
/// output).
pub type MeterWidget = DisplayWidget;

/// What one meter has seen since its last reset.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PeakNews {
    /// The highest finite peak.
    pub peak: f32,
    /// True if a peak or RMS was not a finite number.
    pub bad: bool,
    /// The probe this was read from. The UI drops news from a probe its
    /// meter no longer has, which was on its way when the probe changed.
    /// `None` only before the telemetry thread tags it.
    pub probe: Option<ProbeId>,
    /// The meter's own reset count this came after. The UI drops news from
    /// before that meter's latest reset, which was on its way when it
    /// happened.
    pub after: u64,
}

impl PeakNews {
    /// True if this would light a clip light.
    fn clips(self) -> bool {
        self.bad || self.peak >= CLIP
    }

    /// True if the UI, knowing `shown`, should hear of this.
    fn beyond(self, shown: Self) -> bool {
        self.clips() != shown.clips() || self.peak > shown.peak.max(1e-9) * STEP_RATIO
    }
}

/// The raw peaks of the meters on screen, on the telemetry thread, kept per
/// meter. They build up until the UI has them, so a one-block clip survives
/// a busy UI.
#[derive(Debug, Default)]
pub struct Peaks {
    seen: HashMap<MeterWidget, PeakNews>,
    shown: HashMap<MeterWidget, PeakNews>,
    /// The probe and the reset count each meter was last told.
    told: HashMap<MeterWidget, (ProbeId, u64)>,
}

impl Peaks {
    /// Takes readings for the meters in `meters`, each given with the probe
    /// on its output and its own reset count. Each reading goes to every
    /// meter on its probe. A new count means the UI reset that meter, so
    /// everything since is news again for it alone: another meter, even on
    /// the same probe, keeps what it has, so a reset never costs it a clip.
    /// A meter that leaves the list is forgotten, and one whose probe
    /// changed starts with no news.
    pub fn note(&mut self, meters: &HashMap<MeterWidget, (ProbeId, u64)>, readings: &[MeterReading]) {
        self.seen.retain(|meter, _| meters.contains_key(meter));
        self.shown.retain(|meter, _| meters.contains_key(meter));
        self.told.retain(|meter, _| meters.contains_key(meter));
        for (&meter, &told) in meters {
            if self.told.insert(meter, told).is_some_and(|last| last != told) {
                self.seen.remove(&meter);
                self.shown.remove(&meter);
            }
        }
        for reading in readings {
            let (right_peak, right_rms) = reading.right.unwrap_or((0.0, 0.0));
            let bad = ![reading.peak, reading.rms, right_peak, right_rms]
                .iter()
                .all(|x| x.is_finite());
            for (&meter, _) in meters.iter().filter(|(_, (probe, _))| *probe == reading.probe) {
                let news = self.seen.entry(meter).or_default();
                for peak in [reading.peak, right_peak] {
                    if peak.is_finite() {
                        news.peak = news.peak.max(peak);
                    }
                }
                news.bad |= bad;
            }
        }
    }

    /// What the UI has not heard yet, by meter.
    pub fn news(&self) -> Vec<(MeterWidget, PeakNews)> {
        self.seen
            .iter()
            .filter(|(meter, news)| news.beyond(self.shown.get(meter).copied().unwrap_or_default()))
            .map(|(&meter, &news)| {
                let (probe, after) = self
                    .told
                    .get(&meter)
                    .map_or((None, 0), |&(probe, count)| (Some(probe), count));
                (meter, PeakNews { probe, after, ..news })
            })
            .collect()
    }

    /// Notes that the UI has these.
    pub fn sent(&mut self, news: &[(MeterWidget, PeakNews)]) {
        self.shown.extend(news.iter().copied());
    }
}

/// One meter's state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hold {
    /// True while the clip light is on.
    pub lit: bool,
    /// The highest peak since the last reset. 0 before any signal.
    pub peak: f32,
}

impl Hold {
    /// The readout before any signal.
    pub const NO_PEAK: &str = "--";

    /// The readout: the peak in dB to one decimal, by the shared gain
    /// format, so a peak that rounds to 0 dB reads "0.0 dB" with no sign,
    /// and `--` before any signal.
    pub fn text(&self) -> String {
        if self.peak > 0.0 {
            kudelma_core::decibel_text(self.peak)
        } else {
            Self::NO_PEAK.to_string()
        }
    }
}

/// Every meter's clip light and peak hold, by module and widget. It lives on
/// the UI thread and goes with the patch: a new patch starts with a new one.
#[derive(Debug, Default)]
pub struct ClipHolds {
    holds: HashMap<(u32, usize), Hold>,
    /// How many times each meter was reset. Kept apart from `holds`, because a
    /// reset removes the hold.
    resets: HashMap<(u32, usize), u64>,
    /// The displays on sub-patch surfaces, as [`ClipHolds::follow`] last took
    /// them.
    surfaces: SurfaceDisplays,
}

impl ClipHolds {
    /// A meter's state.
    pub fn get(&self, meter: (u32, usize)) -> Hold {
        self.holds.get(&meter).copied().unwrap_or_default()
    }

    /// How many times a meter was reset, for [`Peaks::note`]. Each meter
    /// counts its own.
    pub fn resets(&self, meter: (u32, usize)) -> u64 {
        self.resets.get(&meter).copied().unwrap_or(0)
    }

    /// Takes news for a meter. Returns true if what it shows changed.
    pub fn take(&mut self, meter: (u32, usize), news: PeakNews) -> bool {
        let hold = self.holds.entry(meter).or_default();
        let before = *hold;
        hold.lit |= news.clips();
        hold.peak = hold.peak.max(news.peak);
        *hold != before
    }

    /// Clears the light and keeps the readout.
    pub fn clear_light(&mut self, meter: (u32, usize)) {
        self.holds.entry(meter).or_default().lit = false;
        *self.resets.entry(meter).or_default() += 1;
    }

    /// Clears the light and the readout.
    pub fn reset(&mut self, meter: (u32, usize)) {
        self.holds.remove(&meter);
        *self.resets.entry(meter).or_default() += 1;
    }

    /// Takes the displays on sub-patch surfaces now, by what each shows. A
    /// meter whose widget moved takes its state with it, and one that is
    /// gone is forgotten. Returns where each widget went, when any changed,
    /// for what else is kept by widget.
    pub fn follow(&mut self, now: SurfaceDisplays) -> Option<impl Fn(MeterWidget) -> Option<MeterWidget> + use<>> {
        if now == self.surfaces {
            return None;
        }
        let moved = moves(&self.surfaces, &now);
        self.holds = std::mem::take(&mut self.holds)
            .into_iter()
            .filter_map(|(meter, hold)| Some((moved(meter)?, hold)))
            .collect();
        self.resets = std::mem::take(&mut self.resets)
            .into_iter()
            .filter_map(|(meter, count)| Some((moved(meter)?, count)))
            .collect();
        self.surfaces = now;
        Some(moved)
    }

    /// Notes that a display has a new name, so that [`ClipHolds::follow`]
    /// finds it: the one called `from` on the surface of `tile` is called
    /// `to`. Outside it, a display that shows that one as `member` of the
    /// surface of `outer` still does.
    pub fn rename(&mut self, tile: u32, outer: Option<(u32, u32)>, from: &str, to: &str) {
        for (widget, ((module, item), name)) in &mut self.surfaces {
            if widget.0 == tile && name == from {
                *name = to.to_string();
            }
            if outer == Some((widget.0, *module)) && item.name == from {
                item.name = to.to_string();
            }
        }
    }

    /// Forgets the meters of modules `keep` returns false for, which are
    /// gone. [`ClipHolds::follow`] forgets a surface's.
    pub fn retain(&mut self, mut keep: impl FnMut(u32) -> bool) {
        let surfaces = &self.surfaces;
        let mut stays = |meter: &MeterWidget| surfaces.contains_key(meter) || keep(meter.0);
        self.holds.retain(|meter, _| stays(meter));
        self.resets.retain(|meter, _| stays(meter));
    }
}

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod port_meter_tests;
#[cfg(test)]
mod tests;
