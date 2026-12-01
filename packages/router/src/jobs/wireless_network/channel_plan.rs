//! The channel planner: which channel and width would serve this Wi-Fi best.
//!
//! In plain words: Wi-Fi networks share the air. Two networks on the same
//! channel take turns, like two people sharing one phone line. Two whose
//! channels only partly overlap talk over each other, which is worse. A
//! wider channel carries more at once but touches more neighbours, and some
//! 5 GHz channels are shared with radar, which the router must listen for
//! first and give way to. The planner gives every channel and width this
//! radio may use a number of points against it (fewer is better), from what
//! the radio heard, and names the best one for the owner's goal: speed,
//! stability, or a balance of the two. It never changes the channel itself:
//! the owner applies its recommendation as a normal plan (devices join
//! again; Keep, or the old channel comes back).
//!
//! What it uses, all read without disturbing anyone, except the survey the
//! owner asks for: the radio's rules (`iw phy`: which channels it may start
//! a network on, radar, the power each allows), how busy each channel was
//! and its noise (`iw dev <radio> survey dump`), and the networks heard in
//! the owner's last survey (`iw dev <radio> scan dump`, each with the block
//! it sends on). Nothing in this file reads or runs anything: it is a pure
//! function of what the job's ways saw, tested against the board's
//! recordings and made-up neighbourhoods.
//!
//! **The points** (hundredths of a point inside, whole points on the page;
//! every weight is a parameter in [`PARAMETERS`], under Advanced details):
//!
//! | Term | Points | Why |
//! |---|---|---|
//! | Same channel | [`SHARING`] x loudness, per network whose main channel is ours | it takes turns with us (CSMA/CA) |
//! | Overlap | [`OVERLAP`] x loudness, per other network whose block shares a 20 MHz part with ours (2.4 GHz: channels within 4) | it is heard as noise, not waited for |
//! | Busy air | [`BUSY`] x the busiest part's share of busy time | others already use that time |
//! | Noise | [`NOISE`] per dB of noise above [`QUIET_NOISE`] | less signal over noise, slower rates |
//! | Range | [`RANGE`] per dB below the band's strongest allowed power, plus 3 dB per doubling of width | the same power spread wider reaches less far |
//! | 2.4 GHz | [`BAND_2_4`] | three clean channels, old devices, Bluetooth and microwave ovens share it |
//! | Radar | [`SPEED_RADAR`] or [`STABILITY_RADAR`] | a wait of at least 60 s at every start, and a forced move when radar is heard |
//! | Width | minus [`SPEED_WIDTH`] per doubling of width (speed only) | twice as wide carries about twice as much |
//!
//! Loudness runs from 0 % for a network heard at [`FAINT`] or fainter to
//! 100 % at [`LOUD`] or louder (a network whose strength was not reported
//! counts fully). The goals: **speed** adds the width bonus and the smaller
//! radar cost, so it picks the widest clean block; **stability** has no
//! width bonus and the larger radar cost, so it picks a narrow channel
//! without radar, with the least overlap and busy time; **balanced** takes
//! half of each. A move is recommended only when it wins by at least
//! [`BETTER_BY`] points, so a small difference never asks every device to
//! join again.
//!
//! Expert terms: co-channel and adjacent-channel interference; CCA (clear
//! channel assessment: a station defers to a decodable OFDM preamble from
//! -82 dBm and to any energy from -62 dBm, IEEE 802.11-2020 17.3.10.6);
//! channel bonding (HT40, VHT80, VHT160); the 2.4 GHz channel raster of 5
//! MHz against a 22 MHz wide DSSS signal (clause 15), so only 1, 6 and 11
//! do not overlap; DFS (dynamic frequency selection: a channel availability
//! check of at least 60 s, a move within 10 s and 30 minutes off the channel
//! after radar is heard, FCC 47 CFR 15.407(h) and KDB 905462, ETSI EN 301
//! 893); power spectral density (the same power over twice the bandwidth is
//! 3 dB less per MHz).

use std::borrow::Cow;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use wick_core::{Parameter, Tuning};

use super::{check_channel, check_radio, radar_wait_seconds, Band, Settings, BLOCKS_80, CHANNELS_5};
use crate::programs::iw::{channel_frequency, ChannelLoad, Neighbour, RadioRules, CHANNEL_MHZ};

// ---------------------------------------------------------------------------
// The weights: each one a parameter the owner can tune.
// ---------------------------------------------------------------------------

pub const FAINT: Parameter = Parameter {
    key: "planner_faint_dbm",
    label: "Networks count from",
    help: "A network heard this faintly or fainter counts for nothing when channels are compared; louder ones count more, up to \"Networks count fully from\".",
    unit: "dBm",
    default: -90,
    min: -100,
    max: -40,
};

pub const LOUD: Parameter = Parameter {
    key: "planner_loud_dbm",
    label: "Networks count fully from",
    help: "A network heard this loudly or louder counts fully when channels are compared (from -62 dBm a radio waits for any signal, IEEE 802.11 CCA).",
    unit: "dBm",
    default: -60,
    min: -90,
    max: -20,
};

pub const SHARING: Parameter = Parameter {
    key: "planner_same_channel_points",
    label: "Points per network on the same channel",
    help: "Points against a channel for each loud network whose main channel it is: the two take turns, so each gets less of the air.",
    unit: "points",
    default: 10,
    min: 0,
    max: 100,
};

pub const OVERLAP: Parameter = Parameter {
    key: "planner_overlap_points",
    label: "Points per overlapping network",
    help: "Points against a channel for each loud network that overlaps it without sharing its main channel. They do not take turns: each hears the other as noise, which is worse than sharing, so this is higher.",
    unit: "points",
    default: 15,
    min: 0,
    max: 100,
};

pub const BUSY: Parameter = Parameter {
    key: "planner_busy_points",
    label: "Points for air that is always busy",
    help: "Points against a channel whose air the radio found busy all the time it listened; half busy is half of this.",
    unit: "points",
    default: 40,
    min: 0,
    max: 200,
};

pub const QUIET_NOISE: Parameter = Parameter {
    key: "planner_quiet_noise_dbm",
    label: "Noise counts from",
    help: "Noise at or below this level costs nothing; each dB above it costs \"Points per dB of noise\".",
    unit: "dBm",
    default: -95,
    min: -120,
    max: -50,
};

pub const NOISE: Parameter = Parameter {
    key: "planner_noise_points",
    label: "Points per dB of noise",
    help: "Points against a channel for each dB its noise is above \"Noise counts from\": more noise means slower rates.",
    unit: "points per dB",
    default: 2,
    min: 0,
    max: 20,
};

pub const RANGE: Parameter = Parameter {
    key: "planner_range_points",
    label: "Points per dB of range lost",
    help: "Points for each dB a channel reaches less far: the rules allow less power there than on the band's strongest channels, or a wider block spreads the same power thinner (3 dB each time the width doubles).",
    unit: "points per dB",
    default: 1,
    min: 0,
    max: 20,
};

pub const BAND_2_4: Parameter = Parameter {
    key: "planner_2_4_ghz_points",
    label: "Points for the 2.4 GHz band",
    help: "Points against every 2.4 GHz channel: only three do not overlap, older and slower devices share it, and so do Bluetooth and microwave ovens. It reaches further through walls.",
    unit: "points",
    default: 20,
    min: 0,
    max: 200,
};

pub const SPEED_WIDTH: Parameter = Parameter {
    key: "planner_speed_width_points",
    label: "Speed: points won per doubling of width",
    help: "With the speed goal: points taken off a channel each time its width doubles (40 MHz once, 80 twice, 160 three times), since twice as wide carries about twice as much. Stability gets none; balanced half.",
    unit: "points",
    default: 15,
    min: 0,
    max: 100,
};

pub const SPEED_RADAR: Parameter = Parameter {
    key: "planner_speed_radar_points",
    label: "Speed: points for a radar channel",
    help: "With the speed goal: points against a channel shared with radar. Small: a clean wide radar channel is often the fastest. Balanced takes the middle of this and the stability one.",
    unit: "points",
    default: 5,
    min: 0,
    max: 200,
};

pub const STABILITY_RADAR: Parameter = Parameter {
    key: "planner_stability_radar_points",
    label: "Stability: points for a radar channel",
    help: "With the stability goal: points against a channel shared with radar. After every start the Wi-Fi waits at least 60 s, and when radar is heard it must leave within 10 s and stay off that channel for 30 minutes.",
    unit: "points",
    default: 30,
    min: 0,
    max: 200,
};

pub const BETTER_BY: Parameter = Parameter {
    key: "planner_better_by_points",
    label: "Suggest a move from",
    help: "A move to another channel is suggested only when it is at least this many points better than the channel in use: every device must join again after a move, so a small gain is not worth it.",
    unit: "points",
    default: 10,
    min: 0,
    max: 100,
};

/// The planner's weights, in the order the form shows them.
pub const PARAMETERS: &[Parameter] =
    &[FAINT, LOUD, SHARING, OVERLAP, BUSY, QUIET_NOISE, NOISE, RANGE, BAND_2_4, SPEED_WIDTH, SPEED_RADAR, STABILITY_RADAR, BETTER_BY];

// ---------------------------------------------------------------------------
// Physics and rules, not tunables.
// ---------------------------------------------------------------------------

/// How much less power per MHz a block twice as wide has, in mBm
/// (hundredths of a dB): 10 x log10(2) = 3.01 dB.
pub const SPREAD_PER_DOUBLING_MBM: i64 = 301;

/// A 2.4 GHz signal is 22 MHz wide (the DSSS transmit mask, IEEE
/// 802.11-2020 clause 15), 1 MHz more on each side than its 20 MHz
/// channel: so 2.4 GHz channels 4 apart (5 MHz each) still overlap, and
/// 5 apart (1 and 6, 6 and 11) do not.
pub const SKIRT_2_4_MHZ: u32 = 1;

/// The first channel of each 160 MHz block of eight 20 MHz channels in the
/// US (channel centres 50 and 114, Annex E). Both hold radar channels.
pub const BLOCKS_160: &[u32] = &[36, 100];

/// The widest block wick sets today (the job's widths go to 80 MHz); wider
/// ones are scored for comparison only.
pub const WIDEST_SETTABLE_MHZ: u32 = 80;

/// The widths the planner scores, in MHz.
pub const WIDTHS_SCORED: [u32; 4] = [20, 40, 80, 160];

/// Why 40 MHz on 2.4 GHz is never suggested while networks are heard there,
/// and is warned about when chosen: the band has room for only three
/// channels that do not overlap, and a 40 MHz block covers two of them.
pub const TWO_FOUR_WIDE: &str = "40 MHz on 2.4 GHz covers two of the three channels that never overlap (1, 6 and 11), so it talks over the networks around and slows them down, and hostapd narrows it to 20 MHz anyway when it hears them (20/40 MHz coexistence)";

/// A busy share below this many tenths of a percent is not worth a word in
/// "what to expect" (10 %).
const BUSY_WORTH_SAYING_PER_MILLE: u16 = 100;

/// How many reasons a recommendation gives.
const REASONS_GIVEN: usize = 3;

// ---------------------------------------------------------------------------
// The goal and the weights in use.
// ---------------------------------------------------------------------------

/// What the owner wants most from the channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal {
    /// Half of speed and half of stability.
    #[default]
    #[serde(rename = "balanced")]
    Balanced,
    /// The widest clean block, radar or not.
    #[serde(rename = "speed")]
    Speed,
    /// A narrow channel without radar, overlap or busy air.
    #[serde(rename = "stability")]
    Stability,
}

impl Goal {
    pub fn word(self) -> &'static str {
        match self {
            Goal::Balanced => "balanced",
            Goal::Speed => "speed",
            Goal::Stability => "stability",
        }
    }

    /// "for speed", "for stability", "for a balance of speed and stability".
    pub fn aim(self) -> &'static str {
        match self {
            Goal::Balanced => "for a balance of speed and stability",
            Goal::Speed => "for speed",
            Goal::Stability => "for stability",
        }
    }

    pub fn from_word(word: &str) -> Option<Goal> {
        [Goal::Balanced, Goal::Speed, Goal::Stability].into_iter().find(|g| g.word() == word)
    }
}

/// The weights in use: each parameter's chosen value, or its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weights {
    pub faint_dbm: i64,
    pub loud_dbm: i64,
    pub sharing: i64,
    pub overlap: i64,
    pub busy: i64,
    pub quiet_noise_dbm: i64,
    pub noise: i64,
    pub range: i64,
    pub band_2_4: i64,
    pub speed_width: i64,
    pub speed_radar: i64,
    pub stability_radar: i64,
    pub better_by: i64,
}

impl Weights {
    pub fn of(tuning: &Tuning) -> Weights {
        Weights {
            faint_dbm: tuning.get(&FAINT),
            loud_dbm: tuning.get(&LOUD),
            sharing: tuning.get(&SHARING),
            overlap: tuning.get(&OVERLAP),
            busy: tuning.get(&BUSY),
            quiet_noise_dbm: tuning.get(&QUIET_NOISE),
            noise: tuning.get(&NOISE),
            range: tuning.get(&RANGE),
            band_2_4: tuning.get(&BAND_2_4),
            speed_width: tuning.get(&SPEED_WIDTH),
            speed_radar: tuning.get(&SPEED_RADAR),
            stability_radar: tuning.get(&STABILITY_RADAR),
            better_by: tuning.get(&BETTER_BY),
        }
    }

    /// How much a network heard at `signal` counts, in percent: 0 at the
    /// faint level or below, 100 at the loud level or above, in a straight
    /// line between. A network whose strength was not reported counts fully.
    pub fn loudness(&self, signal: Option<i32>) -> i64 {
        let Some(signal) = signal else { return 100 };
        let span = (self.loud_dbm - self.faint_dbm).max(1);
        ((i64::from(signal) - self.faint_dbm) * 100 / span).clamp(0, 100)
    }
}

// ---------------------------------------------------------------------------
// Blocks: where a network sits.
// ---------------------------------------------------------------------------

/// Where a network sits: its band, its main (primary) 20 MHz channel and its
/// width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub band: Band,
    pub channel: u32,
    pub width: u32,
}

impl Block {
    /// The 20 MHz channels it covers, lowest first: the channel alone at
    /// 20 MHz; at 40 its pair (2.4 GHz: the one 4 above up to channel 7,
    /// else 4 below, as hostapd's HT40+/HT40- is written; 5 GHz: the fixed
    /// pairs 36+40, 44+48 ...); at 80 and 160 its fixed block. `None`
    /// when no such block exists (165 has no pair; 2.4 GHz has no 80).
    pub fn parts(&self) -> Option<Vec<u32>> {
        let c = self.channel;
        match (self.band, self.width) {
            (_, 20) => Some(vec![c]),
            (Band::TwoPointFour, 40) if c <= 7 => Some(vec![c, c + 4]),
            (Band::TwoPointFour, 40) => Some(vec![c.checked_sub(4)?, c]),
            (Band::Five, 40) => {
                let from = if c >= 149 { 149 } else { 36 };
                let first = if (c.checked_sub(from)? / 4).is_multiple_of(2) { c } else { c - 4 };
                Some(vec![first, first + 4])
            }
            (Band::Five, 80) => fixed_block(BLOCKS_80, c, 4),
            (Band::Five, 160) => fixed_block(BLOCKS_160, c, 8),
            _ => None,
        }
    }

    /// The frequency of its main channel, in MHz.
    pub fn primary_mhz(&self) -> Option<u32> {
        channel_frequency(self.channel, band_mhz(self.band))
    }

    /// The lowest and highest frequency of the whole block, in MHz.
    pub fn span_mhz(&self) -> Option<(u32, u32)> {
        let parts = self.parts()?;
        let low = channel_frequency(*parts.first()?, band_mhz(self.band))?;
        let high = channel_frequency(*parts.last()?, band_mhz(self.band))?;
        Some((low - CHANNEL_MHZ / 2, high + CHANNEL_MHZ / 2))
    }

    /// The centre of the whole block, in MHz (what `iw dev` calls center1).
    pub fn centre_mhz(&self) -> Option<u32> {
        self.span_mhz().map(|(low, high)| (low + high) / 2)
    }

    /// "149, 80 MHz" or "6, 20 MHz (2.4 GHz)".
    pub fn said(&self) -> String {
        match self.band {
            Band::Five => format!("channel {} at {} MHz", self.channel, self.width),
            Band::TwoPointFour => format!("channel {} at {} MHz (2.4 GHz)", self.channel, self.width),
        }
    }

    /// How many times the width doubles from 20 MHz: 0, 1, 2 or 3.
    fn doublings(&self) -> u32 {
        (self.width / CHANNEL_MHZ).max(1).ilog2()
    }
}

/// The channels of the fixed block (of `size` channels) that holds `channel`.
fn fixed_block(firsts: &[u32], channel: u32, size: u32) -> Option<Vec<u32>> {
    let first = firsts.iter().copied().find(|&first| (first..first + 4 * size).contains(&channel))?;
    Some((0..size).map(|i| first + 4 * i).collect())
}

/// A frequency on the band, for turning channel numbers into frequencies.
fn band_mhz(band: Band) -> u32 {
    match band {
        Band::TwoPointFour => 2412,
        Band::Five => 5180,
    }
}

/// Do two spans share any spectrum? Touching edges do not.
fn overlaps(a: (u32, u32), b: (u32, u32)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// A span as the air sees it: a 2.4 GHz signal is a little wider than its
/// channel ([`SKIRT_2_4_MHZ`]).
fn on_air((low, high): (u32, u32)) -> (u32, u32) {
    if high <= 2500 {
        (low - SKIRT_2_4_MHZ, high + SKIRT_2_4_MHZ)
    } else {
        (low, high)
    }
}

// ---------------------------------------------------------------------------
// Scoring.
// ---------------------------------------------------------------------------

/// A block's points against it, term by term, in hundredths of a point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Points {
    pub sharing: i64,
    pub overlap: i64,
    pub busy: i64,
    pub noise: i64,
    pub range: i64,
    pub band: i64,
    pub radar: i64,
    /// The speed bonus for width: zero or less.
    pub width: i64,
}

impl Points {
    pub fn total(&self) -> i64 {
        self.sharing + self.overlap + self.busy + self.noise + self.range + self.band + self.radar + self.width
    }
}

/// Hundredths of a point as whole points, rounded half away from zero.
pub fn whole(hundredths: i64) -> i64 {
    (hundredths + hundredths.signum() * 50) / 100
}

/// A network heard near a block: its name ("(hidden)" when it hides it) and
/// how loud it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub name: String,
    pub signal_dbm: Option<i32>,
}

/// One block the radio may use, what the air is like there, and its points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub block: Block,
    /// The networks whose main channel is this block's main channel.
    pub sharing: Vec<Heard>,
    /// The other networks whose block shares spectrum with this one.
    pub overlapping: Vec<Heard>,
    /// The busiest part's busy share, in tenths of a percent.
    pub busy_per_mille: Option<u16>,
    /// The noisiest part's noise floor.
    pub noise_dbm: Option<i32>,
    /// Any part is shared with radar.
    pub radar: bool,
    /// How long the radio listens before it sends on this block, in
    /// seconds (the longest `DFS CAC time` of its parts, else
    /// [`super::RADAR_LISTEN_SECONDS`]); only read when `radar`.
    pub radar_wait_seconds: u32,
    /// The most power the rules allow on every part, in mBm.
    pub most_power_mbm: Option<i32>,
    /// How far below the band's strongest allowed power, width included, in mBm.
    pub range_lost_mbm: i64,
    /// Wick can set this width today ([`WIDEST_SETTABLE_MHZ`]).
    pub settable: bool,
    /// The planner may recommend it. Not 40 MHz on 2.4 GHz unless the last
    /// survey heard networks and none on 2.4 GHz ([`TWO_FOUR_WIDE`]).
    pub recommendable: bool,
    pub points: Points,
}

/// What the air around looks like to the planner.
#[derive(Clone, Copy, Debug)]
pub struct Air<'a> {
    pub radio: &'a RadioRules,
    pub heard: &'a [Neighbour],
    pub loads: &'a [ChannelLoad],
}

impl Air<'_> {
    /// The facts for one block, with no points yet.
    fn facts(&self, block: Block) -> Candidate {
        let parts = block.parts().unwrap_or_else(|| vec![block.channel]);
        let five = block.band == Band::Five;
        let frequencies: Vec<u32> = parts.iter().filter_map(|&c| channel_frequency(c, band_mhz(block.band))).collect();
        let span = block.span_mhz().map(on_air);
        let primary = block.primary_mhz();
        let heard = |n: &Neighbour| Heard { name: n.ssid.clone().unwrap_or_else(|| "(hidden)".into()), signal_dbm: n.signal_dbm };
        let mut sharing = Vec::new();
        let mut overlapping = Vec::new();
        for n in self.heard {
            if n.frequency_mhz.is_some() && n.frequency_mhz == primary {
                sharing.push(heard(n));
            } else if let (Some(ours), Some(theirs)) = (span, n.span_mhz().map(on_air)) {
                if overlaps(ours, theirs) {
                    overlapping.push(heard(n));
                }
            }
        }
        let loads: Vec<&ChannelLoad> = self.loads.iter().filter(|l| frequencies.contains(&l.frequency_mhz)).collect();
        let rules: Vec<_> = parts.iter().filter_map(|&c| self.radio.channel(c, five)).collect();
        let most_power_mbm = if rules.len() == parts.len() { rules.iter().filter_map(|r| r.most_power_mbm).min() } else { None };
        let strongest = self.strongest_mbm(block.band);
        let short = match (strongest, most_power_mbm) {
            (Some(best), Some(here)) => i64::from(best - here).max(0),
            _ => 0,
        };
        Candidate {
            block,
            sharing,
            overlapping,
            busy_per_mille: loads.iter().filter_map(|l| l.busy_per_mille()).max(),
            noise_dbm: loads.iter().filter_map(|l| l.noise_dbm).max(),
            radar: five && rules.iter().any(|rule| rule.radar),
            radar_wait_seconds: radar_wait_seconds(Some(self.radio), block.band, block.channel, block.width),
            most_power_mbm,
            range_lost_mbm: short + SPREAD_PER_DOUBLING_MBM * i64::from(block.doublings()),
            settable: block.width <= WIDEST_SETTABLE_MHZ,
            recommendable: true,
            points: Points::default(),
        }
    }

    /// The most power the rules allow on any channel of the band, in mBm.
    fn strongest_mbm(&self, band: Band) -> Option<i32> {
        let five = band == Band::Five;
        self.radio
            .channels
            .iter()
            .filter(|c| !c.disabled && self.radio.channel(c.number, five) == Some(*c))
            .filter_map(|c| c.most_power_mbm)
            .max()
    }

    /// May this radio start a network on this block, as the job's own
    /// checks and the radio's rules for every part say?
    fn allows(&self, block: Block) -> bool {
        let Some(parts) = block.parts() else { return false };
        let five = block.band == Band::Five;
        let job_allows = if block.width <= WIDEST_SETTABLE_MHZ {
            check_channel(block.band, block.channel, block.width).is_empty()
        } else {
            five && block.width == 160
        };
        let at = Settings { band: block.band, channel: block.channel, width: block.width, ..Settings::default() };
        let radio_allows = check_radio(&at, Some(self.radio), None).is_empty();
        let every_part = parts.iter().all(|&c| match self.radio.channel(c, five) {
            None => false,
            Some(rule) if rule.disabled => false,
            Some(rule) if rule.radar => self.radio.radar_widths_mhz.contains(&block.width),
            Some(rule) => !rule.no_ir,
        });
        job_allows && radio_allows && every_part && self.wide_enough(block)
    }

    /// Can the radio send this wide on this band? The one width rule,
    /// [`crate::programs::iw::BandAbilities::widths_mhz`] (K-5). A radio that lists no
    /// abilities is taken at its word for 20 to 80 MHz, as the job's own
    /// checks do.
    fn wide_enough(&self, block: Block) -> bool {
        let Some(abilities) = self.radio.abilities(block.band == Band::Five) else { return block.width <= WIDEST_SETTABLE_MHZ };
        abilities.widths_mhz().contains(&block.width)
    }

    /// Every block this radio may start a network on, on both bands.
    pub fn blocks(&self) -> Vec<Block> {
        let two = CLEAN_2_4.iter().flat_map(|&channel| [20, 40].map(|width| Block { band: Band::TwoPointFour, channel, width }));
        let five = CHANNELS_5.iter().flat_map(|&channel| WIDTHS_SCORED.map(|width| Block { band: Band::Five, channel, width }));
        two.chain(five).filter(|&b| self.allows(b)).collect()
    }
}

/// The three 2.4 GHz channels that do not overlap each other: a 22 MHz
/// wide DSSS signal on a 5 MHz raster (IEEE 802.11-2020 clause 15) needs
/// five channels between neighbours. Only these are ranked: busy time
/// measured on a channel between them undercounts the neighbours whose
/// edges it hears, so it looks quieter than it is, and a network there
/// overlaps two of them without being able to take turns with either.
pub const CLEAN_2_4: [u32; 3] = [1, 6, 11];

/// The warning for settings on a 2.4 GHz channel other than 1, 6 or 11:
/// which of them it overlaps. `None` on 5 GHz or on one of the three.
pub fn off_the_three_warning(s: &Settings) -> Option<String> {
    if s.band != Band::TwoPointFour || CLEAN_2_4.contains(&s.channel) {
        return None;
    }
    let overlapped: Vec<String> = CLEAN_2_4.iter().filter(|&&clean| clean.abs_diff(s.channel) < 5).map(u32::to_string).collect();
    Some(format!(
        "Channel {} overlaps {} without sharing it: neighbours there cannot take turns with this network, so each hears the other as noise. Use 1, 6 or 11 (Best channel ranks them).",
        s.channel,
        overlapped.join(" and ")
    ))
}

/// Give a candidate its points for a goal.
pub fn score(mut c: Candidate, w: &Weights, goal: Goal) -> Candidate {
    let loud = |list: &[Heard]| list.iter().map(|h| w.loudness(h.signal_dbm)).sum::<i64>();
    // Hundredths of a point: each weight x 100, or x 50 for balanced's half.
    let (radar, width_bonus) = match goal {
        Goal::Speed => (w.speed_radar * 100, w.speed_width * 100),
        Goal::Stability => (w.stability_radar * 100, 0),
        Goal::Balanced => ((w.speed_radar + w.stability_radar) * 50, w.speed_width * 50),
    };
    c.points = Points {
        sharing: w.sharing * loud(&c.sharing),
        overlap: w.overlap * loud(&c.overlapping),
        busy: w.busy * i64::from(c.busy_per_mille.unwrap_or(0)) / 10,
        noise: c.noise_dbm.map_or(0, |n| (i64::from(n) - w.quiet_noise_dbm).max(0) * w.noise * 100),
        range: w.range * c.range_lost_mbm,
        band: if c.block.band == Band::TwoPointFour { w.band_2_4 * 100 } else { 0 },
        radar: if c.radar { radar } else { 0 },
        width: -width_bonus * i64::from(c.block.doublings()),
    };
    c
}

// ---------------------------------------------------------------------------
// The ranking and the recommendation.
// ---------------------------------------------------------------------------

/// Every block ranked for one goal, and what to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranking {
    pub goal: Goal,
    /// Every block wick can set, best first.
    pub best_first: Vec<Candidate>,
    /// Wider blocks the radio and the rules allow but wick does not set
    /// yet (160 MHz), best first, for comparison: one row per block, with
    /// its best main channel.
    pub wider: Vec<Candidate>,
    /// The block the settings ask for, scored the same way.
    pub current: Candidate,
    /// Points a move must win by, in hundredths ([`BETTER_BY`]).
    pub better_by: i64,
    /// How many networks the last survey heard.
    pub heard: usize,
    /// How many channels' busy time the radio counted.
    pub loads_counted: usize,
}

/// What the planner recommends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Advice {
    /// Stay: the block in use is the best, or no other is better by enough.
    Stay,
    /// Move to this block: it wins by `gain` hundredths of a point.
    Move { to: Candidate, gain: i64 },
}

#[cfg(test)]
thread_local! {
    /// How many rankings this thread made: what RUN-14's test counts, so a
    /// page that ranks the same air twice is seen without a clock.
    pub static RANKINGS_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Rank every block the radio may use, for the settings' goal.
pub fn rank(s: &Settings, air: &Air) -> Ranking {
    #[cfg(test)]
    RANKINGS_MADE.with(|made| made.set(made.get() + 1));
    let w = Weights::of(&s.planner);
    let current_block = Block { band: s.band, channel: s.channel, width: s.width };
    // 40 MHz on 2.4 GHz only when the survey heard the air and nobody is
    // on 2.4 GHz: otherwise it slows the neighbours down (TWO_FOUR_WIDE).
    let two_four_empty = !air.heard.is_empty() && air.heard.iter().all(|n| n.frequency_mhz.is_none_or(|f| f > 2500));
    let mut all: Vec<Candidate> = air
        .blocks()
        .into_iter()
        .map(|b| {
            let mut c = score(air.facts(b), &w, s.goal);
            c.recommendable = !(b.band == Band::TwoPointFour && b.width > CHANNEL_MHZ) || two_four_empty;
            c
        })
        .collect();
    all.sort_by_key(|c| {
        let neighbours = c.sharing.len() + c.overlapping.len();
        (!c.recommendable, c.points.total(), neighbours, c.radar, c.block != current_block, c.block.channel, c.block.width)
    });
    let (best_first, mut wider): (Vec<Candidate>, Vec<Candidate>) = all.into_iter().partition(|c| c.settable);
    let mut blocks_seen = Vec::new();
    wider.retain(|c| {
        let span = c.block.span_mhz();
        let first = !blocks_seen.contains(&span);
        blocks_seen.push(span);
        first
    });
    Ranking {
        goal: s.goal,
        best_first,
        wider,
        current: score(air.facts(current_block), &w, s.goal),
        better_by: w.better_by * 100,
        heard: air.heard.len(),
        loads_counted: air.loads.iter().filter(|l| l.busy_per_mille().is_some()).count(),
    }
}

impl Ranking {
    /// The block in use's place among the blocks wick can set (1 is the
    /// best), if the radio may use it at all.
    pub fn place(&self) -> Option<usize> {
        self.best_first.iter().position(|c| c.block == self.current.block).map(|i| i + 1)
    }

    /// Stay, or move to the best block when it wins by enough.
    pub fn advice(&self) -> Advice {
        let Some(best) = self.best_first.iter().find(|c| c.recommendable) else { return Advice::Stay };
        let gain = self.current.points.total() - best.points.total();
        if best.block == self.current.block || gain < self.better_by {
            return Advice::Stay;
        }
        Advice::Move { to: best.clone(), gain }
    }

    /// The recommendation in one or two sentences.
    pub fn says(&self) -> String {
        let goal = self.goal.aim();
        let now = self.current.block.said();
        match self.advice() {
            Advice::Move { to, gain } => format!(
                "A better channel exists {goal}: {} is {} points better than {now} ({}).",
                to.block.said(),
                whole(gain),
                reasons(&to, &self.current).join("; ")
            ),
            Advice::Stay => match (self.best_first.first(), self.place()) {
                (None, _) => format!("No channel to compare: the radio's rules allow none it can start a network on. Stay on {now}."),
                (Some(_), Some(1)) => format!("Stay on {now}: it is the best this radio may use {goal}."),
                (Some(best), _) => format!(
                    "Stay on {now}: the best {goal}, {}, is only {} points better, and a move pays from {} points (every device joins again).",
                    best.block.said(),
                    whole(self.current.points.total() - best.points.total()).max(0),
                    whole(self.better_by)
                ),
            },
        }
    }

    /// The note a schedule's check gives when a better channel exists.
    pub fn better_channel(&self) -> Option<String> {
        matches!(self.advice(), Advice::Move { .. }).then(|| self.says())
    }
}

/// Why `to` is better than `from`, biggest gain first, in plain words.
pub fn reasons(to: &Candidate, from: &Candidate) -> Vec<String> {
    let (a, b) = (&to.points, &from.points);
    let networks = |n: usize| if n == 1 { "1 network".to_string() } else { format!("{n} networks") };
    let mut said: Vec<(i64, String)> = Vec::new();
    if a.sharing < b.sharing {
        let says = format!("shares its main channel with {} instead of {}", networks(to.sharing.len()), networks(from.sharing.len()));
        said.push((b.sharing - a.sharing, says));
    }
    if a.overlap < b.overlap {
        said.push((
            b.overlap - a.overlap,
            format!("overlaps {} instead of {}", networks(to.overlapping.len()), networks(from.overlapping.len())),
        ));
    }
    if a.busy < b.busy && to.busy_per_mille.is_some() {
        said.push((
            b.busy - a.busy,
            format!("the air there is busy {} of the time instead of {}", share(to.busy_per_mille), share(from.busy_per_mille)),
        ));
    }
    if a.noise < b.noise && to.noise_dbm.is_some() {
        said.push((b.noise - a.noise, format!("less noise ({} instead of {})", dbm(to.noise_dbm), dbm(from.noise_dbm))));
    }
    if a.radar < b.radar {
        said.push((b.radar - a.radar, "no radar check: no 60 s wait at each start, never forced off".to_string()));
    }
    if a.range < b.range {
        let says = if to.block.width < from.block.width {
            format!("{} MHz instead of {}: the same power in less spectrum reaches further", to.block.width, from.block.width)
        } else {
            format!("the rules allow more power there ({} instead of {})", power(to.most_power_mbm), power(from.most_power_mbm))
        };
        said.push((b.range - a.range, says));
    }
    if a.band < b.band {
        said.push((b.band - a.band, "5 GHz: faster and less crowded than 2.4 GHz".to_string()));
    }
    if a.width < b.width {
        let times = to.block.width / from.block.width.max(1);
        said.push((
            b.width - a.width,
            format!("{} MHz wide instead of {}: about {times} times as much at once", to.block.width, from.block.width),
        ));
    }
    said.sort_by_key(|(gain, _)| std::cmp::Reverse(*gain));
    said.into_iter().take(REASONS_GIVEN).map(|(_, says)| says).collect()
}

/// What a device on this block can expect, in a few plain words.
pub fn expect(c: &Candidate) -> String {
    let mut words = vec![match c.block.width {
        20 => "narrow: most compatible, slowest".to_string(),
        40 => "about twice the speed of 20 MHz".to_string(),
        80 => "about four times the speed of 20 MHz".to_string(),
        width => format!("about {} times the speed of 20 MHz", width / CHANNEL_MHZ),
    }];
    if c.block.band == Band::TwoPointFour {
        words.push("reaches furthest through walls; a crowded band".into());
        if c.block.width > CHANNEL_MHZ {
            words.push("hostapd narrows it to 20 MHz when it hears other networks there (20/40 MHz coexistence)".into());
        }
    }
    if !c.sharing.is_empty() {
        words.push(format!("takes turns with {}", names(&c.sharing)));
    }
    if !c.overlapping.is_empty() {
        words.push(format!("talked over by {}", names(&c.overlapping)));
    }
    if c.busy_per_mille.is_some_and(|b| b >= BUSY_WORTH_SAYING_PER_MILLE) {
        words.push(format!("air busy {} of the time", share(c.busy_per_mille)));
    }
    if c.radar {
        words.push("waits 60 s for radar at each start; must move if radar is heard".into());
    }
    if !c.recommendable {
        words.push(format!("never suggested while networks are heard on 2.4 GHz: {TWO_FOUR_WIDE}"));
    }
    if c.sharing.is_empty() && c.overlapping.is_empty() && c.busy_per_mille.is_some_and(|b| b < BUSY_WORTH_SAYING_PER_MILLE) {
        words.push("clear air".into());
    }
    words.join("; ")
}

/// The warning for settings that ask for 40 MHz on 2.4 GHz: why, and the
/// 20 MHz channel on 2.4 GHz the planner would use instead. `None` for any
/// other width or band.
pub fn two_four_wide_warning(ranking: Option<&Ranking>, s: &Settings) -> Option<String> {
    if s.band != Band::TwoPointFour || s.width <= CHANNEL_MHZ {
        return None;
    }
    let instead = ranking
        .and_then(|r| r.best_first.iter().find(|c| c.block.band == Band::TwoPointFour && c.block.width == CHANNEL_MHZ))
        .map_or(String::new(), |c| format!(" Best channel would use {} instead.", c.block.said()));
    Some(format!("{}.{instead}", capitalised(TWO_FOUR_WIDE)))
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
}

/// "Hotel-Guest and Cafe".
fn names(heard: &[Heard]) -> String {
    let names: Vec<&str> = heard.iter().map(|h| h.name.as_str()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "2.6 %" or "unknown".
pub fn share(per_mille: Option<u16>) -> String {
    per_mille.map_or("unknown".into(), |p| format!("{}.{} %", p / 10, p % 10))
}

/// "-111 dBm" or "unknown".
pub fn dbm(value: Option<i32>) -> String {
    value.map_or("unknown".into(), |d| format!("{d} dBm"))
}

/// "30 dBm" or "unknown", from mBm.
pub fn power(mbm: Option<i32>) -> String {
    mbm.map_or("unknown".into(), |m| format!("{} dBm", f64::from(m) / 100.0))
}

/// The ranking for these settings from what the job's way saw, or `None`
/// when the radio's rules could not be read (then nothing says which
/// channels it may use). It is made once a look (RUN-14): the page's
/// cards and its numbers all ask, and the first answer is kept in `seen`
/// with the settings it was made for; settings changed since the look get
/// a ranking of their own, not kept.
pub fn rank_seen<'a>(s: &Settings, seen: &'a super::Seen) -> Option<Cow<'a, Ranking>> {
    let (made_for, ranking) = seen.ranked.0.get_or_init(|| (s.clone(), rank_now(s, seen)));
    if made_for == s {
        ranking.as_ref().map(Cow::Borrowed)
    } else {
        rank_now(s, seen).map(Cow::Owned)
    }
}

fn rank_now(s: &Settings, seen: &super::Seen) -> Option<Ranking> {
    let radio = seen.radio.as_ref()?;
    let air = Air { radio, heard: seen.survey.as_deref().unwrap_or_default(), loads: seen.channel_load.as_deref().unwrap_or_default() };
    Some(rank(s, &air))
}

/// One look's ranking, kept beside what it was made from ([`rank_seen`]).
/// A new look brings a new, empty one. Two are always equal: it is worked
/// out from the rest of what was seen, so it never makes two looks differ.
#[derive(Clone, Debug, Default)]
pub struct RankedOnce(OnceLock<(Settings, Option<Ranking>)>);

impl PartialEq for RankedOnce {
    fn eq(&self, _: &RankedOnce) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;
    use crate::programs::iw::{self, Bonded};

    /// The access point's radio as the board recorded it (phy0).
    fn board_radio() -> RadioRules {
        iw::parse_radios(&fixture("iw-phy.txt")).into_iter().find(|r| r.phy == "phy0").unwrap_or_default()
    }

    fn settings(channel: u32, width: u32, goal: Goal) -> Settings {
        Settings { band: Band::Five, channel, width, goal, ..Settings::default() }
    }

    /// A made-up network: its main channel's frequency, its block (width
    /// and centre, `None` for 20 MHz) and how loud it is.
    fn network(name: &str, primary_mhz: u32, block: Option<(u32, u32)>, signal_dbm: i32) -> Neighbour {
        Neighbour {
            bssid: "02:00:00:00:00:31".into(),
            ssid: Some(name.into()),
            frequency_mhz: Some(primary_mhz),
            signal_dbm: Some(signal_dbm),
            heard_ms_ago: Some(500),
            block: block.map(|(width_mhz, centre_mhz)| Bonded { width_mhz, centre_mhz }),
        }
    }

    fn candidate(ranking: &Ranking, channel: u32, width: u32) -> Option<&Candidate> {
        ranking.best_first.iter().chain(&ranking.wider).find(|c| c.block.channel == channel && c.block.width == width)
    }

    fn names(list: &[Heard]) -> Vec<&str> {
        list.iter().map(|h| h.name.as_str()).collect()
    }

    #[test]
    fn the_planner_and_the_jobs_check_use_the_one_width_rule() {
        for (ht, vht) in [(0x19ef, Some(0x3380_01b2)), (0x19ed, Some(0x3380_01b2)), (0x19ef, None), (0x19ef, Some(0x3390_71f6))] {
            let mut radio = board_radio();
            for band in &mut radio.bands {
                (band.ht, band.vht) = (Some(ht), vht);
            }
            let air = Air { radio: &radio, heard: &[], loads: &[] };
            let rule = radio.abilities(true).map(iw::BandAbilities::widths_mhz).unwrap_or_default();
            for width in [20, 40, 80, 160] {
                let block = Block { band: Band::Five, channel: 36, width };
                assert_eq!(air.wide_enough(block), rule.contains(&width), "planner, {ht:#x} {vht:?} {width}");
                if width <= WIDEST_SETTABLE_MHZ {
                    let s = Settings { channel: 36, width, ..Settings::default() };
                    let refused = super::super::check_radio_more(&s, Some(&radio)).iter().any(|p| p.setting.as_deref() == Some("width"));
                    assert_eq!(refused, !rule.contains(&width), "job, {ht:#x} {vht:?} {width}");
                }
            }
        }
    }

    /// NET-7's scene: the board's radio on 2.4 GHz only. Networks at -75
    /// dBm on 1, 6 and 11 (two on 11); the air 70 % busy on 1 and 6 and
    /// 30 % on 3 and 4, as a listen off the centre of a neighbour reads it
    /// (it undercounts that neighbour's energy). Made up.
    #[test]
    fn on_2_4_ghz_only_the_three_channels_that_do_not_overlap_are_ranked() {
        let mut radio = board_radio();
        radio.channels.retain(|c| c.frequency_mhz < 3000);
        let heard: Vec<Neighbour> = [("One", 2412), ("Six", 2437), ("Eleven", 2462), ("Eleven too", 2462)]
            .map(|(name, mhz)| network(name, mhz, None, -75))
            .to_vec();
        let load = |frequency_mhz, busy| ChannelLoad { frequency_mhz, active_ms: Some(100), busy_ms: Some(busy), ..ChannelLoad::default() };
        let loads = [load(2412, 70), load(2437, 70), load(2422, 30), load(2427, 30)];
        let s = Settings { band: Band::TwoPointFour, channel: 11, width: 20, ..Settings::default() };
        let ranking = rank(&s, &Air { radio: &radio, heard: &heard, loads: &loads });
        let ranked: Vec<u32> = ranking.best_first.iter().map(|c| c.block.channel).collect();
        assert!(ranked.iter().all(|c| CLEAN_2_4.contains(c)), "only 1, 6 and 11: {ranked:?}");
        if let Advice::Move { to, .. } = ranking.advice() {
            assert!(CLEAN_2_4.contains(&to.block.channel), "{}", ranking.says());
        }
        let off = Settings { channel: 3, ..s.clone() };
        let warning = off_the_three_warning(&off).unwrap_or_default();
        assert!(warning.contains("Channel 3 overlaps") && warning.contains("1, 6 or 11"), "{warning}");
        assert_eq!(off_the_three_warning(&s), None);
    }

    #[test]
    fn the_boards_own_air_keeps_channel_149_at_80_mhz_for_speed_and_for_a_balance() {
        let radio = board_radio();
        let heard = iw::parse_survey(&fixture("iw-wlp3s0-scan-dump.txt"));
        let loads = iw::parse_channel_load(&fixture("iw-wlp3s0-survey-dump.txt"));
        let air = Air { radio: &radio, heard: &heard, loads: &loads };
        for goal in [Goal::Speed, Goal::Balanced] {
            let ranking = rank(&settings(149, 80, goal), &air);
            assert_eq!(ranking.advice(), Advice::Stay, "{goal:?}: {}", ranking.says());
            assert_eq!(ranking.place(), Some(1), "{goal:?}");
            assert!(ranking.says().starts_with("Stay on channel 149 at 80 MHz: it is the best"), "{}", ranking.says());
        }
        let now = rank(&settings(149, 80, Goal::Speed), &air).current;
        assert_eq!(names(&now.sharing), ["Hotel-Guest"], "the hotel's second access point sends on 149 (5745 MHz)");
        assert_eq!(now.busy_per_mille, Some(26), "the busiest of 149 to 161: 4 of 150 ms");
        assert_eq!(now.noise_dbm, Some(-111));
        assert_eq!(now.most_power_mbm, Some(3000), "30 dBm on 149 to 161 (iw phy)");
        assert_eq!(now.points.sharing, 400, "10 points x 40 % loud: heard at -78 dBm, 12 dB over -90 of 30");
        assert!(!now.radar);
    }

    #[test]
    fn the_board_would_move_to_a_narrow_quiet_channel_for_stability() {
        let radio = board_radio();
        let heard = iw::parse_survey(&fixture("iw-wlp3s0-scan-dump.txt"));
        let loads = iw::parse_channel_load(&fixture("iw-wlp3s0-survey-dump.txt"));
        let ranking = rank(&settings(149, 80, Goal::Stability), &Air { radio: &radio, heard: &heard, loads: &loads });
        let Advice::Move { to, gain } = ranking.advice() else { panic!("{}", ranking.says()) };
        assert_eq!(to.block, Block { band: Band::Five, channel: 157, width: 20 });
        assert_eq!(whole(gain), 11);
        assert!(!to.radar && to.sharing.is_empty() && to.overlapping.is_empty());
        let says = ranking.says();
        assert!(
            says.starts_with("A better channel exists for stability: channel 157 at 20 MHz is 11 points better than channel 149 at 80 MHz"),
            "{says}"
        );
        assert!(says.contains("the same power in less spectrum reaches further"), "{says}");
        assert_eq!(ranking.better_channel(), Some(says));
    }

    #[test]
    fn a_move_must_win_by_the_points_the_owner_set() {
        let radio = board_radio();
        let heard = iw::parse_survey(&fixture("iw-wlp3s0-scan-dump.txt"));
        let loads = iw::parse_channel_load(&fixture("iw-wlp3s0-survey-dump.txt"));
        let mut s = settings(149, 80, Goal::Stability);
        assert!(s.planner.set(&BETTER_BY, 20));
        let ranking = rank(&s, &Air { radio: &radio, heard: &heard, loads: &loads });
        assert_eq!(ranking.advice(), Advice::Stay);
        assert!(
            ranking.says().contains("channel 157 at 20 MHz, is only 11 points better, and a move pays from 20 points"),
            "{}",
            ranking.says()
        );
        assert_eq!(ranking.better_channel(), None);
    }

    #[test]
    fn two_point_four_ghz_channels_overlap_within_four_of_each_other() {
        let radio = board_radio();
        let heard = [network("Neighbour", 2422, None, -50)];
        let ranking = rank(
            &Settings { band: Band::TwoPointFour, channel: 6, width: 20, ..Settings::default() },
            &Air { radio: &radio, heard: &heard, loads: &[] },
        );
        // Every channel's geometry, ranked or not (only 1, 6 and 11 are ranked).
        let air = Air { radio: &radio, heard: &heard, loads: &[] };
        let at = |channel: u32| {
            let c = air.facts(Block { band: Band::TwoPointFour, channel, width: 20 });
            Some((c.sharing.len(), c.overlapping.len()))
        };
        assert_eq!(at(3), Some((1, 0)), "channel 3 is its own channel: they take turns");
        for channel in [1, 2, 4, 5, 6, 7] {
            assert_eq!(at(channel), Some((0, 1)), "channel {channel} is within 4 of 3");
        }
        for channel in [8, 9, 10, 11] {
            assert_eq!(at(channel), Some((0, 0)), "channel {channel} is 5 or more from 3");
        }
        let one_six_eleven = [1, 6, 11].map(|c| channel_frequency(c, 2412).map(|f| on_air((f - 10, f + 10))));
        let [Some(one), Some(six), Some(eleven)] = one_six_eleven else { panic!("2.4 GHz channels") };
        assert!(!overlaps(one, six) && !overlaps(six, eleven), "1, 6 and 11 are the three that never overlap");
        let forty = candidate(&ranking, 1, 40).map(|c| c.block.span_mhz());
        assert_eq!(forty, Some(Some((2402, 2442))), "1 with 5 above it (HT40+), as hostapd writes");
        assert!(candidate(&ranking, 1, 40).is_some_and(|c| c.overlapping.len() == 1));
        assert_eq!(candidate(&ranking, 1, 80), None, "2.4 GHz has no 80 MHz");
        assert!(candidate(&ranking, 6, 20).is_some_and(|c| c.points.band == 2000), "every 2.4 GHz channel pays the band's points");
    }

    /// The board's radio with its 2.4 GHz band only.
    fn two_four_only() -> RadioRules {
        let radio = board_radio();
        RadioRules {
            channels: radio.channels.iter().filter(|c| c.frequency_mhz < 2500).copied().collect(),
            bands: radio.bands.iter().filter(|b| b.lowest_mhz < 2500).cloned().collect(),
            ..radio
        }
    }

    #[test]
    fn forty_mhz_on_2_4_ghz_is_never_suggested_while_networks_are_heard_there() {
        let radio = two_four_only();
        let s = Settings { band: Band::TwoPointFour, channel: 6, width: 20, goal: Goal::Speed, ..Settings::default() };
        let heard = [network("Next door", 2462, None, -50)];
        let ranking = rank(&s, &Air { radio: &radio, heard: &heard, loads: &[] });
        let wide = candidate(&ranking, 1, 40).cloned().unwrap_or_else(|| panic!("1 at 40 MHz is scored"));
        assert!(wide.overlapping.is_empty() && wide.sharing.is_empty(), "1 and 5 do not touch 11");
        assert!(!wide.recommendable && expect(&wide).contains("covers two of the three channels that never overlap"));
        let first_wide = ranking.best_first.iter().position(|c| c.block.width == 40).unwrap_or_default();
        assert!(ranking.best_first[..first_wide].iter().all(|c| c.block.width == 20), "every 40 MHz block after the 20 MHz ones");
        assert!(!matches!(ranking.advice(), Advice::Move { to, .. } if to.block.width == 40), "{}", ranking.says());
        let silent = rank(&s, &Air { radio: &radio, heard: &[], loads: &[] });
        assert!(
            silent.best_first.iter().filter(|c| c.block.width == 40).all(|c| !c.recommendable),
            "no survey: nothing says 2.4 GHz is empty"
        );
        let elsewhere = [network("5 GHz only", 5180, None, -50)];
        let empty = rank(&s, &Air { radio: &radio, heard: &elsewhere, loads: &[] });
        let Advice::Move { to, .. } = empty.advice() else { panic!("{}", empty.says()) };
        assert_eq!(to.block.width, 40, "heard the air, nobody on 2.4 GHz: speed may take 40 MHz");
    }

    #[test]
    fn settings_that_ask_for_40_mhz_on_2_4_ghz_get_a_warning_with_the_channel_to_use_instead() {
        let radio = two_four_only();
        let s = Settings { band: Band::TwoPointFour, channel: 1, width: 40, ..Settings::default() };
        let heard = [network("Next door", 2437, None, -50)];
        let ranking = rank(&s, &Air { radio: &radio, heard: &heard, loads: &[] });
        let warning = two_four_wide_warning(Some(&ranking), &s).unwrap_or_default();
        assert!(warning.starts_with("40 MHz on 2.4 GHz covers two of the three channels that never overlap (1, 6 and 11)"), "{warning}");
        assert!(warning.ends_with("Best channel would use channel 1 at 20 MHz (2.4 GHz) instead."), "{warning}");
        assert_eq!(two_four_wide_warning(Some(&ranking), &Settings { width: 20, ..s.clone() }), None);
        assert_eq!(two_four_wide_warning(None, &settings(149, 80, Goal::Speed)), None, "5 GHz blocks are fixed: no warning");
    }

    #[test]
    fn five_ghz_blocks_overlap_when_they_share_a_20_mhz_part() {
        let radio = board_radio();
        // An 80 MHz network on 36 to 48, its main channel 36 (5180 MHz).
        let heard = [network("Wide", 5180, Some((80, 5210)), -50)];
        let ranking = rank(&settings(149, 80, Goal::Speed), &Air { radio: &radio, heard: &heard, loads: &[] });
        let at = |channel: u32, width: u32| candidate(&ranking, channel, width).map(|c| (c.sharing.len(), c.overlapping.len()));
        assert_eq!(at(36, 20), Some((1, 0)), "its main channel");
        assert_eq!(at(44, 20), Some((0, 1)), "inside its block, not its main channel");
        assert_eq!(at(40, 40), Some((0, 1)), "36 and 40 share two of its parts");
        assert_eq!(at(44, 80), Some((0, 1)), "the same block with another main channel");
        assert_eq!(at(36, 80), Some((1, 0)));
        assert_eq!(at(52, 20), Some((0, 0)), "52 starts where 48 ends: touching is not overlapping");
        assert_eq!(at(52, 80), Some((0, 0)));
        assert_eq!(at(36, 160), Some((1, 0)), "160 MHz on 36 to 64 holds it all");
        assert_eq!(at(149, 80), Some((0, 0)));
        let narrow = [network("Narrow", 5260, None, -50)];
        let ranking = rank(&settings(149, 80, Goal::Speed), &Air { radio: &radio, heard: &narrow, loads: &[] });
        let block = candidate(&ranking, 52, 160).map(|c| (names(&c.sharing), c.block.span_mhz()));
        assert_eq!(block, Some((vec!["Narrow"], Some((5170, 5330)))), "a network on 52 is a part of 36 to 64, best as its main channel");
        assert!(candidate(&ranking, 36, 80).is_some_and(|c| c.overlapping.is_empty()));
    }

    #[test]
    fn speed_takes_a_clean_radar_channel_and_stability_a_narrow_one_without_radar() {
        let radio = board_radio();
        // Every block without radar is crowded.
        let heard = [
            network("A", 5180, Some((80, 5210)), -45),
            network("B", 5220, Some((40, 5230)), -50),
            network("C", 5745, Some((80, 5775)), -45),
            network("D", 5785, Some((40, 5795)), -50),
            network("E", 5825, None, -50),
        ];
        let air = Air { radio: &radio, heard: &heard, loads: &[] };
        let speed = rank(&settings(149, 80, Goal::Speed), &air);
        let Advice::Move { to, .. } = speed.advice() else { panic!("{}", speed.says()) };
        assert!(to.radar && to.block.width == 80, "the widest clean block is a radar one: {}", speed.says());
        assert!(to.sharing.is_empty() && to.overlapping.is_empty());
        assert_eq!(to.points.radar, 500, "5 points for radar with the speed goal");
        let stability = rank(&settings(149, 80, Goal::Stability), &air);
        let best = stability.best_first.first().map(|c| (c.block, c.radar, c.overlapping.len()));
        let narrow = Block { band: Band::Five, channel: 149, width: 20 };
        assert_eq!(best, Some((narrow, false, 0)), "taking turns with C costs less than being talked over: {}", stability.says());
        assert!(candidate(&stability, 100, 80).is_some_and(|c| c.points.radar == 3000));
        let balanced = rank(&settings(149, 80, Goal::Balanced), &air);
        assert!(candidate(&balanced, 100, 80).is_some_and(|c| c.points.radar == 1750 && c.points.width == -1500), "half of each");
        assert!(expect(&to).contains("waits 60 s for radar at each start"));
    }

    #[test]
    fn a_busy_channel_loses_to_a_quiet_one() {
        let radio = board_radio();
        let load = |frequency_mhz: u32, busy_ms: u64| ChannelLoad {
            frequency_mhz,
            active_ms: Some(1000),
            busy_ms: Some(busy_ms),
            noise_dbm: Some(-90),
            ..ChannelLoad::default()
        };
        let loads: Vec<ChannelLoad> = CHANNELS_5
            .iter()
            .filter_map(|&c| channel_frequency(c, 5180))
            .map(|f| load(f, if (5745..=5805).contains(&f) { 800 } else { 0 }))
            .collect();
        let ranking = rank(&settings(149, 80, Goal::Speed), &Air { radio: &radio, heard: &[], loads: &loads });
        assert_eq!(ranking.current.busy_per_mille, Some(800));
        assert_eq!(ranking.current.points.busy, 3200, "40 points x 80 %");
        assert_eq!(ranking.current.points.noise, 1000, "5 dB over -95, 2 points each");
        let Advice::Move { to, .. } = ranking.advice() else { panic!("{}", ranking.says()) };
        assert_eq!((to.block.width, to.radar), (80, false), "{}", ranking.says());
        assert!((36..=48).contains(&to.block.channel), "the quiet block without radar: {}", ranking.says());
        assert!(ranking.says().contains("the air there is busy 0.0 % of the time instead of 80.0 %"), "{}", ranking.says());
        assert!(expect(&ranking.current).contains("air busy 80.0 % of the time"));
    }

    #[test]
    fn the_planner_offers_only_what_the_radio_and_the_rules_allow() {
        let radio = board_radio();
        let blocks = Air { radio: &radio, heard: &[], loads: &[] }.blocks();
        let has = |band: Band, channel: u32, width: u32| blocks.contains(&Block { band, channel, width });
        assert!(has(Band::Five, 149, 80) && has(Band::Five, 165, 20) && has(Band::Five, 100, 160));
        assert!(!has(Band::Five, 165, 40), "165 has no pair");
        assert!(!has(Band::Five, 149, 160), "no 160 MHz block above 144 in the US");
        assert!(!has(Band::Five, 169, 20), "the job's US list stops at 165");
        assert!(!has(Band::TwoPointFour, 12, 20) && !has(Band::TwoPointFour, 6, 80));
        assert!(blocks.iter().filter(|b| b.width == 160).all(|b| (36..=64).contains(&b.channel) || (100..=128).contains(&b.channel)));
        let usb = iw::parse_radios(&fixture("iw-phy.txt")).into_iter().find(|r| r.phy == "phy1").unwrap_or_default();
        let usb_blocks = Air { radio: &usb, heard: &[], loads: &[] }.blocks();
        assert!(
            !usb_blocks.is_empty() && usb_blocks.iter().all(|b| !(52..=144).contains(&b.channel)),
            "it cannot listen for radar as an access point"
        );
        let no_160 = RadioRules {
            bands: radio
                .bands
                .iter()
                .map(|b| iw::BandAbilities { vht: b.vht.map(|v| v & !iw::VHT_CAN_SEND_160_MHZ), ..b.clone() })
                .collect(),
            ..radio.clone()
        };
        assert!(Air { radio: &no_160, heard: &[], loads: &[] }.blocks().iter().all(|b| b.width <= 80));
    }

    #[test]
    fn the_block_in_use_is_scored_and_placed_even_when_160_mhz_would_score_better() {
        let radio = board_radio();
        let ranking = rank(&settings(149, 80, Goal::Speed), &Air { radio: &radio, heard: &[], loads: &[] });
        assert!(ranking.best_first.iter().all(|c| c.settable && c.block.width <= 80));
        assert!(ranking.wider.iter().all(|c| !c.settable && c.block.width == 160));
        let blocks: Vec<u32> = ranking.wider.iter().map(|c| c.block.channel).collect();
        assert_eq!(blocks, [36, 100], "one row per 160 MHz block (a tie in empty air: the lower first)");
        let widest = ranking.wider.first().map(|c| c.points.total()).unwrap_or_default();
        assert!(widest < ranking.current.points.total(), "160 MHz on 100 is better for speed, but wick does not set it");
        assert_eq!(ranking.place(), Some(1), "so the best wick can set is the block in use");
    }

    #[test]
    fn a_network_counts_more_the_louder_it_is() {
        let w = Weights::of(&Tuning::default());
        assert_eq!([-95, -90, -75, -60, -40].map(|s| w.loudness(Some(s))), [0, 0, 50, 100, 100]);
        assert_eq!(w.loudness(None), 100, "a network whose strength was not reported counts fully");
        let radio = board_radio();
        let far = rank(&settings(149, 80, Goal::Speed), &Air { radio: &radio, heard: &[network("Far", 5745, None, -88)], loads: &[] });
        let near = rank(&settings(149, 80, Goal::Speed), &Air { radio: &radio, heard: &[network("Near", 5745, None, -55)], loads: &[] });
        assert!(far.current.points.sharing < near.current.points.sharing);
        let elsewhere =
            rank(&settings(149, 80, Goal::Speed), &Air { radio: &radio, heard: &[network("Other band", 2437, None, -40)], loads: &[] });
        assert!(elsewhere.current.sharing.is_empty() && elsewhere.current.overlapping.is_empty(), "2.4 GHz never touches a 5 GHz block");
    }

    #[test]
    fn every_weight_is_a_named_parameter_with_a_sane_default() {
        let mut keys: Vec<&str> = PARAMETERS.iter().map(|p| p.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), PARAMETERS.len());
        for p in PARAMETERS {
            assert!(p.allows(p.default) && p.key.starts_with("planner_") && p.help.len() > 40, "{}", p.key);
        }
        const { assert!(FAINT.default < LOUD.default && OVERLAP.default > SHARING.default, "overlap is worse than taking turns") };
        const { assert!(STABILITY_RADAR.default > SPEED_RADAR.default) };
        assert_eq!(whole(-1894), -19);
        assert_eq!(whole(1150), 12);
        assert_eq!(whole(0), 0);
    }
}
