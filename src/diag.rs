//! Live wireless link diagnostics decoded from existing receiver D7, D0 and D1
//! feature reports. Never invents RSSI or signal strength: all metrics come
//! directly from on-device microsecond report timestamps and radio counters.
use crate::views::*;
use eframe::egui::*;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const REPORT_D0: u8 = 0xd0;
pub const REPORT_D1: u8 = 0xd1;
pub const REPORT_D7: u8 = 0xd7;

// Tuning estimates for the measured 44.4 Hz pad. A 3 s view spans about
// 133 reports. Give D7 at least one compact refresh plus four input gaps,
// and the 250 ms counters three refreshes before judging their rates.
// 600 ms permits two compact polls and one 100 ms neutral timeout.
// Cap queues above their expected populations (134 reports, 12 counter
// snapshots in a window) even if an experimental device sends bogus data.
/// Rolling window length on the receiver's microsecond clock.
const WINDOW_US: u32 = 3_000_000;
/// Rolling window for D0/D1 counter deltas (firmware refreshes them every 250 ms).
const COUNTER_WINDOW: Duration = Duration::from_secs(3);
/// Minimum span before computing a rate from D7 or D4.
const MIN_RATE_SPAN_US: u32 = 350_000;
/// Minimum span before computing a retry rate (smooths 250 ms firmware quantization).
const MIN_COUNTER_SPAN: Duration = Duration::from_millis(750);
/// Minimum consecutive adjacent intervals before reporting jitter.
const MIN_JITTER_INTERVALS: usize = 4;
/// No new wireless report for this long while live indicates a stalled stream.
const STALL_TIMEOUT: Duration = Duration::from_millis(600);
/// Upper bound on a single plausible interval (matches firmware 2.5 s link loss).
const MAX_INTERVAL_US: u32 = 2_500_000;
/// Upper bound on a plausible timestamp jump across polls before resetting the window.
const MAX_JUMP_US: u32 = 10_000_000;
/// Upper bound on ACL fragmentation span within a single D7 entry.
const MAX_FRAGMENT_US: u32 = 2_000_000;
/// Number of recent consecutive intervals kept for the compact pacing strip.
pub const SPARKLINE_LEN: usize = 32;

/// One 20-byte `radio_sample_t` entry from feature D7 (`radio_history[3]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadioSample {
    pub id: u32,
    pub first_us: u32,
    pub accepted_us: u32,
    pub slot_to_first_us: u16,
    pub first_type: u8,
    pub fragments: u8,
    pub controls_us: u32,
}

/// Relevant baseband counters from feature D0 (60 bytes = 15 little-endian `u32`s).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct D0Stats {
    pub inputs: u32,
    pub rx_packets: u32,
    pub tx_packets: u32,
    /// Baseband CRC failures plus weak-symbol packets rejected for retry.
    pub crc_retries: u32,
}

/// Counters from feature D1 (12 bytes = `LATE`, `MAPPED`, signed `TEMP10`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct D1Stats {
    pub late_slots: u32,
    pub mapped: u32,
    pub temp10: i32,
}

/// Decode the 60-byte D7 `radio_history` payload into valid samples sorted by report ID.
pub fn decode_d7(payload: &[u8; 60]) -> Vec<RadioSample> {
    let mut out = Vec::with_capacity(3);
    for chunk in payload.as_chunks::<20>().0 {
        let id = u32::from_le_bytes(chunk[0..4].try_into().unwrap());
        if id == 0 {
            continue;
        }
        let first_us = u32::from_le_bytes(chunk[4..8].try_into().unwrap());
        let accepted_us = u32::from_le_bytes(chunk[8..12].try_into().unwrap());
        if accepted_us.wrapping_sub(first_us) > MAX_FRAGMENT_US {
            continue;
        }
        let slot_to_first_us = u16::from_le_bytes(chunk[12..14].try_into().unwrap());
        let first_type = chunk[14];
        let fragments = chunk[15];
        let controls_us = u32::from_le_bytes(chunk[16..20].try_into().unwrap());
        out.push(RadioSample {
            id,
            first_us,
            accepted_us,
            slot_to_first_us,
            first_type,
            fragments,
            controls_us,
        });
    }
    out.sort_unstable_by_key(|s| s.id);
    out.dedup_by_key(|s| s.id);
    out
}

/// Decode the 60-byte D0 payload (`trace[0..15]`).
pub fn decode_d0(payload: &[u8; 60]) -> D0Stats {
    let word = |i: usize| u32::from_le_bytes(payload[i * 4..i * 4 + 4].try_into().unwrap());
    D0Stats {
        inputs: word(10),
        rx_packets: word(12),
        tx_packets: word(13),
        crc_retries: word(14),
    }
}

/// Decode the 12-byte D1 payload (`LATE`, `MAPPED`, `TEMP10`).
pub fn decode_d1(payload: &[u8; 12]) -> D1Stats {
    D1Stats {
        late_slots: u32::from_le_bytes(payload[0..4].try_into().unwrap()),
        mapped: u32::from_le_bytes(payload[4..8].try_into().unwrap()),
        temp10: i32::from_le_bytes(payload[8..12].try_into().unwrap()),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkHealth {
    #[default]
    Unavailable,
    Measuring,
    Good,
    Fair,
    Poor,
}

impl LinkHealth {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unavailable => "Unavailable",
            Self::Measuring => "Measuring",
            Self::Good => "Good",
            Self::Fair => "Fair",
            Self::Poor => "Poor",
        }
    }
}

/// Compact snapshot published by the HID worker for UI rendering.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagnostics {
    pub health: LinkHealth,
    pub reason: &'static str,
    pub has_timing: bool,
    pub has_d0: bool,
    pub has_d1: bool,
    pub rate_hz: Option<f32>,
    pub median_interval_ms: Option<f32>,
    pub jitter_ms: Option<f32>,
    pub max_interval_ms: Option<f32>,
    pub observed_intervals: u32,
    pub window_reports: u32,
    pub skipped_samples: u32,
    pub crc_total: Option<u32>,
    pub crc_recent: Option<u32>,
    pub crc_per_sec: Option<f32>,
    pub late_total: Option<u32>,
    pub late_recent: Option<u32>,
    pub temp_c: Option<f32>,
    pub stalled: bool,
    pub recent_intervals_us: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Anchor {
    id: u32,
    accepted_us: u32,
}

#[derive(Clone, Copy)]
struct IntervalSample {
    id: u32,
    dt_us: u32,
}

#[derive(Clone, Copy)]
struct CounterSample {
    at: Instant,
    crc: Option<u32>,
    late: Option<u32>,
    temp10: Option<i32>,
}

#[derive(Clone, Copy)]
struct MappedSample {
    at: Instant,
    mapped: u32,
}

/// Worker-side stateful accumulator that converts raw D7/D0/D1 samples into
/// wrapped-safe, dropped-sample-aware link diagnostics.
#[derive(Default)]
pub struct Tracker {
    has_timing: bool,
    has_d0: bool,
    has_d1: bool,
    last_sample: Option<RadioSample>,
    last_advance: Option<Instant>,
    anchors: VecDeque<Anchor>,
    intervals: VecDeque<IntervalSample>,
    counters: VecDeque<CounterSample>,
    mapped_fallback: VecDeque<MappedSample>,
    last_mapped: Option<u32>,
}

impl Tracker {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn reset_timing(&mut self) {
        self.last_sample = None;
        self.anchors.clear();
        self.intervals.clear();
    }

    /// Ingest a sorted batch of D7 samples captured at `now`.
    pub fn ingest_d7(&mut self, samples: &[RadioSample], now: Instant) {
        self.has_timing = true;
        for &s in samples {
            if s.id == 0 || s.accepted_us.wrapping_sub(s.first_us) > MAX_FRAGMENT_US {
                continue;
            }
            if let Some(prev) = self.last_sample {
                if s.id == prev.id {
                    continue;
                }
                let id_gap = s.id.wrapping_sub(prev.id);
                // Ignore stale entries or detect a session/counter restart.
                if id_gap == 0 || id_gap > 0x8000_0000 {
                    if s.id < prev.id && prev.id.wrapping_sub(s.id) > 8 {
                        // Likely a receiver restart while USB stayed enumerated.
                        self.reset_timing();
                    } else {
                        continue;
                    }
                } else {
                    let dt_us = s.accepted_us.wrapping_sub(prev.accepted_us);
                    if dt_us == 0 || dt_us > MAX_JUMP_US {
                        // Clock discontinuity or very long pause: start a fresh window.
                        self.reset_timing();
                    } else if id_gap == 1 && dt_us <= MAX_INTERVAL_US {
                        // Strictly consecutive report pair: valid for jitter & pacing.
                        self.intervals.push_back(IntervalSample { id: s.id, dt_us });
                    }
                    // When id_gap > 1, intermediate reports were missed between polls.
                    // We exclude dt_us from intervals (so polling gaps never masquerade
                    // as wireless jitter) while anchors still preserve exact id_gap for rate.
                }
            }
            self.anchors.push_back(Anchor {
                id: s.id,
                accepted_us: s.accepted_us,
            });
            self.last_sample = Some(s);
            self.last_advance = Some(now);
            self.prune_timing(s.accepted_us);
        }
    }

    fn prune_timing(&mut self, newest_us: u32) {
        // Keep one anchor just past WINDOW_US so the span stays near 3 s, while
        // discarding older anchors once the next anchor still covers WINDOW_US.
        while self.anchors.len() > 2
            && newest_us.wrapping_sub(self.anchors[1].accepted_us) >= WINDOW_US
        {
            self.anchors.pop_front();
        }
        while self.anchors.len() > 200 {
            self.anchors.pop_front();
        }
        let start_id = self.anchors.front().map(|a| a.id);
        while let Some(front) = self.intervals.front() {
            let outside = start_id.is_some_and(|first| {
                front.id == first || front.id.wrapping_sub(first) > 0x8000_0000
            });
            if outside || self.intervals.len() > 160 {
                self.intervals.pop_front();
            } else {
                break;
            }
        }
    }

    /// Ingest D0 and/or D1 snapshots captured at `now`.
    pub fn ingest_counters(&mut self, d0: Option<D0Stats>, d1: Option<D1Stats>, now: Instant) {
        if d0.is_none() && d1.is_none() {
            return;
        }
        if d0.is_some() {
            self.has_d0 = true;
        }
        if d1.is_some() {
            self.has_d1 = true;
        }
        let next = CounterSample {
            at: now,
            crc: d0.map(|v| v.crc_retries),
            late: d1.map(|v| v.late_slots),
            temp10: d1.map(|v| v.temp10),
        };
        if let Some(prev) = self.counters.back() {
            let went_back = |a: Option<u32>, b: Option<u32>| match (a, b) {
                (Some(prev), Some(curr)) => curr.wrapping_sub(prev) > 0x8000_0000,
                _ => false,
            };
            if went_back(prev.crc, next.crc) || went_back(prev.late, next.late) {
                self.counters.clear();
            }
        }
        self.counters.push_back(next);
        while self.counters.len() > 2
            && now.saturating_duration_since(self.counters[1].at) >= COUNTER_WINDOW
        {
            self.counters.pop_front();
        }
        while self.counters.len() > 32 {
            self.counters.pop_front();
        }
    }

    /// Fallback rate tracking from D4's `MAPPED` counter when D7 is unavailable.
    pub fn ingest_d4_mapped(&mut self, mapped: u32, now: Instant) {
        // The worker switches here after repeated D7 failures. Discard its
        // old clock so fresh mapped reports cannot be labeled stalled.
        if self.has_timing {
            self.reset_timing();
            self.has_timing = false;
        }
        if let Some(prev) = self.last_mapped {
            if mapped == prev {
                return;
            }
            if mapped.wrapping_sub(prev) > 0x8000_0000 {
                self.mapped_fallback.clear();
            }
        }
        self.last_mapped = Some(mapped);
        self.last_advance = Some(now);
        self.mapped_fallback
            .push_back(MappedSample { at: now, mapped });
        while self.mapped_fallback.len() > 2
            && now.saturating_duration_since(self.mapped_fallback[1].at) >= COUNTER_WINDOW
        {
            self.mapped_fallback.pop_front();
        }
        while self.mapped_fallback.len() > 160 {
            self.mapped_fallback.pop_front();
        }
    }

    /// Compute the current `Diagnostics` summary for the UI snapshot.
    pub fn snapshot(&self, live: bool, now: Instant) -> Diagnostics {
        if !live {
            return Diagnostics {
                health: LinkHealth::Unavailable,
                reason: "Controller disconnected",
                ..Default::default()
            };
        }

        let mut d = Diagnostics {
            has_timing: self.has_timing,
            has_d0: self.has_d0,
            has_d1: self.has_d1,
            ..Default::default()
        };

        // 1. Report rate and window coverage from D7 (or D4 fallback).
        if self.has_timing {
            if let (Some(first), Some(last)) = (self.anchors.front(), self.anchors.back()) {
                let delta_id = last.id.wrapping_sub(first.id);
                let delta_us = last.accepted_us.wrapping_sub(first.accepted_us);
                d.window_reports = delta_id;
                if delta_id >= 2 && (MIN_RATE_SPAN_US..=MAX_JUMP_US).contains(&delta_us) {
                    d.rate_hz = Some(delta_id as f32 * 1_000_000.0 / delta_us as f32);
                }
            }
            // Consecutive adjacent intervals within the anchor window.
            let observed = self.intervals.len() as u32;
            d.observed_intervals = observed;
            d.skipped_samples = d.window_reports.saturating_sub(observed);

            if observed >= MIN_JITTER_INTERVALS as u32 {
                let mut sorted: Vec<u32> = self.intervals.iter().map(|s| s.dt_us).collect();
                sorted.sort_unstable();
                let median = percentile(&sorted, 50);
                let max_dt = *sorted.last().unwrap();
                let mut devs: Vec<u32> = sorted.iter().map(|&dt| dt.abs_diff(median)).collect();
                devs.sort_unstable();
                let p95_dev = percentile(&devs, 95);
                d.median_interval_ms = Some(median as f32 / 1000.0);
                d.jitter_ms = Some(p95_dev as f32 / 1000.0);
                d.max_interval_ms = Some(max_dt as f32 / 1000.0);
            }
            let skip = self.intervals.len().saturating_sub(SPARKLINE_LEN);
            d.recent_intervals_us = self.intervals.iter().skip(skip).map(|s| s.dt_us).collect();
        } else if let (Some(first), Some(last)) =
            (self.mapped_fallback.front(), self.mapped_fallback.back())
        {
            let delta = last.mapped.wrapping_sub(first.mapped);
            let dt = last.at.saturating_duration_since(first.at);
            d.window_reports = delta;
            if delta >= 2 && dt.as_micros() >= u128::from(MIN_RATE_SPAN_US) {
                d.rate_hz = Some(delta as f32 / dt.as_secs_f32());
            }
        }

        // 2. D0/D1 counters (CRC/weak retries, late radio replies, board temperature).
        if let Some(last) = self.counters.back() {
            d.crc_total = self.counters.iter().rev().find_map(|c| c.crc);
            d.late_total = self.counters.iter().rev().find_map(|c| c.late);
            if let Some(t10) = self.counters.iter().rev().find_map(|c| c.temp10) {
                if (-200..=1200).contains(&t10) && t10 != 0 {
                    d.temp_c = Some(t10 as f32 / 10.0);
                }
            }
            if let (Some((first_late, _)), Some(last_late)) = (
                self.counters
                    .iter()
                    .enumerate()
                    .find_map(|(idx, c)| c.late.map(|v| (v, idx))),
                d.late_total,
            ) {
                if self.counters.len() >= 2
                    && self.counters.iter().filter(|c| c.late.is_some()).count() >= 2
                {
                    d.late_recent = Some(last_late.wrapping_sub(first_late));
                }
            }
            if let (Some((first_at, first_crc)), Some(last_crc)) = (
                self.counters.iter().find_map(|c| c.crc.map(|v| (c.at, v))),
                d.crc_total,
            ) {
                let dt = last.at.saturating_duration_since(first_at);
                if dt >= MIN_COUNTER_SPAN {
                    let delta = last_crc.wrapping_sub(first_crc);
                    d.crc_recent = Some(delta);
                    d.crc_per_sec = Some(delta as f32 / dt.as_secs_f32());
                }
            }
        }

        // 3. Stream freshness check (prevents stale "Good" if reports stop arriving).
        if let Some(adv) = self.last_advance {
            if now.saturating_duration_since(adv) >= STALL_TIMEOUT {
                d.stalled = true;
            }
        }

        // 4. Meaningful link health classification grounded in real DS3 baselines
        //    (nominal ~44.4 Hz / 22.5 ms; moving play ~1-3.4 retries/s, ~1.3-2.5 ms p95 jitter).
        let (health, reason) = classify(&d);
        d.health = health;
        d.reason = reason;
        d
    }
}

/// Nearest-rank percentile (`p` in `1..=100`) on a non-empty ascending slice.
fn percentile(sorted: &[u32], p: usize) -> u32 {
    let idx = (sorted.len() * p).div_ceil(100).saturating_sub(1);
    sorted[idx.min(sorted.len() - 1)]
}

// Advisory estimates, not signal strength. The 39/30 Hz boundaries flag
// ~12% and ~33% below nominal. 6/15 ms are roughly a quarter/two thirds
// of one period. Retry cutoffs are ~2x/5x the rounded moving baseline
// (4/s). One late slot merits attention, one per second is persistent.
fn classify(d: &Diagnostics) -> (LinkHealth, &'static str) {
    if !d.has_timing && !d.has_d0 && !d.has_d1 && d.rate_hz.is_none() {
        return (
            LinkHealth::Unavailable,
            "Diagnostics unavailable on this firmware",
        );
    }
    if d.stalled {
        return (LinkHealth::Poor, "No new wireless reports");
    }
    if d.late_recent.is_some_and(|n| n >= 3) {
        return (LinkHealth::Poor, "Repeated late radio replies");
    }
    if d.rate_hz.is_some_and(|hz| hz < 30.0) {
        return (LinkHealth::Poor, "Low wireless report rate");
    }
    if d.jitter_ms.is_some_and(|j| j >= 15.0) {
        return (LinkHealth::Poor, "Heavy interval jitter");
    }
    if d.crc_per_sec.is_some_and(|r| r >= 20.0) {
        return (LinkHealth::Poor, "Heavy CRC / weak retries");
    }
    if d.late_recent.is_some_and(|n| n >= 1) {
        return (LinkHealth::Fair, "Late radio replies detected");
    }
    if d.rate_hz.is_some_and(|hz| hz < 39.0) {
        return (LinkHealth::Fair, "Reduced wireless report rate");
    }
    if d.jitter_ms.is_some_and(|j| j >= 6.0) {
        return (LinkHealth::Fair, "Elevated interval jitter");
    }
    if d.crc_per_sec.is_some_and(|r| r >= 8.0) {
        return (LinkHealth::Fair, "Elevated CRC / weak retries");
    }
    let ready = if d.has_timing {
        d.rate_hz.is_some() && d.jitter_ms.is_some()
    } else {
        d.rate_hz.is_some() || d.crc_per_sec.is_some()
    };
    if !ready {
        return (LinkHealth::Measuring, "Collecting link samples…");
    }
    (LinkHealth::Good, "Steady wireless link")
}

// --- Compact UI rendering inside Controller monitor ---

const GOOD_BG: Color32 = Color32::from_rgb(232, 249, 242);
const GOOD_FG: Color32 = Color32::from_rgb(18, 128, 92);
const FAIR_BG: Color32 = Color32::from_rgb(255, 244, 224);
const FAIR_FG: Color32 = Color32::from_rgb(154, 92, 12);
const FAIR_DOT: Color32 = Color32::from_rgb(224, 148, 34);
const POOR_BG: Color32 = Color32::from_rgb(253, 236, 236);
const POOR_FG: Color32 = Color32::from_rgb(180, 42, 42);
const POOR_DOT: Color32 = Color32::from_rgb(214, 69, 69);

fn health_colors(health: LinkHealth) -> (Color32, Color32, Color32) {
    match health {
        LinkHealth::Good => (GOOD_BG, GOOD_FG, MINT),
        LinkHealth::Fair => (FAIR_BG, FAIR_FG, FAIR_DOT),
        LinkHealth::Poor => (POOR_BG, POOR_FG, POOR_DOT),
        LinkHealth::Measuring | LinkHealth::Unavailable => (BG, MUTE, FADE),
    }
}

pub fn summary_line(d: &Diagnostics) -> String {
    if d.health == LinkHealth::Unavailable {
        return d.reason.to_owned();
    }
    if d.stalled {
        return "Stalled · waiting for reports".into();
    }
    let mut parts = Vec::with_capacity(4);
    if let Some(hz) = d.rate_hz {
        parts.push(format!("{hz:.1} Hz"));
    }
    if let Some(j) = d.jitter_ms {
        parts.push(format!("±{j:.1} ms"));
    }
    if let Some(r) = d.crc_per_sec {
        if r < 0.05 {
            parts.push("0 retries/s".into());
        } else {
            parts.push(format!("{r:.1} retries/s"));
        }
    } else if let Some(total) = d.crc_total {
        parts.push(format!("{total} retries"));
    }
    if let Some(late) = d.late_recent.filter(|&n| n > 0) {
        parts.push(format!("{late} late"));
    }
    if parts.is_empty() {
        d.reason.to_owned()
    } else {
        parts.join(" · ")
    }
}

fn tooltip(d: &Diagnostics) -> String {
    let mut lines = vec![format!("Link health: {} — {}", d.health.label(), d.reason)];
    if let Some(hz) = d.rate_hz {
        let med = d
            .median_interval_ms
            .map(|m| format!(" (median {m:.1} ms)"))
            .unwrap_or_default();
        lines.push(format!("Report rate: {hz:.1} Hz{med}"));
    }
    if let Some(j) = d.jitter_ms {
        let max = d
            .max_interval_ms
            .map(|m| format!(", peak {m:.1} ms"))
            .unwrap_or_default();
        lines.push(format!("Interval jitter (p95): ±{j:.1} ms{max}"));
    }
    if let Some(total) = d.crc_total {
        let rate = d
            .crc_per_sec
            .map(|r| format!(" ({r:.1}/s recent)"))
            .unwrap_or_default();
        lines.push(format!("CRC / weak retries: {total} session{rate}"));
    }
    if let Some(total) = d.late_total {
        let recent = d.late_recent.unwrap_or(0);
        lines.push(format!(
            "Late radio replies: {total} session ({recent} recent)"
        ));
    }
    if d.has_timing && d.window_reports > 0 {
        lines.push(format!(
            "Consecutive samples: {} of {} reports in window ({} skipped between polls)",
            d.observed_intervals, d.window_reports, d.skipped_samples
        ));
    }
    lines.push("Measured from receiver D7/D0/D1 telemetry (no RSSI estimate).".into());
    lines.join("\n")
}

/// Compact single-line live diagnostics strip with health pill and Details toggle.
pub fn bar(ui: &mut Ui, d: &Diagnostics, expanded: &mut bool) {
    let (pill_bg, pill_fg, dot) = health_colors(d.health);
    let tip = tooltip(d);
    let summary = summary_line(d);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 6.;
        ui.separator();
        ui.spacing_mut().interact_size.y = 24.;
        ui.spacing_mut().item_spacing.x = 8.;
        ui.horizontal(|ui| {
            // Health badge pill.
            let pill_text = match d.health {
                LinkHealth::Measuring | LinkHealth::Unavailable => "Link",
                _ => d.health.label(),
            };
            Frame::new()
                .fill(pill_bg)
                .corner_radius(10)
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(7., 10.), Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5, dot);
                        ui.label(txt(pill_text, 12.5, pill_fg).strong());
                    });
                })
                .response
                .on_hover_text(&tip);

            let btn_label = if *expanded { "Hide" } else { "Details" };
            let btn_w = 64.;
            let summary_w = (ui.available_width() - btn_w - 8.).max(20.);
            ui.allocate_ui_with_layout(
                vec2(summary_w, 24.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(summary_w);
                    ui.add(Label::new(txt(&summary, 13., MUTE)).truncate())
                        .on_hover_text(&tip);
                },
            );

            let btn = Button::new(txt(btn_label, 12.5, if *expanded { BLUE } else { INK }))
                .fill(if *expanded { SKY } else { BG })
                .stroke(Stroke::new(1_f32, if *expanded { BLUE } else { LINE }))
                .corner_radius(6)
                .min_size(vec2(btn_w, 24.));
            let resp = ui.add(btn);
            focus_ring(ui, &resp);
            resp.widget_info(|| {
                WidgetInfo::selected(WidgetType::Checkbox, true, *expanded, "Link diagnostics")
            });
            if resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Toggle detailed link diagnostics")
                .clicked()
            {
                *expanded = !*expanded;
            }
        });
    });
}

fn tile(ui: &mut Ui, label: &str, value: &str, sub: &str, accent: Color32, tip: &str) {
    Frame::new()
        .fill(BG)
        .stroke(Stroke::new(1_f32, LINE))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 1.;
            ui.add(Label::new(txt(label, 11.5, MUTE)).truncate());
            ui.add(Label::new(txt(value, 14.5, accent).strong()).truncate());
            ui.add(Label::new(txt(sub, 11., MUTE)).truncate());
        })
        .response
        .on_hover_text(tip);
}

fn spacing_strip(ui: &mut Ui, d: &Diagnostics) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
    let p = ui.painter();
    p.rect(r, 7, BG, (1., LINE), StrokeKind::Inside);

    if d.recent_intervals_us.is_empty() {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            if d.has_timing {
                "Waiting for consecutive D7 report intervals…"
            } else {
                "Per-report microsecond timing unavailable on this firmware"
            },
            FontId::proportional(11.5),
            MUTE,
        );
        return;
    }

    let med_us = d.median_interval_ms.map(|m| m * 1000.0).unwrap_or(22_500.0);
    // Reserve the top header band for labels so high jitter spikes never overlap text.
    p.text(
        pos2(r.left() + 8., r.top() + 3.),
        Align2::LEFT_TOP,
        format!("Report spacing · {:.1} ms med", med_us / 1000.0),
        FontId::proportional(10.5),
        MUTE,
    );
    p.text(
        pos2(r.right() - 8., r.top() + 3.),
        Align2::RIGHT_TOP,
        "10–45 ms",
        FontId::proportional(10.5),
        MUTE,
    );

    let plot = Rect::from_min_max(
        pos2(r.left() + 8., r.top() + 16.),
        pos2(r.right() - 8., r.bottom() - 4.),
    );
    let lo = 10_000.0_f32;
    let hi = 45_000.0_f32;
    let y_for = |us: f32| {
        let t = ((us - lo) / (hi - lo)).clamp(0.0, 1.0);
        plot.bottom() - plot.height() * t
    };

    let ref_y = y_for(med_us);
    p.line_segment(
        [pos2(plot.left(), ref_y), pos2(plot.right(), ref_y)],
        (1., LINE),
    );

    let n = d.recent_intervals_us.len();
    let step = plot.width() / SPARKLINE_LEN as f32;
    let start_x = plot.right() - step * n as f32;
    let bar_w = (step - 2.0).max(2.0);
    for (i, &dt_us) in d.recent_intervals_us.iter().enumerate() {
        let x = start_x + i as f32 * step + step * 0.5;
        let y = y_for(dt_us as f32);
        let dev_ms = (dt_us as f32 - med_us).abs() / 1000.0;
        let color = if dev_ms >= 15.0 {
            POOR_DOT
        } else if dev_ms >= 6.0 {
            FAIR_DOT
        } else {
            BLUE
        };
        let top = y.min(ref_y);
        let bottom = y.max(ref_y).max(top + 2.5);
        p.rect_filled(
            Rect::from_min_max(pos2(x - bar_w * 0.5, top), pos2(x + bar_w * 0.5, bottom)),
            1.5,
            color,
        );
    }

    resp.on_hover_text(
        "Recent consecutive wireless report intervals from D7 (10–45 ms scale). Blue is steady, amber >= 6 ms deviation, red >= 15 ms.",
    );
}

/// Compact expanded diagnostics drawer: 4 metric tiles, interval pacing strip, and sample coverage.
pub fn details(ui: &mut Ui, d: &Diagnostics) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 5.;
        let rate_val = d
            .rate_hz
            .map(|hz| format!("{hz:.1} Hz"))
            .unwrap_or_else(|| "—".into());
        let rate_sub = if let Some(med) = d.median_interval_ms {
            format!("{med:.1} ms med")
        } else if !d.has_timing && d.rate_hz.is_some() {
            "from D4 count".into()
        } else {
            "collecting".into()
        };
        let rate_color = match d.rate_hz {
            Some(hz) if hz < 30.0 => POOR_FG,
            Some(hz) if hz < 39.0 => FAIR_FG,
            _ => INK,
        };

        let jitter_val = d
            .jitter_ms
            .map(|j| format!("±{j:.1} ms"))
            .unwrap_or_else(|| "—".into());
        let jitter_sub = d
            .max_interval_ms
            .map(|m| format!("peak {m:.1} ms"))
            .unwrap_or_else(|| {
                if d.has_timing {
                    "adjacent only".into()
                } else {
                    "no D7".into()
                }
            });
        let jitter_color = match d.jitter_ms {
            Some(j) if j >= 15.0 => POOR_FG,
            Some(j) if j >= 6.0 => FAIR_FG,
            _ => INK,
        };

        let crc_val = d
            .crc_total
            .map(|n| n.to_string())
            .unwrap_or_else(|| "—".into());
        let crc_sub = d
            .crc_per_sec
            .map(|r| format!("{r:.1} /s"))
            .unwrap_or_else(|| {
                if d.has_d0 {
                    "warming up".into()
                } else {
                    "no D0".into()
                }
            });
        let crc_color = match d.crc_per_sec {
            Some(r) if r >= 20.0 => POOR_FG,
            Some(r) if r >= 8.0 => FAIR_FG,
            _ => INK,
        };

        let late_val = d
            .late_total
            .map(|n| n.to_string())
            .unwrap_or_else(|| "—".into());
        let late_sub = d
            .late_recent
            .map(|n| format!("{n} recent"))
            .unwrap_or_else(|| {
                if d.has_d1 {
                    "session".into()
                } else {
                    "no D1".into()
                }
            });
        let late_color = match d.late_recent {
            Some(n) if n >= 3 => POOR_FG,
            Some(n) if n >= 1 => FAIR_FG,
            _ => INK,
        };

        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            ui.columns(4, |cols| {
                tile(
                    &mut cols[0],
                    "Report rate",
                    &rate_val,
                    &rate_sub,
                    rate_color,
                    "Actual wireless report rate from on-device microsecond IDs (accounts for skipped poll samples).",
                );
                tile(
                    &mut cols[1],
                    "Jitter (p95)",
                    &jitter_val,
                    &jitter_sub,
                    jitter_color,
                    "95th-percentile deviation from median spacing using strictly consecutive report IDs.",
                );
                tile(
                    &mut cols[2],
                    "CRC / weak",
                    &crc_val,
                    &crc_sub,
                    crc_color,
                    "Payloads rejected for CRC errors or weak symbols and retried by the controller (D0).",
                );
                tile(
                    &mut cols[3],
                    "Late replies",
                    &late_val,
                    &late_sub,
                    late_color,
                    "Bluetooth replies skipped because radio rendering missed the slot deadline (D1).",
                );
            });
        });

        spacing_strip(ui, d);

        let mut footer = vec![d.reason.to_owned()];
        if d.has_timing && d.window_reports > 0 {
            if d.skipped_samples > 0 {
                footer.push(format!(
                    "{}/{} consecutive ({} skipped)",
                    d.observed_intervals, d.window_reports, d.skipped_samples
                ));
            } else {
                footer.push(format!("{} consecutive", d.observed_intervals));
            }
        }
        if let Some(t) = d.temp_c {
            footer.push(format!("{t:.1}°C"));
        }
        let foot_text = footer.join(" · ");
        ui.add(Label::new(txt(&foot_text, 12., MUTE)).truncate())
            .on_hover_text(tooltip(d));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_d7(entries: &[(u32, u32, u32, u16, u8, u8, u32)]) -> [u8; 60] {
        let mut buf = [0u8; 60];
        for (i, &(id, first, accepted, offset, kind, frags, ctrl)) in
            entries.iter().take(3).enumerate()
        {
            let o = i * 20;
            buf[o..o + 4].copy_from_slice(&id.to_le_bytes());
            buf[o + 4..o + 8].copy_from_slice(&first.to_le_bytes());
            buf[o + 8..o + 12].copy_from_slice(&accepted.to_le_bytes());
            buf[o + 12..o + 14].copy_from_slice(&offset.to_le_bytes());
            buf[o + 14] = kind;
            buf[o + 15] = frags;
            buf[o + 16..o + 20].copy_from_slice(&ctrl.to_le_bytes());
        }
        buf
    }

    fn pack_d0(inputs: u32, rx: u32, tx: u32, crc: u32) -> [u8; 60] {
        let mut buf = [0u8; 60];
        buf[40..44].copy_from_slice(&inputs.to_le_bytes());
        buf[48..52].copy_from_slice(&rx.to_le_bytes());
        buf[52..56].copy_from_slice(&tx.to_le_bytes());
        buf[56..60].copy_from_slice(&crc.to_le_bytes());
        buf
    }

    fn pack_d1(late: u32, mapped: u32, temp10: i32) -> [u8; 12] {
        let mut buf = [0u8; 12];
        buf[0..4].copy_from_slice(&late.to_le_bytes());
        buf[4..8].copy_from_slice(&mapped.to_le_bytes());
        buf[8..12].copy_from_slice(&temp10.to_le_bytes());
        buf
    }

    #[test]
    fn decodes_d7_d0_d1_wire_layouts() {
        // Out-of-order ring slots as written by `radio_history[id % 3]`.
        let raw_d7 = pack_d7(&[
            (12, 200_000, 211_250, 800, 4, 2, 480),
            (10, 155_000, 166_250, 810, 4, 2, 0),
            (11, 177_500, 188_750, 790, 4, 2, u32::MAX),
        ]);
        let samples = decode_d7(&raw_d7);
        assert_eq!(samples.len(), 3);
        assert_eq!(samples[0].id, 10);
        assert_eq!(samples[1].id, 11);
        assert_eq!(samples[2].id, 12);
        assert_eq!(samples[2].slot_to_first_us, 800);
        assert_eq!(samples[2].fragments, 2);
        assert_eq!(samples[1].controls_us, u32::MAX);

        // Empty (id=0) and implausible torn fragmentation entries are ignored.
        let bad_d7 = pack_d7(&[
            (0, 10, 20, 0, 0, 0, 0),
            (5, 100, 100 + MAX_FRAGMENT_US + 1, 0, 4, 2, 0),
            (6, 50_000, 61_250, 500, 4, 2, 0),
        ]);
        let good = decode_d7(&bad_d7);
        assert_eq!(good.len(), 1);
        assert_eq!(good[0].id, 6);

        let d0 = decode_d0(&pack_d0(1024, 18_293, 2_058, 79));
        assert_eq!(
            d0,
            D0Stats {
                inputs: 1024,
                rx_packets: 18_293,
                tx_packets: 2_058,
                crc_retries: 79,
            }
        );

        let d1 = decode_d1(&pack_d1(2, 1024, 425));
        assert_eq!(
            d1,
            D1Stats {
                late_slots: 2,
                mapped: 1024,
                temp10: 425,
            }
        );
    }

    #[test]
    fn skipped_poll_samples_keep_rate_exact_and_never_pollute_jitter() {
        let mut tracker = Tracker::default();
        let t0 = Instant::now();
        // Simulate polling D7 every ~225 ms (every 10 reports), each read returning
        // 3 consecutive entries from radio_history[3] at steady 22.5 ms (44.44 Hz).
        for poll in 0..10u32 {
            let base_id = 100 + poll * 10;
            let now = t0 + Duration::from_millis(u64::from(poll) * 225);
            let mut batch = Vec::new();
            for k in 0..3u32 {
                let id = base_id + k;
                let acc = id * 22_500;
                batch.push(RadioSample {
                    id,
                    first_us: acc - 11_250,
                    accepted_us: acc,
                    slot_to_first_us: 800,
                    first_type: 4,
                    fragments: 2,
                    controls_us: 0,
                });
            }
            tracker.ingest_d7(&batch, now);
        }
        let now = t0 + Duration::from_millis(9 * 225);
        let d = tracker.snapshot(true, now);
        let rate = d.rate_hz.expect("rate computed");
        assert!((rate - 44.444).abs() < 0.05, "rate={rate}");
        assert!((d.median_interval_ms.unwrap() - 22.5).abs() < 0.05);
        assert!(d.jitter_ms.unwrap() < 0.05, "jitter={:?}", d.jitter_ms);
        assert_eq!(d.observed_intervals, 20);
        assert_eq!(d.window_reports, 92);
        assert_eq!(d.skipped_samples, 72);
        assert_eq!(d.health, LinkHealth::Good);
    }

    #[test]
    fn microsecond_clock_wraparound_stays_accurate() {
        let mut tracker = Tracker::default();
        let t0 = Instant::now();
        let start_us = u32::MAX - 200_000;
        for i in 0..30u32 {
            let acc = start_us.wrapping_add(i * 22_500);
            let s = RadioSample {
                id: 500 + i,
                first_us: acc.wrapping_sub(11_250),
                accepted_us: acc,
                slot_to_first_us: 800,
                first_type: 4,
                fragments: 2,
                controls_us: 0,
            };
            tracker.ingest_d7(&[s], t0 + Duration::from_micros(u64::from(i) * 22_500));
        }
        let d = tracker.snapshot(true, t0 + Duration::from_micros(29 * 22_500));
        assert!((d.rate_hz.unwrap() - 44.444).abs() < 0.1);
        assert!((d.median_interval_ms.unwrap() - 22.5).abs() < 0.05);
        assert!(d.jitter_ms.unwrap() < 0.05);
        assert_eq!(d.health, LinkHealth::Good);
    }

    #[test]
    fn real_world_moving_baseline_is_good_and_degradation_triggers_fair_and_poor() {
        let t0 = Instant::now();
        // Moving baseline from slot-final.log: ~44.4 Hz, ~1.25 ms jitter, 3.4 retries/s, 0 late.
        let mut good = Tracker::default();
        let mut acc = 1_000_000u32;
        for i in 0..60u32 {
            let dt = match i % 10 {
                0 => 23_750,
                5 => 21_250,
                _ => 22_500,
            };
            acc = acc.wrapping_add(dt);
            let now = t0 + Duration::from_micros(u64::from(acc - 1_000_000));
            good.ingest_d7(
                &[RadioSample {
                    id: 1 + i,
                    first_us: acc - 11_250,
                    accepted_us: acc,
                    slot_to_first_us: 800,
                    first_type: 4,
                    fragments: 2,
                    controls_us: 0,
                }],
                now,
            );
            if i % 10 == 0 {
                good.ingest_counters(
                    Some(D0Stats {
                        inputs: 1 + i,
                        rx_packets: i * 18,
                        tx_packets: i * 2,
                        crc_retries: i / 15, // ~3/s
                    }),
                    Some(D1Stats {
                        late_slots: 0,
                        mapped: 1 + i,
                        temp10: 412,
                    }),
                    now,
                );
            }
        }
        let d = good.snapshot(true, t0 + Duration::from_micros(u64::from(acc - 1_000_000)));
        assert_eq!(d.health, LinkHealth::Good);
        assert!(d.jitter_ms.unwrap() <= 1.3);
        assert_eq!(d.temp_c, Some(41.2));

        // Elevated CRC retries (~10/s) -> Fair.
        let mut fair_crc = Tracker::default();
        fair_crc.ingest_counters(
            Some(D0Stats {
                inputs: 100,
                rx_packets: 1000,
                tx_packets: 200,
                crc_retries: 10,
            }),
            Some(D1Stats {
                late_slots: 0,
                mapped: 100,
                temp10: 420,
            }),
            t0,
        );
        fair_crc.ingest_counters(
            Some(D0Stats {
                inputs: 145,
                rx_packets: 1800,
                tx_packets: 300,
                crc_retries: 20,
            }),
            Some(D1Stats {
                late_slots: 0,
                mapped: 145,
                temp10: 420,
            }),
            t0 + Duration::from_secs(1),
        );
        let d = fair_crc.snapshot(true, t0 + Duration::from_secs(1));
        assert_eq!(d.health, LinkHealth::Fair);
        assert!(d.reason.contains("CRC"));

        // Heavy wireless stalls (dropped reports -> 45 ms consecutive gaps) -> Poor.
        let mut poor = Tracker::default();
        let mut acc = 100_000u32;
        for i in 0..25u32 {
            let dt = if i % 4 == 0 { 45_000 } else { 22_500 };
            acc += dt;
            let now = t0 + Duration::from_micros(u64::from(acc - 100_000));
            poor.ingest_d7(
                &[RadioSample {
                    id: 1 + i,
                    first_us: acc - 11_250,
                    accepted_us: acc,
                    slot_to_first_us: 800,
                    first_type: 4,
                    fragments: 2,
                    controls_us: 0,
                }],
                now,
            );
        }
        let d = poor.snapshot(true, t0 + Duration::from_micros(u64::from(acc - 100_000)));
        assert_eq!(d.health, LinkHealth::Poor);
        assert!(d.jitter_ms.unwrap() >= 22.0);
    }

    #[test]
    fn d4_recovers_if_a_previously_working_timing_probe_fails() {
        let start = Instant::now();
        let mut tracker = Tracker::default();
        let first = pack_d7(&[(1, 1200, 1300, 100, 4, 2, 0)]);
        tracker.ingest_d7(&decode_d7(&first), start);
        for id in 2..=50 {
            tracker.ingest_d4_mapped(id, start + Duration::from_micros(u64::from(id) * 22500));
        }
        let d = tracker.snapshot(true, start + Duration::from_millis(1125));
        assert!(!d.stalled && !d.has_timing);
        assert!(d.rate_hz.is_some_and(|hz| (hz - 44.444).abs() < 0.01));
        assert_eq!(d.jitter_ms, None);
    }

    #[test]
    fn stall_and_late_replies_and_d4_fallback_are_handled_honestly() {
        let t0 = Instant::now();
        // D4-only fallback when firmware lacks D7/D0/D1.
        let mut fallback = Tracker::default();
        for i in 0..25u32 {
            fallback.ingest_d4_mapped(10 + i, t0 + Duration::from_millis(u64::from(i) * 23));
        }
        let d = fallback.snapshot(true, t0 + Duration::from_millis(24 * 23));
        assert!(!d.has_timing);
        assert!(d.rate_hz.unwrap() > 40.0);
        assert_eq!(d.jitter_ms, None);
        assert_eq!(d.health, LinkHealth::Good);

        // Stalled stream while still marked live -> Poor.
        let stalled = fallback.snapshot(true, t0 + Duration::from_secs(2));
        assert!(stalled.stalled);
        assert_eq!(stalled.health, LinkHealth::Poor);

        // Disconnected always resets health to Unavailable.
        let off = fallback.snapshot(false, t0 + Duration::from_secs(2));
        assert_eq!(off.health, LinkHealth::Unavailable);
        assert_eq!(off.rate_hz, None);

        // Late replies trigger Fair (1-2) and Poor (>=3).
        let mut late = Tracker::default();
        late.ingest_counters(
            None,
            Some(D1Stats {
                late_slots: 0,
                mapped: 100,
                temp10: 400,
            }),
            t0,
        );
        late.ingest_counters(
            None,
            Some(D1Stats {
                late_slots: 1,
                mapped: 144,
                temp10: 400,
            }),
            t0 + Duration::from_secs(1),
        );
        assert_eq!(
            late.snapshot(true, t0 + Duration::from_secs(1)).health,
            LinkHealth::Fair
        );
        late.ingest_counters(
            None,
            Some(D1Stats {
                late_slots: 4,
                mapped: 188,
                temp10: 400,
            }),
            t0 + Duration::from_secs(2),
        );
        assert_eq!(
            late.snapshot(true, t0 + Duration::from_secs(2)).health,
            LinkHealth::Poor
        );
    }
}
