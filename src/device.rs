use crate::model::{Settings, TurboButton};
use hidapi::{HidApi, HidDevice};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub active: Option<Settings>,
    pub turbo_caps: u8,
    pub data: [u8; 32],
    pub error: String,
    pub applying: bool,
    pub message: String,
    pub request: Option<Settings>,
    pub delivery_request: Option<u8>,
    pub delivery_result: String,
}
pub fn compatible(settings: &Settings, data: &[u8; 32], turbo_caps: u8) -> bool {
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
fn open() -> Result<Option<HidDevice>, String> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    api.set_open_exclusive(false);
    let mut it = api.device_list().filter(|d| {
        d.vendor_id() == 0x54c
            && d.product_id() == 0x9cc
            && d.product_string() == Some("S3 DualShock 3 Bridge")
            // hid-playstation can replace Linux HID_UNIQ with the
            // adapter address. Match the USB manufacturer in that case.
            && (d.serial_number() == Some("DS3-BR-01")
                || (cfg!(target_os="linux") && d.manufacturer_string()==Some("S3 Lab")))
    });
    let Some(info) = it.next() else {
        return Ok(None);
    };
    if it.next().is_some() {
        return Err("Connect one S3 bridge".into());
    }
    info.open_device(&api).map(Some).map_err(|e| e.to_string())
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
fn session(link: &Link) -> Result<(), String> {
    let Some(d) = open()? else { return Ok(()) };
    let mut active = current(&d)?;
    // D9 GET previously returned zero padding. Probe once per connection.
    let turbo_caps = read(&d, 0xd9).map_or(0, |b| b[2]);
    let mut check = Instant::now();
    // Keep the indicator responsive even when the Studio window is minimized.
    #[cfg(target_os = "macos")]
    let mut overlay = crate::overlay::Indicator::default();
    loop {
        let mut data = read(&d, 0xd4)?;
        let delivery = link.lock().unwrap().delivery_request.take();
        if let Some(mode) = delivery {
            let result = if data[1] == 1 && matches!(data[29], 1 | 2) && matches!(mode, 1 | 2) {
                set_delivery(&d, mode)
            } else {
                Err("Reconnect the controller and check the receiver firmware.".into())
            };
            data = read(&d, 0xd4)?;
            link.lock().unwrap().delivery_result = result.err().unwrap_or_default();
        }
        let request = link.lock().unwrap().request.take();
        if let Some(p) = request {
            let result = if !compatible(&p, &data, turbo_caps) {
                Err("Update receiver firmware to use these settings.".into())
            } else if data[1] == 1 {
                write(&d, p)
            } else {
                Err("Controller disconnected".into())
            };
            active = current(&d)?;
            let mut s = link.lock().unwrap();
            s.applying = false;
            s.message = match result {
                Ok(()) => "Applied and verified".into(),
                Err(e) => e,
            };
        } else if check.elapsed() >= Duration::from_secs(1) {
            active = current(&d)?;
            check = Instant::now();
        }
        {
            let mut s = link.lock().unwrap();
            s.active = Some(active);
            s.turbo_caps = turbo_caps;
            s.data = data;
            #[cfg(target_os = "macos")]
            overlay.update(&s, Instant::now());
            s.error.clear();
        }
        // One status snapshot per wireless report, independent of UI rendering.
        std::thread::sleep(Duration::from_millis(22));
    }
}
pub fn monitor() -> Link {
    let shared = Link::default();
    let link = shared.clone();
    std::thread::spawn(move || loop {
        let error = session(&link).err().unwrap_or_default();
        *link.lock().unwrap() = Snapshot {
            error,
            ..Default::default()
        };
        // Idle discovery at 2 Hz avoids repeated USB enumeration per frame.
        std::thread::sleep(Duration::from_millis(500));
    });
    shared
}

#[cfg(test)]
mod tests {
    use super::*;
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
