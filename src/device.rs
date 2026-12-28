use crate::bank;
use crate::diag::{self, Diagnostics};
use crate::model::{Extra, Settings, TurboButton};
use hidapi::{HidApi, HidDevice};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub slot: u8,
    pub session: u64,
    pub receiver: Option<Receiver>,
    pub receivers: Vec<Receiver>,
    pub select: Option<Receiver>,
    pub rescan: bool,
    pub change: Option<bank::Change>,
    pub names: bank::Names,
    pub apply_name: String,
    pub occupied: u8,
    pub shifted: bool,
    pub latched: u16,
    pub active: Option<Settings>,
    pub turbo_caps: u8,
    pub data: [u8; 32],
    pub error: String,
    pub applying: bool,
    pub message: String,
    pub revision: u32,
    pub request: Option<(Settings, u8, u32)>,
    pub delivery_request: Option<u8>,
    pub delivery_result: String,
    pub diag: Diagnostics,
    pub diag_detail: bool,
}
pub fn compatible(settings: &Settings, data: &[u8; 32], turbo_caps: u8) -> bool {
    if settings.problem().is_some() || (settings.extra != Extra::default() && turbo_caps & 4 == 0) {
        return false;
    }
    if settings.turbo_button == TurboButton::R2 && turbo_caps & 1 == 0 {
        return false;
    }
    if settings.vary_timing && turbo_caps & 2 == 0 {
        return false;
    }
    let extended = settings.packet()[31] != 0 || !matches!(settings.turbo_hz, 0 | 5 | 8 | 10);
    (!extended || data[31] & 8 != 0) && (settings.turbo_hz == 0 || data[31] & 1 != 0)
}
impl Snapshot {
    pub fn live(&self) -> bool {
        self.active.is_some() && self.data[1] == 1
    }
    // Use the receiver's actual rate, even while editing a different draft.
    pub fn turbo_state(&self) -> Option<(u8, bool)> {
        let saved = self.active?.turbo_hz;
        let hz = if self.data[31] & 8 != 0 {
            self.data[31] >> 4
        } else {
            saved
        };
        (self.live() && hz != 0 && self.data[31] & 2 != 0).then_some((hz, self.data[31] & 4 != 0))
    }
    pub fn delivery(&self) -> Option<u8> {
        (self.live() && matches!(self.data[29], 1 | 2)).then_some(self.data[29])
    }
    pub fn battery(&self) -> &'static str {
        match self.data[2] {
            0 => "Empty",
            1 => "Critical",
            2 => "~25%",
            3 => "~50%",
            4 => "~75%",
            5 | 0xef => "Full",
            0xee => "Charging",
            _ => "Unknown",
        }
    }
}
pub type Link = Arc<Mutex<Snapshot>>;

fn read(d: &HidDevice, id: u8) -> Result<[u8; 32], String> {
    // Windows HID allocates the longest declared feature (60 bytes + ID).
    let mut b = [0u8; 61];
    b[0] = id;
    let n = d.get_feature_report(&mut b).map_err(|e| e.to_string())?;
    if n < 33 || b[0] != id || b[1] != 1 {
        return Err("Update receiver firmware".into());
    }
    Ok(b[1..33].try_into().unwrap())
}
fn read_feature(d: &HidDevice, id: u8, min_payload: usize) -> Option<[u8; 60]> {
    let mut b = [0u8; 61];
    b[0] = id;
    let n = d.get_feature_report(&mut b).ok()?;
    if n < min_payload + 1 || b[0] != id {
        return None;
    }
    Some(b[1..].try_into().unwrap())
}

// Stop probing an unsupported optional diagnostic feature after a few failed
// reads so older or experimental firmwares see no extra EP0 traffic.
struct FeatureProbe {
    failures: u8,
}
impl FeatureProbe {
    const LIMIT: u8 = 3;
    fn new() -> Self {
        Self { failures: 0 }
    }
    fn enabled(&self) -> bool {
        self.failures < Self::LIMIT
    }
    fn record(&mut self, ok: bool) {
        if ok {
            self.failures = 0;
        } else {
            self.failures = self.failures.saturating_add(1);
        }
    }
}

const BASE: u8 = 0xda;
const EXTRA: u8 = 0xdb;
type Page = [u8; 60];

fn read_page(d: &HidDevice, id: u8) -> Result<Page, String> {
    let mut b = [0; 61];
    b[0] = id;
    let n = d.get_feature_report(&mut b).map_err(|e| e.to_string())?;
    if n != 61 || b[0] != id || b[1] != 1 {
        return Err("Incomplete receiver slot report".into());
    }
    Ok(b[1..].try_into().unwrap())
}

fn revision(b: &Page) -> u32 {
    u32::from_le_bytes(b[6..10].try_into().unwrap())
}

fn decode_slot(a: &Page, b: &Page) -> Option<Settings> {
    if a[0] != 1
        || a[1] >= 3
        || a[2] >= 8
        || a[2] & (1 << a[1]) == 0
        || a[..3] != b[..3]
        || revision(a) != revision(b)
    {
        return None;
    }
    let mut p = Settings::decode(a[10..42].try_into().ok()?)?;
    p.extra = Extra::decode(b[10..48].try_into().ok()?)?;
    p.problem().is_none().then_some(p)
}

fn pages(p: Settings, slot: u8, rev: u32) -> [[u8; 61]; 2] {
    let mut a = [0; 61];
    a[..3].copy_from_slice(&[BASE, 1, slot]);
    a[7..11].copy_from_slice(&rev.to_le_bytes());
    let mut b = a;
    b[0] = EXTRA;
    a[11..43].copy_from_slice(&p.packet());
    b[11..49].copy_from_slice(&p.extra.packet());
    // Distinguish interleaved writes from two editors on the same revision.
    let mut check = crc32fast::Hasher::new();
    check.update(&a[11..43]);
    check.update(&b[11..49]);
    let token = check.finalize().to_le_bytes();
    a[3..7].copy_from_slice(&token);
    b[3..7].copy_from_slice(&token);
    [a, b]
}

fn slot_pages(
    p: Settings,
    slot: u8,
    rev: u32,
    name: Option<&str>,
) -> Result<[[u8; 61]; 2], String> {
    if slot >= 3 {
        return Err("Choose receiver slot 1, 2 or 3.".into());
    }
    let mut pair = pages(p, slot, rev);
    if let Some(name) = name {
        if !bank::valid(name) {
            return Err("Use a shorter, single-line profile name.".into());
        }
        pair[0][43] = 1;
        pair[0][44..44 + name.len()].copy_from_slice(name.as_bytes());
        let mut token = crc32fast::Hasher::new();
        for page in &pair {
            token.update(&page[11..]);
        }
        let token = token.finalize().to_le_bytes();
        for page in &mut pair {
            page[3..7].copy_from_slice(&token);
        }
    }
    Ok(pair)
}

fn write_slot(
    d: &HidDevice,
    p: Settings,
    slot: u8,
    rev: u32,
    name: Option<&str>,
) -> Result<(), String> {
    let pair = slot_pages(p, slot, rev, name)?;
    for page in pair {
        d.send_feature_report(&page).map_err(|e| e.to_string())?;
    }
    let a = read_page(d, BASE)?;
    if a[1] != slot
        || revision(&a) != rev.wrapping_add(1)
        || decode_slot(&a, &read_page(d, EXTRA)?) != Some(p)
    {
        return Err("Slot changed or write rejected. Check the active slot and try again.".into());
    }
    if let Some(name) = name {
        let report = read_page(d, bank::REPORT)?;
        if report[..3] != a[..3]
            || revision(&report) != revision(&a)
            || bank::names(&report)?[slot as usize] != name
        {
            return Err("Check the slot name. The receiver changed during verification.".into());
        }
    }
    Ok(())
}

fn manage(d: &HidDevice, s: &Snapshot, c: bank::Change) -> Result<(), String> {
    let (b, active, occupied, names) = c.prepare(s)?;
    d.send_feature_report(&b).map_err(|e| e.to_string())?;
    let reply = read_page(d, bank::REPORT)?;
    if revision(&reply) != s.revision.wrapping_add(1)
        || reply[1] != active
        || reply[2] != occupied
        || bank::names(&reply)? != names
    {
        return Err("Couldn’t verify this change. Check the receiver slots.".into());
    }
    Ok(())
}

fn current(d: &HidDevice) -> Result<Settings, String> {
    Settings::decode(read(d, 0xd3)?).ok_or("Incompatible settings".into())
}
fn write(d: &HidDevice, p: Settings) -> Result<(), String> {
    let mut b = [0u8; 33];
    b[0] = 0xd3;
    b[1..].copy_from_slice(&p.packet());
    d.send_feature_report(&b).map_err(|e| e.to_string())?;
    if current(d)? != p {
        return Err("Receiver rejected this profile".into());
    }
    Ok(())
}
// Every bridge uses the same USB serial. DS4 feature 12 carries the board's
// unique Bluetooth address, including on Linux where HID_UNIQ is replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receiver(pub [u8; 6]);
impl Receiver {
    pub fn label(self) -> String {
        self.0.iter().rev().map(|b| format!("{b:02X}")).collect()
    }
}

// Use the existing idle discovery cadence. Also recheck immediately before
// taking any action on a board that was selected automatically.
const DISCOVERY: Duration = Duration::from_millis(500);
enum Route {
    Automatic(Option<Receiver>),
    Choose,
    Selected(Receiver),
}
impl Route {
    fn unambiguous(&mut self, found: usize) -> bool {
        if matches!(self, Self::Selected(_)) {
            return true;
        }
        if found > 1 {
            *self = Self::Choose;
        }
        found == 1 && matches!(self, Self::Automatic(_))
    }
    fn pick(&mut self, ids: &[Receiver], failed: bool) -> Option<usize> {
        // One board can be temporarily unreadable during enumeration. A
        // successful retry is still unambiguous if no other board was seen.
        if failed && !ids.is_empty() && !matches!(self, Self::Selected(_)) {
            *self = Self::Choose;
        }
        if !self.unambiguous(ids.len()) {
            return None;
        }
        match *self {
            Self::Selected(id) | Self::Automatic(Some(id)) => ids.iter().position(|v| *v == id),
            Self::Automatic(None) => {
                *self = Self::Automatic(Some(ids[0]));
                Some(0)
            }
            Self::Choose => None,
        }
    }
}
fn bridges(api: &HidApi) -> impl Iterator<Item = &hidapi::DeviceInfo> {
    api.device_list().filter(|d| {
        d.vendor_id() == 0x54c
            && d.product_id() == 0x9cc
            && d.product_string() == Some("S3 DualShock 3 Bridge")
            // hid-playstation can replace Linux HID_UNIQ with the
            // adapter address. Match the USB manufacturer in that case.
            && (d.serial_number() == Some("DS3-BR-01")
                || (cfg!(target_os="linux") && d.manufacturer_string()==Some("S3 Lab")))
    })
}
fn identify(api: &HidApi, info: &hidapi::DeviceInfo) -> Result<(Receiver, HidDevice), String> {
    let d = info.open_device(api).map_err(|e| e.to_string())?;
    let mut b = [0; 61];
    b[0] = 0x12;
    if d.get_feature_report(&mut b).map_err(|e| e.to_string())? < 7
        || b[0] != 0x12
        || b[1..7] == [0; 6]
        || b[1..7] == [255; 6]
    {
        return Err("Cannot identify receiver. Reconnect one board.".into());
    }
    Ok((Receiver(b[1..7].try_into().unwrap()), d))
}
fn open(link: &Link, route: &mut Route) -> Result<Option<HidDevice>, String> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    api.set_open_exclusive(false);
    let mut ids = Vec::new();
    let mut devices = Vec::new();
    let mut failure = None;
    for info in bridges(&api) {
        let (id, d) = match identify(&api, info) {
            Ok(pair) => pair,
            Err(e) => {
                failure = Some(e);
                continue;
            }
        };
        if ids.contains(&id) {
            return Err("Duplicate receiver identity. Connect one board.".into());
        }
        ids.push(id);
        devices.push(d);
    }
    let mut s = link.lock().unwrap();
    s.receivers = ids;
    s.rescan = false;
    s.error.clear();
    if let Some(next) = s.select.take() {
        *route = Route::Selected(next);
    }
    let Some(i) = route.pick(&s.receivers, failure.is_some()) else {
        s.error = match (failure, s.receivers.is_empty()) {
            (Some(e), true) => e,
            (Some(_), false) => {
                "One receiver is unavailable. Choose a board in Profile manager.".into()
            }
            (None, false) => "Choose a receiver in Profile manager.".into(),
            _ => String::new(),
        };
        return Ok(None);
    };
    s.receiver = Some(s.receivers[i]);
    Ok(Some(devices.swap_remove(i)))
}
fn set_delivery(d: &HidDevice, mode: u8) -> Result<(), String> {
    let mut packet = [0u8; 33];
    packet[..3].copy_from_slice(&[0xd9, 1, mode]);
    d.send_feature_report(&packet).map_err(|e| e.to_string())?;
    if read(d, 0xd4)?[29] != mode {
        return Err("Receiver did not confirm the change".into());
    }
    Ok(())
}
fn session(link: &Link, d: HidDevice, route: &mut Route) -> Result<(), String> {
    let mut discovery = Instant::now();
    let mut names = bank::Names::default();
    let mut active = current(&d)?;
    let mut last_revision = None;
    // D9 GET previously returned zero padding. Probe once per connection.
    let turbo_caps = read(&d, 0xd9).map_or(0, |b| b[2]);
    let mut check = Instant::now();
    let mut diag_tracker = diag::Tracker::default();
    let mut d7_probe = FeatureProbe::new();
    let mut d0_probe = FeatureProbe::new();
    let mut d1_probe = FeatureProbe::new();
    // Force an immediate first read once the controller goes live.
    let mut last_d7: Option<Instant> = None;
    let mut last_stats: Option<Instant> = None;
    // Keep the indicator responsive even when the Studio window is minimized.
    #[cfg(target_os = "macos")]
    let mut overlay = crate::overlay::Indicator::default();
    let mut result = None;
    loop {
        let mut data = read(&d, 0xd4)?;
        let (change, delivery, request, name, diag_detail) = {
            let mut s = link.lock().unwrap();
            if (s.rescan || s.select.is_some()) && !s.applying && s.delivery_request.is_none() {
                return Ok(());
            }
            (
                s.change.take().map(|c| (s.clone(), c)),
                s.delivery_request.take(),
                s.request.take(),
                std::mem::take(&mut s.apply_name),
                s.diag_detail,
            )
        };
        let writing = change.is_some() || delivery.is_some() || request.is_some();
        if matches!(route, Route::Automatic(_))
            && (writing || (result.is_none() && discovery.elapsed() >= DISCOVERY))
        {
            let api = HidApi::new().map_err(|e| e.to_string())?;
            if !route.unambiguous(bridges(&api).count()) {
                return Ok(());
            }
            discovery = Instant::now();
        }
        if let Some((state, c)) = change {
            result = Some(if data[1] == 1 {
                manage(&d, &state, c)
            } else {
                Err("Controller disconnected".into())
            });
        }
        if let Some(mode) = delivery {
            let result = if data[1] == 1 && matches!(data[29], 1 | 2) && matches!(mode, 1 | 2) {
                set_delivery(&d, mode)
            } else {
                Err("Reconnect the controller and check the receiver firmware.".into())
            };
            data = read(&d, 0xd4)?;
            link.lock().unwrap().delivery_result = result.err().unwrap_or_default();
        }
        if let Some((p, slot, rev)) = request {
            result = Some(if !compatible(&p, &data, turbo_caps) {
                Err("Update receiver firmware to use these settings.".into())
            } else if data[1] == 1 {
                if turbo_caps & 4 != 0 {
                    write_slot(
                        &d,
                        p,
                        slot,
                        rev,
                        (turbo_caps & 8 != 0).then_some(name.as_str()),
                    )
                } else {
                    write(&d, p)
                }
            } else {
                Err("Controller disconnected".into())
            });
            if turbo_caps & 4 == 0 {
                active = current(&d)?;
            }
        } else if turbo_caps & 4 == 0 && check.elapsed() >= Duration::from_secs(1) {
            active = current(&d)?;
            check = Instant::now();
        }
        let mut info = [0; 60];
        if turbo_caps & 4 != 0 {
            info = read_page(&d, BASE)?;
            if last_revision != Some(revision(&info)) {
                let extra = read_page(&d, EXTRA)?;
                // PS + Left/Right between reads. Never display a mixed profile.
                if revision(&info) != revision(&extra) {
                    continue;
                }
                active = decode_slot(&info, &extra).ok_or("Unsupported receiver slot format")?;
                if turbo_caps & 8 != 0 {
                    let labels = read_page(&d, bank::REPORT)?;
                    if revision(&labels) != revision(&info) {
                        continue;
                    }
                    if labels[..3] != info[..3] {
                        return Err("Inconsistent receiver bank.".into());
                    }
                    names = bank::names(&labels)?;
                }
                last_revision = Some(revision(&info));
                data = read(&d, 0xd4)?;
            }
        }
        let now = Instant::now();
        let live = data[1] == 1;
        if !live {
            diag_tracker.reset();
            last_d7 = None;
            last_stats = None;
        } else if !writing {
            // Never read diagnostic reports on ticks that write settings, and
            // match firmware cadences (D7 holds 3 samples ~67.5 ms; D0/D1 refresh
            // every 250 ms) to keep USB load minimal and RF load zero.
            let d7_period = Duration::from_millis(if diag_detail { 66 } else { 250 });
            let stat_period = Duration::from_millis(if diag_detail { 250 } else { 500 });
            if d7_probe.enabled()
                && last_d7.is_none_or(|t| now.saturating_duration_since(t) >= d7_period)
            {
                let got = read_feature(&d, diag::REPORT_D7, 60);
                d7_probe.record(got.is_some());
                if let Some(raw) = got {
                    diag_tracker.ingest_d7(&diag::decode_d7(&raw), now);
                }
                last_d7 = Some(now);
            }
            if (d0_probe.enabled() || d1_probe.enabled())
                && last_stats.is_none_or(|t| now.saturating_duration_since(t) >= stat_period)
            {
                let d0 = if d0_probe.enabled() {
                    let got = read_feature(&d, diag::REPORT_D0, 60);
                    d0_probe.record(got.is_some());
                    got.map(|raw| diag::decode_d0(&raw))
                } else {
                    None
                };
                let d1 = if d1_probe.enabled() {
                    let got = read_feature(&d, diag::REPORT_D1, 12);
                    d1_probe.record(got.is_some());
                    got.map(|raw| diag::decode_d1(raw[..12].try_into().unwrap()))
                } else {
                    None
                };
                diag_tracker.ingest_counters(d0, d1, now);
                last_stats = Some(now);
            }
            if !d7_probe.enabled() {
                let mapped = u32::from_le_bytes(data[25..29].try_into().unwrap());
                diag_tracker.ingest_d4_mapped(mapped, now);
            }
        }
        let diag_snapshot = diag_tracker.snapshot(live, now);
        {
            let mut s = link.lock().unwrap();
            if let Some(result) = result.take() {
                s.applying = false;
                s.message = result
                    .err()
                    .unwrap_or_else(|| "Applied and verified".into());
            }
            if s.names != names {
                s.names.clone_from(&names);
            }
            s.slot = info[1];
            s.occupied = info[2];
            s.shifted = info[3] != 0;
            s.latched = u16::from_le_bytes([info[4], info[5]]);
            s.revision = revision(&info);
            s.active = Some(active);
            s.turbo_caps = turbo_caps;
            s.data = data;
            s.diag = diag_snapshot;
            #[cfg(target_os = "macos")]
            overlay.update(&s, now);
            s.error.clear();
        }
        // One status snapshot per wireless report, independent of UI rendering.
        std::thread::sleep(Duration::from_millis(22));
    }
}
pub fn monitor() -> Link {
    let shared = Link::default();
    let link = shared.clone();
    std::thread::spawn(move || {
        let mut route = Route::Automatic(None);
        loop {
            let error = match open(&link, &mut route) {
                Ok(Some(d)) => session(&link, d, &mut route).err(),
                Ok(None) => {
                    std::thread::sleep(DISCOVERY);
                    continue;
                }
                Err(e) => Some(e),
            };
            {
                let mut s = link.lock().unwrap();
                *s = Snapshot {
                    session: s.session.wrapping_add(1),
                    select: s.select,
                    diag_detail: s.diag_detail,
                    error: error.unwrap_or_default(),
                    ..Default::default()
                };
            }
            // Idle discovery at 2 Hz avoids repeated USB enumeration per frame.
            std::thread::sleep(DISCOVERY);
        }
    });
    shared
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slots_are_atomic_and_legacy_receivers_reject_extended_edits() {
        let mut p = Settings::default();
        p.extra.notify = true;
        p.extra.toggles = 0x401;
        p.extra.center[2] = 125;
        let [a, b] = pages(p, 2, 1234);
        assert_eq!([a[0], b[0]], [BASE, EXTRA]);
        assert_eq!(a[1..11], b[1..11]);
        let mut base: Page = a[1..].try_into().unwrap();
        let mut extra: Page = b[1..].try_into().unwrap();
        base[2] = 5;
        extra[2] = 5;
        assert_eq!(revision(&base), 1234);
        assert_eq!(decode_slot(&base, &extra), Some(p));
        extra[6] ^= 1;
        assert_eq!(decode_slot(&base, &extra), None);
        extra[6] ^= 1;
        extra[1] = 0;
        assert_eq!(decode_slot(&base, &extra), None);
        extra[1] = 2;
        extra[47] = 2;
        assert_eq!(decode_slot(&base, &extra), None);
        assert!(!compatible(&p, &[0; 32], 3));
        assert!(compatible(&p, &[0; 32], 7));
        p.extra.shift = 10;
        assert!(!compatible(&p, &[0; 32], 7));
    }
    #[test]
    fn label_is_bound_to_the_transaction() {
        let p = Settings::default();
        let a = slot_pages(p, 1, 7, Some("Racing")).unwrap();
        let b = slot_pages(p, 1, 7, Some("Shooter")).unwrap();
        assert_eq!(&a[0][43..50], b"\x01Racing");
        assert_eq!(a[0][1..11], a[1][1..11]);
        assert_ne!(a[0][3..7], b[1][3..7]);
        assert_eq!(slot_pages(p, 1, 7, None).unwrap(), pages(p, 1, 7));
    }
    #[test]
    fn live_shortcut_state_is_separate_from_saved_rate() {
        let mut s = Snapshot {
            active: Some(Settings {
                turbo_hz: 5,
                ..Default::default()
            }),
            ..Default::default()
        };
        s.data[1] = 1;
        s.data[31] = 1;
        assert_eq!(s.turbo_state(), None); // v0.2.1
        s.data[31] = 7;
        assert_eq!(s.turbo_state(), Some((5, true)));
        s.data[31] = 3;
        assert_eq!(s.turbo_state(), Some((5, false)));
        s.data[1] = 0;
        assert_eq!(s.turbo_state(), None);
        s.data[1] = 1;
        s.active = Some(Settings::default());
        assert_eq!(s.turbo_state(), None);
    }
    #[test]
    fn live_rate_can_differ_from_profile() {
        let mut s = Snapshot {
            active: Some(Settings {
                turbo_hz: 8,
                ..Default::default()
            }),
            ..Default::default()
        };
        s.data[1] = 1;
        s.data[31] = 0x7f;
        assert_eq!(s.turbo_state(), Some((7, true)));
        s.data[31] = 0x6b;
        assert_eq!(s.turbo_state(), Some((6, false)));
        assert_eq!(s.active.unwrap().turbo_hz, 8);
        let mut p = Settings {
            adaptive: 1,
            ..Default::default()
        };
        assert!(compatible(&p, &s.data, s.turbo_caps));
        s.data[31] = 7;
        assert!(!compatible(&p, &s.data, s.turbo_caps));
        p.adaptive = 0;
        p.turbo_hz = 6;
        assert!(!compatible(&p, &s.data, s.turbo_caps));
    }
    #[test]
    fn turbo_requires_receiver_support() {
        let mut data = [0; 32];
        let mut settings = Settings::default();
        assert!(compatible(&settings, &data, 0));
        settings.turbo_hz = 8;
        assert!(!compatible(&settings, &data, 0));
        data[31] = 1;
        assert!(compatible(&settings, &data, 0));
    }
    #[test]
    fn r2_requires_the_receiver_capability() {
        let mut data = [0; 32];
        data[31] = 0x8f;
        let p = Settings {
            turbo_hz: 8,
            turbo_button: TurboButton::R2,
            ..Default::default()
        };
        assert!(!compatible(&p, &data, 0));
        assert!(compatible(&p, &data, 1));
        let varied = Settings {
            vary_timing: true,
            ..p
        };
        assert!(!compatible(&varied, &data, 1));
        assert!(!compatible(&varied, &data, 2));
        assert!(compatible(&varied, &data, 3));
        let r1 = Settings {
            turbo_button: TurboButton::R1,
            ..varied
        };
        assert!(!compatible(&r1, &data, 0));
        assert!(compatible(&r1, &data, 2));
    }
    #[test]
    fn feature_probe_backs_off_after_repeated_failures() {
        let mut p = FeatureProbe::new();
        assert!(p.enabled());
        p.record(false);
        p.record(false);
        assert!(p.enabled());
        p.record(true);
        assert!(p.enabled());
        for _ in 0..FeatureProbe::LIMIT {
            p.record(false);
        }
        assert!(!p.enabled());
    }
    #[test]
    fn usb_presence_alone_does_not_mean_connected() {
        let mut s = Snapshot {
            active: Some(Settings::default()),
            ..Snapshot::default()
        };
        assert!(!s.live());
        s.data[1] = 1;
        s.data[2] = 3;
        assert!(s.live());
        assert_eq!(s.battery(), "~50%");
        s.data[2] = 0xff;
        assert_eq!(s.battery(), "Unknown");
        s.active = None;
        assert!(!s.live());
    }
}

#[test]
fn receiver_selection_never_falls_through_to_another_player() {
    let a = Receiver([1; 6]);
    let b = Receiver([2; 6]);
    let mut retry = Route::Automatic(None);
    assert_eq!(retry.pick(&[], true), None);
    assert_eq!(retry.pick(&[a], false), Some(0));
    let mut auto = Route::Automatic(None);
    assert_eq!(auto.pick(&[b], false), Some(0));
    assert!(!auto.unambiguous(2));
    assert_eq!(auto.pick(&[b, a], false), None);
    assert_eq!(auto.pick(&[a], false), None);
    let mut explicit = Route::Selected(b);
    assert!(explicit.unambiguous(2));
    assert_eq!(explicit.pick(&[a, b], false), Some(1));
    assert_eq!(explicit.pick(&[a], false), None);
    assert_eq!(explicit.pick(&[b], true), Some(0));
    assert_eq!(Route::Automatic(None).pick(&[a], true), None);
    assert_eq!(Route::Automatic(None).pick(&[a, b], false), None);
}
