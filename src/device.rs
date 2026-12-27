use crate::model::Settings;
use hidapi::{HidApi, HidDevice};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub active: Option<Settings>,
    pub data: [u8; 32],
    pub error: String,
    pub applying: bool,
    pub message: String,
    pub request: Option<Settings>,
}
impl Snapshot {
    pub fn live(&self) -> bool {
        self.active.is_some() && self.data[1] == 1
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
fn session(link: &Link) -> Result<(), String> {
    let Some(d) = open()? else { return Ok(()) };
    let mut active = current(&d)?;
    let mut check = Instant::now();
    loop {
        let data = read(&d, 0xd4)?;
        let request = link.lock().unwrap().request.take();
        if let Some(p) = request {
            let result = if data[1] == 1 {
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
            s.data = data;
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
