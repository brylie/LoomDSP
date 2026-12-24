//! Drums: timpani, tom, bass drum, snare drum, frame drum, hand drum, and the
//! kick drum of a drum kit. One
//! model, with the numbers of each in a `Kind`.
//!
//! - **The skin** rings as the modes of a round membrane (P. M. Morse,
//!   *Vibration and Sound*, 1948). Air, a kettle, or a second skin moves their
//!   pitches, so the low ones are measured ones where a measurement was found.
//! - **The place** of the stroke sets how much each mode takes, by the shape the
//!   skin bends in: `J_m(j r)` from the middle to the rim.
//! - **A hard stroke stretches the skin,** so it starts sharp and falls. Its
//!   low modes move together (H. Fletcher and I. G. Bassett, *JASA* 64,
//!   1978, fig. 1). Each has its own level and decay (tables II and III).
//! - **Above those modes** a few unevenly spaced tones stand for many. Where
//!   they represent a whole cluster they stay put during the fall. The bass
//!   drum also has four bands of fading noise (tones plus filtered noise,
//!   X. Serra and J. O. Smith, *Computer Music Journal* 14(4), 1990).
//! - **Snares** are wires that lie on the lower skin. They rattle only when the
//!   skin moves far enough to throw them off, and they land a little late.

mod noise;

use self::noise::{Rattle, Wash};
use crate::filter::flushed;
use crate::modal::bessel;
use crate::ring::{LN_1000, Mallet, Ring, heard, wakes};
use crate::share::{Parting, both, through};
use core::f32::consts::PI;

/// Which skin is struck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    /// A skin over a closed kettle, which sings a note.
    Timpani,
    /// A drum with two skins, whose pitch falls after a hard stroke.
    Tom,
    /// A wide, loose concert drum.
    BassDrum,
    /// A drum with wires under its lower skin.
    SnareDrum,
    /// One skin on an open frame.
    FrameDrum,
    /// A goblet or a barrel played with bare hands.
    HandDrum,
    /// The small, damped bass drum of a drum kit, struck by a pedal's beater.
    KickDrum,
}

impl Instrument {
    /// Every drum, in the order of a list.
    pub const ALL: [Self; 7] = [
        Self::Timpani,
        Self::Tom,
        Self::BassDrum,
        Self::SnareDrum,
        Self::FrameDrum,
        Self::HandDrum,
        Self::KickDrum,
    ];

    /// Its numbers.
    const fn kind(self) -> &'static Kind {
        match self {
            Self::Timpani => &TIMPANI,
            Self::Tom => &TOM,
            Self::BassDrum => &BASS_DRUM,
            Self::SnareDrum => &SNARE_DRUM,
            Self::FrameDrum => &FRAME_DRUM,
            Self::HandDrum => &HAND_DRUM,
            Self::KickDrum => &KICK_DRUM,
        }
    }

    /// The note of the drum that its numbers come from, in hertz.
    #[inline]
    #[must_use]
    pub const fn usual_hz(self) -> f32 {
        self.kind().hz
    }

    /// The stick it is usually struck with, from 0, felt or the palm, to 1, wood
    /// or the fingers.
    #[inline]
    #[must_use]
    pub const fn usual_hardness(self) -> f32 {
        self.kind().usual[0]
    }

    /// Where it is usually struck, from 0 at the rim to 1 in the middle.
    #[inline]
    #[must_use]
    pub const fn usual_place(self) -> f32 {
        self.kind().usual[1]
    }

    /// Whether wires lie under its lower skin.
    #[inline]
    #[must_use]
    pub const fn has_snares(self) -> bool {
        self.kind().wires.is_some()
    }

    /// How hard the stick is for a knob from 0 to 1, where the middle is this
    /// drum's usual one.
    #[inline]
    #[must_use]
    pub fn hardness_at(self, knob: f32) -> f32 {
        through([0.0, self.usual_hardness(), 1.0], knob)
    }

    /// Where a stroke lands for a knob from 0, the rim, to 1, the middle of the
    /// skin, where half is this drum's usual place.
    #[inline]
    #[must_use]
    pub fn place_at(self, knob: f32) -> f32 {
        through([0.0, self.usual_place(), 1.0], knob)
    }

    /// How long the mode that carries the note at `hz` takes to fall by 60 dB, in
    /// seconds. A smaller drum rings for less long.
    #[inline]
    #[must_use]
    pub fn rings_for(self, hz: f32) -> f32 {
        let kind = self.kind();
        kind.modes[0].ring * (kind.hz / hz).sqrt()
    }
}

/// What a drum is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Which drum the next stroke plays.
    pub instrument: Instrument,
    /// The note the skin settles on, in hertz, above 0. It is followed while the
    /// skin rings, as a pedal tunes a kettle.
    pub hz: f32,
    /// The next stroke's stick, from 0, felt or the palm, to 1, wood or the
    /// fingers.
    pub hardness: f32,
    /// Where the next stroke lands, from 0 at the rim to 1 in the middle.
    pub place: f32,
    /// How far a hard stroke falls in pitch, as a multiple of the real drum's fall.
    pub drop: f32,
    /// How long it rings, as a multiple of the real one's time, above 0.
    pub ring: f32,
    /// How firmly a hand lies on the skin, from 0 to 1.
    pub damp: f32,
    /// How loud the wires are, from 0 to 1.
    pub snares: f32,
    /// How tight the wires are, from 0 to 1.
    pub tension: f32,
}

impl Settings {
    /// `instrument` as it is usually played, at `hz`.
    #[inline]
    #[must_use]
    pub const fn usual(instrument: Instrument, hz: f32) -> Self {
        Self {
            instrument,
            hz,
            hardness: instrument.usual_hardness(),
            place: instrument.usual_place(),
            drop: 1.0,
            ring: 1.0,
            damp: 0.0,
            snares: 0.6,
            tension: 0.4,
        }
    }

    /// How long the note takes to fall by 60 dB with all of this, in seconds.
    #[inline]
    #[must_use]
    pub fn rings(&self) -> f32 {
        let rings = self.instrument.rings_for(self.hz) * self.ring;
        if self.instrument == Instrument::BassDrum {
            rings / (1.0 + rings * bass_loss(self.damp))
        } else if self.damp > 0.0 {
            both(rings, pressed_for(self.damp))
        } else {
            rings
        }
    }
}

/// One mode of a skin.
#[derive(Debug)]
struct Mode {
    /// Its pitch as a ratio to the mode that carries the note.
    ratio: f32,
    /// How many lines through the middle stand still.
    across: u32,
    /// Where the rim is along its shape: a zero of the Bessel function.
    rim: f32,
    /// How long it rings, in seconds, on the drum that was measured.
    ring: f32,
    /// Relative amplitude. A negative mode starts in the other direction.
    level: f32,
    /// How much of the next push it takes under a hand, relative to a free skin.
    muffled: f32,
}

/// The zeros of the Bessel functions, for `across` lines through the middle and
/// the first, second, and third circle (M. Abramowitz and I. A. Stegun,
/// *Handbook of Mathematical Functions*, 1964, table 9.5).
const ZEROS: [[f32; 3]; 6] = [
    [2.4048, 5.5201, 8.6537],
    [3.8317, 7.0156, 10.1735],
    [5.1356, 8.4172, 11.6198],
    [6.3802, 9.7610, 13.0152],
    [7.5883, 11.0647, 14.3725],
    [8.7715, 12.3386, 15.7002],
];

/// Short for [`Mode`]: its lines, its circle from 1, its ratio, and its ring.
const fn m(across: usize, circle: usize, ratio: f32, ring: f32) -> Mode {
    Mode {
        ratio,
        across: across as u32,
        rim: ZEROS[across][circle - 1],
        ring,
        level: 1.0,
        muffled: 1.0,
    }
}

/// `mode`, sounding `level` times as strongly as the others.
const fn strong(mode: Mode, level: f32) -> Mode {
    Mode { level, ..mode }
}

/// One bass mode, with the amplitudes of an open and a muffled blow.
const fn bass(mode: Mode, open: f32, held: f32) -> Mode {
    Mode {
        level: open,
        muffled: held / open,
        ..mode
    }
}

/// The wires under a snare drum.
#[derive(Debug)]
struct Wires {
    /// How loud they are compared with the skin.
    level: f32,
    /// How far the skin must move to throw them, as a share of a full blow.
    from: f32,
}

/// The numbers of one drum.
#[derive(Debug)]
struct Kind {
    /// The modes with a pitch of their own.
    modes: &'static [Mode],
    /// The note of the drum that was measured, in hertz. A smaller drum rings
    /// for less long.
    hz: f32,
    /// The highest of the drawn modes, in hertz, and how long one at 1000 Hz
    /// rings.
    top: f32,
    high_ring: f32,
    /// How much sharper a full blow starts, as a share of the pitch, and how
    /// fast that falls: the time constant in seconds.
    falls: [f32; 2],
    /// How long the softest and the hardest stroke push, in seconds.
    touch: [f32; 2],
    /// How the push follows the speed of the blow: with the speed to this
    /// power. [`HERTZ`] where no recording says otherwise.
    stiffens: f32,
    /// A fit to the upper clusters, where the recording gives one.
    drawn: Option<Clusters>,
    /// The stick it is usually played with, and where, from the rim at 0 to the
    /// middle at 1.
    usual: [f32; 2],
    wires: Option<Wires>,
}

/// The levels and decays of the few tones that stand for many.
#[derive(Debug)]
struct Clusters {
    /// Combined amplitude before the mallet and the slope colour the blow.
    level: f32,
    /// Power of the frequency ratio to the last low mode, for amplitude.
    tilt: f32,
    /// Power of 1 kHz divided by the frequency, for decay time.
    fall: f32,
}

// Where a number below names no source, it is our own round number, set
// by measuring in the lab.
//
// **The time of a push.** A drumstick stays on a skin for 5.5 to 8 ms (S. Dahl,
// *TMH-QPSR* 38(1), 1997), but it does not push evenly. The push still has
// strength up to a knee near 1.0 to 1.3 kHz, where it starts to fall by 16 to
// 25 dB an octave. One smooth push does the same when it is about 1.6 ms long,
// so that is the middle of the sticks here.

/// Pitches and rings of one 64 cm drum (R. Christian and others, 1984, as A. M.
/// Packer, *Acoustics of the Orchestral Kettledrum*, MSc, Durham, 1993, tables
/// 7.1 and 7.2). It is struck a quarter of the way in (Packer). No measured fall
/// of pitch was found, so it is small and our own.
const TIMPANI: Kind = Kind {
    modes: &[
        m(1, 1, 1.0, 0.8),
        m(0, 1, 0.81, 0.28),
        m(2, 1, 1.5, 1.7),
        m(0, 2, 1.65, 0.4),
        m(3, 1, 1.97, 2.7),
        m(1, 2, 2.0, 0.5),
        m(4, 1, 2.44, 1.7),
        m(0, 3, 2.71, 0.28),
        m(2, 2, 2.86, 0.5),
        m(5, 1, 2.91, 2.6),
    ],
    hz: 172.0,
    top: 3500.0,
    high_ring: 0.18,
    falls: [0.006, 0.08],
    touch: [0.007, 0.0008],
    usual: [0.4, 0.25],
    stiffens: HERTZ,
    drawn: None,
    wires: None,
};

/// A 14-inch tom with both skins at 116, 176, and 260 Hz, whose tail falls by 15
/// to 20 dB a second (J. Gärder, *Physical Modeling of Percussion Instruments*,
/// MSc, Chalmers, 2005). The fall is that of a 12-inch one struck very hard, 350
/// cents in about 0.15 s (Dahl, 1997). The higher ratios are an ideal skin's.
/// The short 1.75 mode, mallet and clusters are our own fit to VCSL Tom 1,
/// high drum, stick, v2 to v4, rr1 (CC0, 2026).
const TOM: Kind = Kind {
    modes: &[
        m(0, 1, 1.0, 1.6),
        m(1, 1, 1.52, 1.0),
        strong(m(0, 1, 1.75, 0.12), 3.0),
        m(2, 1, 2.14, 0.6),
        m(0, 2, 2.24, 0.5),
        m(3, 1, 2.65, 0.45),
        m(1, 2, 2.92, 0.4),
        m(4, 1, 3.16, 0.35),
        m(2, 2, 3.5, 0.3),
        m(0, 3, 3.6, 0.28),
        m(3, 2, 4.06, 0.25),
    ],
    hz: 116.0,
    top: 19_000.0,
    high_ring: 0.12,
    falls: [0.22, 0.075],
    touch: [0.006, 0.0001],
    usual: [0.95, 0.75],
    stiffens: -0.5,
    drawn: Some(Clusters {
        level: 4.0,
        tilt: -0.7,
        fall: 0.3,
    }),
    wires: None,
};

/// Pitches and fall from Fletcher and Bassett (1978, table II and figure 1).
/// The weights, short modes, rings and mallet are our own fit to VCSL Bass
/// Drum 2 (ff, mf1, mp1) and Bass Drum 1 (v7, v5, v3, rr1), CC0, 2026.
/// Ring at 3 gives the concert tail. At 1 it makes room for the next note.
const BASS_DRUM: Kind = Kind {
    modes: &[
        bass(m(0, 1, 1.0, 4.0), 1.0, 0.12),
        bass(m(1, 1, 1.55, 2.9), 0.8, 1.0),
        bass(m(1, 1, 2.1, 2.8), 0.8, 1.3),
        // The short opposing mode delays the peak of the muffled thump.
        bass(m(0, 1, 2.1, 0.25), 0.15, 6.5),
        bass(m(0, 1, 2.1, 0.075), -0.15, -6.5),
        m(2, 1, 2.4, 1.3),
        bass(m(0, 1, 2.75, 1.5), 0.27, 0.30),
        bass(m(0, 1, 3.0, 0.15), -4.2, -0.45),
        strong(m(0, 2, 3.28, 0.5), 0.4),
        strong(m(1, 1, 4.1, 1.4), 0.55),
        strong(m(1, 2, 4.6, 0.6), 0.3),
        strong(m(2, 1, 5.25, 1.2), 1.6),
        strong(m(2, 2, 6.0, 0.7), 0.5),
    ],
    hz: 40.0,
    top: 4000.0,
    high_ring: 0.2,
    falls: [0.09, 0.37],
    touch: [0.012, 0.00015],
    usual: [0.88, 0.8],
    stiffens: -0.8,
    drawn: Some(Clusters {
        level: 1.2,
        tilt: -0.6,
        fall: 0.6,
    }),
    wires: None,
};

/// Both skins together at 183, 275, 330, 344, 405, 451, and 595 Hz (T. D.
/// Rossing, *Physics Today*, March 1992). The fall is of a loose single skin,
/// 37 cents (A. Wagner, *Analysis of Drumbeats*, KTH, 2006). Rings, mallet,
/// clusters and wires are our own fit to VCSL Snare Drum, Modern 1, HitSN
/// v3, v6 and v9 and HitNS v2 and v6, rr1 (CC0, 2026).
const SNARE_DRUM: Kind = Kind {
    modes: &[
        strong(m(0, 1, 1.0, 0.6), 1.6),
        m(1, 1, 1.5, 0.65),
        strong(m(0, 1, 1.8, 0.4), 0.50),
        strong(m(1, 1, 1.88, 0.65), 0.8),
        strong(m(2, 1, 2.21, 0.27), 1.2),
        strong(m(0, 2, 2.46, 0.24), -0.8),
        strong(m(0, 2, 3.25, 0.25), 0.5),
        m(3, 1, 3.6, 0.5),
        m(1, 2, 4.1, 0.35),
        m(4, 1, 4.6, 0.3),
    ],
    hz: 183.0,
    top: 16_000.0,
    high_ring: 0.1,
    falls: [0.022, 0.02],
    touch: [0.004, 0.0001],
    usual: [0.89, 0.8],
    stiffens: -0.5,
    drawn: Some(Clusters {
        level: 2.0,
        tilt: -0.8,
        fall: 0.3,
    }),
    wires: Some(Wires {
        level: 6.0,
        from: 0.035,
    }),
};

/// One drum with a single skin and an open frame, at 177, 310, 426, 520, and 663
/// Hz (G. Tronel, student report, University of Illinois, 2010). No measured
/// decay was found.
const FRAME_DRUM: Kind = Kind {
    modes: &[
        m(0, 1, 1.0, 0.7),
        m(1, 1, 1.75, 0.8),
        m(2, 1, 2.41, 0.6),
        m(0, 2, 2.94, 0.35),
        m(3, 1, 3.3, 0.4),
        m(1, 2, 3.75, 0.3),
        m(4, 1, 4.1, 0.3),
        m(2, 2, 4.6, 0.22),
        m(5, 1, 4.95, 0.22),
        m(0, 3, 5.3, 0.16),
    ],
    hz: 177.0,
    top: 6000.0,
    high_ring: 0.06,
    falls: [0.03, 0.05],
    touch: [0.005, 0.0004],
    usual: [0.45, 0.45],
    stiffens: HERTZ,
    drawn: None,
    wires: None,
};

/// A goblet-shaped drum played with bare hands. The skin's modes are one
/// measured doumbek's, at 313, 440, 565, 787, 845, and 962 Hz (K. Sørensen,
/// student report, University of Illinois, 2009). The deep tone is the air in
/// the shell, which a djembe has at 70 to 80 Hz under a skin near 350 Hz
/// (Rossing, *Acoust. Sci. & Tech.* 22(3), 2001). A mix of two drums, and so not
/// named after either. No measured decay was found.
const HAND_DRUM: Kind = Kind {
    modes: &[
        m(0, 1, 1.0, 0.35),
        m(0, 1, 0.24, 0.4),
        m(1, 1, 1.41, 0.35),
        m(0, 2, 1.81, 0.25),
        m(1, 2, 2.51, 0.2),
        m(3, 1, 2.7, 0.25),
        m(2, 2, 3.07, 0.18),
        m(4, 1, 3.3, 0.18),
        m(0, 3, 3.6, 0.12),
        m(5, 1, 3.9, 0.14),
    ],
    hz: 313.0,
    top: 7000.0,
    high_ring: 0.045,
    falls: [0.02, 0.04],
    touch: [0.007, 0.0005],
    usual: [0.5, 0.4],
    stiffens: HERTZ,
    drawn: None,
    wires: None,
};

/// The bass drum of a drum kit: 50 to 56 cm across, with a batter skin, a
/// skin in front, and the air shut between them, and usually something soft
/// inside that lies on the batter skin. The air couples the two skins, so the
/// lowest mode splits in two, one with the skins moving together and one with
/// them moving apart, as on the snare drum and the tom (T. D. Rossing,
/// *Physics Today*, March 1992). The soft filling takes energy from every
/// mode, so the partner just above the note dies within 0.1 s and the note
/// rings on a little. The beater is a felt or plastic head on a pedal, which
/// touches for a few milliseconds. It wakes the skin's dense high modes, and
/// the filling stops them within a few milliseconds: the click. The levels
/// and rings are our own fit to the damped kick of Karoryfer Big Rusty Drums,
/// velocity layers 10 and 11, rr1 (CC0, 2026): the note is the strongest part,
/// and the highs fall by 20 dB in 2 to 5 ms. That drum is tuned near 30 Hz;
/// the note here is higher, and the pitch cable reaches it.
const KICK_DRUM: Kind = Kind {
    modes: &[
        strong(m(0, 1, 1.0, 0.45), 0.8),
        strong(m(0, 1, 1.06, 0.07), 0.8),
        strong(m(0, 1, 1.43, 0.08), 0.5),
        strong(m(0, 1, 1.84, 0.12), 0.25),
        strong(m(0, 2, 2.88, 0.07), 0.15),
        strong(m(0, 2, 3.41, 0.06), 0.12),
        strong(m(0, 2, 4.3, 0.05), 0.1),
    ],
    hz: 50.0,
    top: 8000.0,
    high_ring: 0.015,
    falls: [0.3, 0.06],
    touch: [0.004, 0.00008],
    usual: [0.6, 0.85],
    stiffens: HERTZ,
    drawn: Some(Clusters {
        level: 1.4,
        tilt: 0.0,
        fall: 0.3,
    }),
    wires: None,
};

/// How far a push at the rim may lie, as a share of the way from the middle: at
/// the rim itself the skin does not move.
const OUTERMOST: f32 = 0.94;

/// How many tones the hoop and shell of a snare drum ring with.
const HOOP: usize = 32;

/// Where the stick starts to catch the hoop as well as the skin, as a share
/// of the way from the rim to the middle.
const RIM: f32 = 0.12;

/// How strongly the hoop rings for a full rimshot, compared with the skin.
const HOOP_GAIN: f32 = 0.75;

/// The lowest and highest tone of the hoop and shell, in hertz, and how long
/// each rings, in seconds for 60 dB. Our own fit to VCSL Snare Drum, Modern 3,
/// rimshot v2 and v4, rr1, against HitSN v5 (CC0, 2026): a rimshot adds many
/// close peaks from 360 to 1400 Hz, 11 to 22 dB above their neighbours. The
/// skin's own fall is longer than the hoop's in the recording, so the rings
/// are shorter here than the 0.5 to 1.2 s the peaks seem to last.
const HOOP_TONES: [f32; 2] = [360.0, 1400.0];
const HOOP_RINGS: [f32; 2] = [0.6, 0.3];

/// How the hoop's tones weaken as they rise: with their pitch to this power,
/// negated. Our own fit to the same takes: the rimshot's added peaks are
/// strongest near 400 Hz and 10 to 15 dB weaker by 1 kHz.
const HOOP_TILT: f32 = 1.5;

/// How much of a stroke at `place`, from 0 at the rim, catches the hoop.
fn on_the_hoop(place: f32) -> f32 {
    let off = (1.0 - place / RIM).max(0.0);
    off * off
}

/// How much of the skin's motion fully thrown wires take in each sample, at
/// 48 kHz. Each wire that lands on the lower skin takes some of its energy. Our own fit to VCSL Snare Drum, Modern 1, v6 (CC0,
/// 2026): with the wires on, 200 to 250 Hz falls about nine times faster than
/// with them off (about 1,000 dB a second against 110), and the skin's one
/// clear tone breaks into a cluster of close peaks.
const WIRES_TAKE: f32 = 0.008;

/// How much of [`WIRES_TAKE`] wires at rest on the skin take: they lie on it
/// even when no stroke throws them.
const WIRES_REST: f32 = 0.25;

/// A stick has a width, so the middle is never struck alone.
const INNERMOST: f32 = 0.06;

/// The place and the stick as a share of the skin's radius.
fn from_middle(place: f32) -> f32 {
    (1.0 - place).clamp(INNERMOST, OUTERMOST)
}

/// How many modes a drum has, the drawn ones included.
const MODES: usize = 32;

/// Extra loss in 60 dB steps per second. The bass needs a light touch on
/// the low half of the knob. Our own fit to VCSL Bass Drum 1 (v3, v5, v7,
/// rr1, 2026) puts the muffled blow at half and keeps the 30 ms stop at full.
fn bass_loss(damp: f32) -> f32 {
    damp.powi(8) / 0.03
}

/// How long a hand that lies on the skin by `damp`, from 0 to 1, takes to stop it, in
/// seconds for 60 dB.
fn pressed_for(damp: f32) -> f32 {
    3.0 * (0.03f32 / 3.0).powf(damp)
}

/// Samples between two looks at what has changed.
const LOOK: u32 = 32;

/// The loudness every note is brought to at full strength, as an amplitude.
const LOUD: f32 = 0.16;

/// The highest one note may reach, as [`Reach`] guesses it.
const MOST: f32 = 0.45;

/// The highest the skin may reach when a blow lands while it still rings.
const MOST_TOGETHER: f32 = 0.8;

/// How high a sum of modes reaches. All of them at once is their sum, which
/// hardly ever happens, and the root of their squares is too little. This is
/// the mean of the two, as a ratio.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Reach {
    sum: f32,
    squares: f32,
}

impl Reach {
    /// Adds a mode of this height.
    fn add(&mut self, height: f32) {
        self.sum += height;
        self.squares += height * height;
    }

    /// The guess.
    fn height(self) -> f32 {
        (self.sum * self.squares.sqrt()).sqrt()
    }
}

/// How much of the difference in loudness between sticks and places is taken
/// away.
const EVENED: f32 = 0.7;

/// How long the ear adds up a short sound, in seconds.
const LOUDNESS_SECONDS: f32 = 0.2;

/// How the touch follows the speed of the blow: with the speed to this power, as
/// for a contact that stiffens as Hertz found.
const HERTZ: f32 = -0.2;

/// The most the skin can be stretched. A full blow gives 1.
const MOST_PULL: f32 = 1.5;

/// The shape of a mode at `r` from the middle, from -0.6 to 1.
fn moves(mode: &Mode, r: f32) -> f32 {
    bessel(mode.across, f64::from(mode.rim * r)) as f32
}

/// How high a mode at `hz` goes while a push of `seconds` is on it, compared with a
/// push in no time at all. Under a long push the skin follows the stick, and
/// that is higher than what rings on after it.
fn pushed(hz: f32, seconds: f32) -> f32 {
    1.0 / (1.0 + PI * hz * seconds)
}

/// One mode as it is tuned now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Heard {
    hz: f32,
    seconds: f32,
    level: f32,
}

/// How much of its height the swing keeps from one look to the next, at 48 kHz.
const SWING_KEEPS: f32 = 0.97;

/// One drum.
///
/// ```
/// use kudelma_dsp::skins::{Instrument, Settings, Skin};
///
/// let mut skin = Skin::new(48_000.0, 1);
/// let tom = Settings::usual(Instrument::Tom, 110.0);
/// let first = skin.tick(&tom, Some(1.0));
/// assert!(first.is_finite());
/// assert!((0..480).any(|_| skin.tick(&tom, None) != 0.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin {
    instrument: Instrument,
    rate: f32,
    ring: Ring<MODES>,
    modes: [Heard; MODES],
    mallet: Mallet,
    hz: f32,
    /// What brings a usual blow on this note to [`LOUD`], and how loud it is
    /// before that. It is part of the blow and not of the modes, so a note that
    /// still rings keeps its level when the skin is tuned to the next.
    even: f32,
    usual: f32,
    made: Option<[f32; 2]>,
    /// How far blows have stretched the skin, from 0, and how much of it stays
    /// from one look to the next.
    pull: f32,
    eases: f32,
    /// How much sharper the modes are now.
    sharp: f32,
    held: f32,
    /// The hand in place for the next blow.
    damp: f32,
    wait: u32,
    /// One stream per voice. Only one drum can sound at a time.
    seed: u32,
    rattle: Rattle,
    /// The hoop and shell of a snare drum, and how much of the stroke
    /// they took.
    hoop: Ring<HOOP>,
    rim: f32,
    wash: Wash,
    /// What is left of another drum that a stroke cut off.
    parting: Parting,
    /// The highest sample since the last look, and how far it swings.
    highest: f32,
    swing: f32,
    swing_keeps: f32,
}

impl Skin {
    /// A drum at rest, at a sample rate above 0. `seed`, which is not 0, picks
    /// the noise of the wires and the bass drum.
    #[inline]
    #[must_use]
    pub fn new(rate: f32, seed: u32) -> Self {
        debug_assert!(rate > 0.0 && seed != 0);
        let mut skin = Self {
            instrument: Instrument::Tom,
            rate,
            ring: Ring::new(rate),
            modes: [Heard::default(); MODES],
            mallet: Mallet::new(),
            hz: 0.0,
            even: 1.0,
            usual: 1.0,
            made: None,
            pull: 0.0,
            eases: 0.0,
            sharp: 1.0,
            held: 1.0,
            damp: 0.0,
            wait: 0,
            seed,
            rattle: Rattle::new(rate),
            hoop: Ring::new(rate),
            rim: 0.0,
            wash: Wash::new(),
            parting: Parting::new(rate),
            highest: 0.0,
            swing: 0.0,
            swing_keeps: SWING_KEEPS.powf(48_000.0 / rate),
        };
        for k in 0..HOOP {
            // Even steps in pitch, each moved by a share of a step that never
            // repeats, as for the drawn modes of the skin.
            let i = k as f32;
            let way = (i + 0.5 + 0.8 * ((i * 0.618_034).fract() - 0.5)) / HOOP as f32;
            let [low, high] = HOOP_TONES;
            let hz = low * (high / low).powf(way);
            let seconds = HOOP_RINGS[0] + (HOOP_RINGS[1] - HOOP_RINGS[0]) * way;
            let sign = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
            // The higher tones of the hoop and shell are weaker.
            let level = sign * (low / hz).powf(HOOP_TILT) / (HOOP as f32).sqrt();
            skin.hoop.set(k, hz, seconds, level);
        }
        skin.become_one(Instrument::Tom);
        skin
    }

    /// Back to the state of [`new`](Self::new) with `seed`.
    #[inline]
    pub fn reset(&mut self, seed: u32) {
        *self = Self::new(self.rate, seed);
    }

    /// Starts the drum's noise again from `seed`, which is not 0. The skin
    /// rings on.
    #[inline]
    pub fn reseed(&mut self, seed: u32) {
        debug_assert!(seed != 0);
        self.seed = seed;
    }

    /// How far it swings now, near 1 for a hard stroke.
    #[inline]
    #[must_use]
    pub const fn swing(&self) -> f32 {
        self.swing
    }

    /// How far the wires are thrown now, near 1 after a hard stroke, and 0 on a
    /// drum with none.
    #[inline]
    #[must_use]
    pub fn rattles(&self) -> f32 {
        self.rattle.landing / MOST
    }

    /// Which drum it is since the last stroke.
    #[inline]
    #[must_use]
    pub const fn instrument(&self) -> Instrument {
        self.instrument
    }

    /// Turns into `instrument`, at rest.
    fn become_one(&mut self, instrument: Instrument) {
        self.instrument = instrument;
        self.ring.stop();
        self.hz = 0.0;
        self.made = None;
        self.pull = 0.0;
        self.sharp = 1.0;
        self.eases = (-(LOOK as f32) / (instrument.kind().falls[1] * self.rate)).exp();
        self.rattle.rest();
        self.hoop.stop();
        self.rim = 0.0;
        self.wash = Wash::new();
    }

    /// How long a stick pushes, in seconds, for a full blow.
    fn touch(&self, hardness: f32) -> f32 {
        let [soft, hard] = self.instrument.kind().touch;
        soft * (hard / soft).powf(hardness)
    }

    /// How much of a push mode `k` takes at `r` from the middle.
    fn takes(&self, k: usize, r: f32) -> f32 {
        match self.instrument.kind().modes.get(k) {
            Some(mode) => moves(mode, r),
            // Each drawn mode stands for many, so no place leaves it out. There
            // are more of them that move near the rim.
            None => 0.3 * (1.0 + r) * if k.is_multiple_of(2) { 1.0 } else { -1.0 },
        }
    }

    /// Works out each mode for this note, before it is evened out.
    fn lay_out(&mut self) {
        let kind = self.instrument.kind();
        let smaller = (kind.hz / self.hz).sqrt();
        let measured = kind.modes.len();
        let last = self.hz * kind.modes[measured - 1].ratio;
        let many = (MODES - measured) as f32;
        for k in 0..MODES {
            self.modes[k] = if let Some(mode) = kind.modes.get(k) {
                Heard {
                    hz: self.hz * mode.ratio,
                    seconds: mode.ring * smaller,
                    level: mode.level,
                }
            } else {
                // Even steps in pitch, each moved by a share of a step that
                // never repeats.
                let i = (k - measured) as f32;
                let way = (i + 0.5 + 0.8 * ((i * 0.618_034).fract() - 0.5)) / many;
                let hz = last * 1.08 * (kind.top / last).powf(way);
                let (level, fall) = match &kind.drawn {
                    Some(fit) => (fit.level / many.sqrt() * (hz / last).powf(fit.tilt), fit.fall),
                    None => (0.9 / many.sqrt(), 0.7),
                };
                Heard {
                    hz,
                    seconds: kind.high_ring * smaller * (1000.0 / hz).powf(fall),
                    level,
                }
            };
            if self.modes[k].hz > 19_000.0 || (k >= measured && last >= kind.top) {
                self.modes[k].level = 0.0;
            }
        }
        // Brings the note to one loudness, struck as it usually is.
        let touch = self.touch(kind.usual[0]);
        let r = from_middle(kind.usual[1]);
        let [loud, most] = self.wakes(touch, r);
        self.even = if loud > 0.0 {
            (LOUD / loud).min(MOST / most)
        } else {
            0.0
        };
        self.usual = loud;
    }

    /// How loud a full blow is that pushes for `touch` seconds at `r` from the
    /// middle, and how high its modes reach.
    fn wakes(&self, touch: f32, r: f32) -> [f32; 2] {
        let (mut loud, mut reach) = (0.0, Reach::default());
        for (k, mode) in self.modes.iter().enumerate() {
            let height = (mode.level * self.takes(k, r)).abs();
            let rings = height * wakes(mode.hz, touch);
            let falls = 2.0 * LN_1000 / mode.seconds;
            let time = (1.0 - (-falls * LOUDNESS_SECONDS).exp()) / (falls * LOUDNESS_SECONDS);
            loud += (rings * heard(mode.hz)).powi(2) * time;
            reach.add(rings.max(height * pushed(mode.hz, touch)));
        }
        [loud.sqrt(), reach.height()]
    }

    /// What the strength of a blow is multiplied by. A hard stick wakes many
    /// more modes than a soft one, and a blow near the rim wakes few. Most of
    /// that is evened out, so a control changes the sound more than the level.
    fn evens(&self, touch: f32, r: f32) -> f32 {
        let [loud, most] = self.wakes(touch, r);
        if loud == 0.0 {
            return 0.0;
        }
        let mut rings = Reach::default();
        (0..MODES).for_each(|k| rings.add(self.ring.height(k)));
        // A skin that is stretched already moves less for the next blow.
        let room = (MOST_TOGETHER - rings.height()).clamp(0.1, MOST);
        // A soft mallet can miss every mode high above the playing range.
        // Do not store a huge push that a falling Pitch cable could release.
        let ceiling = (self.instrument.kind().hz / self.hz).clamp(LOUD, MOST);
        (self.even * (self.usual / loud).powf(EVENED))
            .min(room / most)
            .min(ceiling)
    }

    /// Strikes the skin.
    fn strike(&mut self, hardness: f32, place: f32, velocity: f32) {
        let r = from_middle(place);
        let touch = self.touch(hardness);
        let strength = velocity * self.evens(touch, r);
        let kind = self.instrument.kind();
        let touch = touch * velocity.max(0.01).powf(kind.stiffens);
        self.mallet.strike(touch, strength, self.rate);
        let muffled = (2.0 * self.damp).min(1.0);
        let bright = velocity.sqrt();
        for k in 0..MODES {
            let mut share = self.takes(k, r);
            if self.instrument == Instrument::BassDrum {
                // Change only what the incoming blow excites. Changing a gain
                // after the resonator would also move the previous stroke.
                if let Some(mode) = kind.modes.get(k) {
                    share *= 1.0 + muffled * (mode.muffled - 1.0);
                }
                if self.modes[k].hz > 2.2 * self.hz {
                    share *= bright;
                }
            }
            self.ring.take(k, share);
        }
        if self.instrument == Instrument::BassDrum {
            self.wash.strike(touch, r, bright, muffled);
        }
        self.pull = (self.pull + velocity * velocity).min(MOST_PULL);
        // A stick that lands at the rim of a snare drum hits the hoop too.
        self.rim = if kind.wires.is_some() {
            HOOP_GAIN * on_the_hoop(place)
        } else {
            0.0
        };
    }

    /// Follows the note, the settings, and the stretch of the skin.
    fn look(&mut self, hz: f32, drop: f32, ring: f32, damp: f32) {
        let moved = self.hz != hz || self.made.is_none();
        if moved {
            self.hz = hz;
            self.lay_out();
        }
        self.pull = flushed(self.pull * self.eases);
        // The pitch goes with the root of the tension, and the stretch with the
        // square of how far the skin moves (Fletcher and Bassett, 1978, eq. 7).
        let full = (1.0 + self.instrument.kind().falls[0]).powi(2) - 1.0;
        let sharp = if self.pull < 1e-4 {
            1.0
        } else {
            (1.0 + drop * full * self.pull).sqrt()
        };
        let wanted = Some([hz, ring]);
        let retune = moved || self.made != wanted;
        if retune || self.sharp != sharp {
            self.made = wanted;
            self.sharp = sharp;
            let kind = self.instrument.kind();
            for (k, mode) in self.modes.iter().enumerate() {
                // A cluster stands in for many close modes. A single sliding
                // line would stand out. It still follows the tuning cable.
                let cluster = kind.drawn.is_some() && k >= kind.modes.len();
                if retune || !cluster {
                    let hz = if cluster { mode.hz } else { mode.hz * sharp };
                    if mode.level == 0.0 {
                        self.ring.silence(k);
                    } else {
                        self.ring.set(k, hz, mode.seconds * ring, mode.level);
                    }
                }
            }
            if retune && self.instrument == Instrument::BassDrum {
                let larger = self.hz / kind.hz;
                self.wash.tune(self.rate, larger, (ring / larger).sqrt());
            }
        }
        self.ring.rest();
        self.damp = damp;
        self.held = if damp == 0.0 {
            1.0
        } else if self.instrument == Instrument::BassDrum {
            (-LN_1000 * bass_loss(damp) / self.rate).exp()
        } else {
            (-LN_1000 / (pressed_for(damp) * self.rate)).exp()
        };
    }
}

impl Skin {
    /// The next sample. `strike` is the strength of a stroke that lands now, from
    /// 0 to 1.
    ///
    /// The drum, the stick, and the place act at the next stroke. The other
    /// settings act at once, with no click.
    #[inline]
    pub fn tick(&mut self, settings: &Settings, strike: Option<f32>) -> f32 {
        debug_assert!(settings.hz > 0.0 && settings.ring > 0.0);
        debug_assert!((0.0..=1.0).contains(&settings.damp));
        debug_assert!(strike.is_none_or(|v| (0.0..=1.0).contains(&v)));
        let Settings {
            hz, drop, ring, damp, ..
        } = *settings;
        if let Some(velocity) = strike {
            if self.instrument != settings.instrument {
                self.parting.cut();
                self.become_one(settings.instrument);
            }
            // The note is laid out first, as the strength of the blow asks
            // which modes it wakes.
            self.look(hz, drop, ring, damp);
            self.strike(settings.hardness, settings.place, velocity);
            self.wait = 0;
        }
        if self.wait == 0 {
            self.wait = LOOK;
            self.look(hz, drop, ring, damp);
            self.swing = flushed((self.highest / MOST).max(self.swing * self.swing_keeps));
            self.highest = 0.0;
        }
        self.wait -= 1;
        let (push, keep) = self.mallet.tick();
        // Thrown wires load the lower skin, so the skin's tone dies sooner and
        // its lines blur.
        let loaded = if self.instrument.kind().wires.is_some() && settings.snares > 0.0 && !self.ring.is_still() {
            let thrown = WIRES_REST + (self.rattle.landing / MOST).min(1.0);
            1.0 - WIRES_TAKE * (48_000.0 / self.rate) * settings.snares * thrown
        } else {
            1.0
        };
        let mut skin = self.ring.tick(push, keep * self.held * loaded);
        if self.rim > 0.0 || !self.hoop.is_still() {
            skin += self.hoop.tick(push * self.rim, keep);
        }
        self.highest = self.highest.max(skin.abs());
        if let Some(wires) = &self.instrument.kind().wires {
            skin += self
                .rattle
                .tick(skin, wires, [settings.snares, settings.tension, damp], &mut self.seed);
        } else if self.instrument == Instrument::BassDrum {
            skin += self.wash.tick(push, keep * self.held, &mut self.seed);
        }
        self.parting.tick(skin)
    }
}

#[cfg(test)]
mod tests;
