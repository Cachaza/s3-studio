use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;

pub const BUTTONS: [&str; 17] = [
    "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "Select", "Start", "L3", "R3",
    "Up", "Right", "Down", "Left", "Disabled",
];
pub const TURBO_RATES: std::ops::RangeInclusive<u8> = 0..=10;
pub const CURVES: [&str; 3] = ["Linear", "Precision", "Quick"];

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TurboButton {
    #[default]
    R1,
    R2,
}
impl TurboButton {
    pub fn label(self) -> &'static str {
        match self {
            Self::R1 => "R1",
            Self::R2 => "R2",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    #[serde(default)]
    pub extra: Extra,
    pub dead: [u8; 2],
    pub anti: [u8; 2],
    pub curve: [u8; 2],
    pub hair: [u8; 2],
    pub aim: u8,
    pub gain: u8,
    pub invert: bool,
    pub strong: u8,
    pub weak: bool,
    pub map: [u8; 16],
    // Keep the original JSON key so existing profiles retain their rate.
    #[serde(default, rename = "r1_hz")]
    pub turbo_hz: u8,
    #[serde(default)]
    pub turbo_button: TurboButton,
    #[serde(default)]
    pub vary_timing: bool,
    #[serde(default)]
    pub burst: u8,
    #[serde(default)]
    pub adaptive: u8,
    #[serde(default)]
    pub stabilization: [u8; 2],
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            extra: Extra::default(),
            dead: [0; 2],
            anti: [0; 2],
            curve: [0; 2],
            hair: [0; 2],
            aim: 0,
            gain: 100,
            invert: false,
            strong: 100,
            weak: true,
            turbo_hz: 0,
            turbo_button: TurboButton::R1,
            vary_timing: false,
            burst: 0,
            adaptive: 0,
            stabilization: [0; 2],
            map: std::array::from_fn(|i| i as u8),
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Extra {
    pub toggles: u16,
    pub shift: u8,
    pub layer: [u8; 16],
    pub stage: [u8; 2],
    pub action: [u8; 2],
    pub reset: [u8; 2],
    pub center: [u8; 4],
    pub low: [u8; 4],
    pub high: [u8; 4],
    pub notify: bool,
}
impl Default for Extra {
    fn default() -> Self {
        Self {
            toggles: 0,
            shift: 16,
            layer: std::array::from_fn(|i| i as u8),
            stage: [0; 2],
            action: [0; 2],
            reset: [0; 2],
            center: [128; 4],
            low: [0; 4],
            high: [255; 4],
            notify: false,
        }
    }
}
impl Extra {
    pub fn packet(&self) -> [u8; 38] {
        let mut b = [0; 38];
        b[..2].copy_from_slice(&self.toggles.to_le_bytes());
        b[2] = self.shift;
        b[3..19].copy_from_slice(&self.layer);
        b[19..21].copy_from_slice(&self.stage);
        b[21..23].copy_from_slice(&self.action);
        b[23..25].copy_from_slice(&self.reset);
        b[25..29].copy_from_slice(&self.center);
        b[29..33].copy_from_slice(&self.low);
        b[33..37].copy_from_slice(&self.high);
        b[37] = self.notify.into();
        b
    }
    pub fn decode(b: &[u8; 38]) -> Option<Self> {
        if b[37] > 1 {
            return None;
        }
        Some(Self {
            toggles: u16::from_le_bytes([b[0], b[1]]),
            shift: b[2],
            layer: b[3..19].try_into().ok()?,
            stage: b[19..21].try_into().ok()?,
            action: b[21..23].try_into().ok()?,
            reset: b[23..25].try_into().ok()?,
            center: b[25..29].try_into().ok()?,
            low: b[29..33].try_into().ok()?,
            high: b[33..37].try_into().ok()?,
            notify: b[37] != 0,
        })
    }
}

impl Settings {
    pub fn problem(&self) -> Option<&'static str> {
        let e = &self.extra;
        let allowed = if self.turbo_hz > 0 && self.turbo_button == TurboButton::R1 {
            0x0f1f_u16
        } else {
            0x0f3f
        };
        if e.toggles & !allowed != 0 {
            return Some("Remove Turbo or unavailable buttons from toggles.");
        }
        if e.shift != 16 && (e.shift >= 12 || ((allowed & !e.toggles) & (1 << e.shift)) == 0) {
            return Some("Choose a free button for Shift.");
        }
        if e.layer.iter().any(|&v| v > 16) {
            return Some("Choose a valid Shift destination.");
        }
        for i in 0..2 {
            if e.stage[i] > 100
                || e.action[i] >= 16
                || (e.stage[i] != 0 && e.stage[i] <= self.hair[i])
            {
                return Some("Set the second stage above the first threshold.");
            }
            if e.reset[i] > 100 || (e.reset[i] != 0 && self.hair[i] == 0) {
                return Some("Set a hair trigger threshold before enabling reset.");
            }
        }
        if self.turbo_hz != 0
            && self.turbo_button == TurboButton::R2
            && (e.reset[1] != 0 || e.stage[1] != 0)
        {
            return Some("Turn off R2 stages and reset before using R2 Turbo.");
        }
        if (0..4).any(|i| e.low[i] >= e.center[i] || e.center[i] >= e.high[i]) {
            return Some("Recalibrate the sticks or reset calibration.");
        }
        None
    }
    pub fn packet(&self) -> [u8; 32] {
        let mut b = [0; 32];
        b[..14].copy_from_slice(&[
            1,
            self.dead[0],
            self.dead[1],
            self.anti[0],
            self.anti[1],
            self.curve[0],
            self.curve[1],
            self.hair[0],
            self.hair[1],
            self.aim,
            self.gain,
            self.invert as u8,
            self.strong,
            self.weak as u8,
        ]);
        b[14..30].copy_from_slice(&self.map);
        b[30] = self.turbo_hz
            | (u8::from(self.vary_timing) << 6)
            | if self.turbo_button == TurboButton::R2 {
                0x80
            } else {
                0
            };
        // Reject out-of-range values from imported profiles before packing.
        if !TURBO_RATES.contains(&self.turbo_hz)
            || self.burst > 2
            || self.adaptive > 2
            || self.stabilization.iter().any(|&v| v > 3)
        {
            b[0] = 0;
        }
        b[31] = self.burst
            | (self.adaptive << 2)
            | (self.stabilization[0] << 4)
            | (self.stabilization[1] << 6);
        b
    }
    pub fn decode(b: [u8; 32]) -> Option<Self> {
        if b[0] != 1
            || b[1..3].iter().any(|&v| v >= 100)
            || b[3..5].iter().chain(&b[7..9]).any(|&v| v > 100)
            || b[5] > 2
            || b[6] > 2
            || b[9] > 2
            || b[10] > 200
            || b[11] > 1
            || b[12] > 100
            || b[13] > 1
            || b[14..30].iter().any(|&v| v > 16)
            || !TURBO_RATES.contains(&(b[30] & 0x3f))
            || b[31] & 3 == 3
            || b[31] & 12 == 12
            || (b[30] & 0x3f == 0 && (b[31] & 3 != 0 || b[30] & 0x40 != 0))
        {
            return None;
        }
        Some(Self {
            extra: Extra::default(),
            dead: [b[1], b[2]],
            anti: [b[3], b[4]],
            curve: [b[5], b[6]],
            hair: [b[7], b[8]],
            aim: b[9],
            gain: b[10],
            invert: b[11] != 0,
            strong: b[12],
            weak: b[13] != 0,
            turbo_hz: b[30] & 0x3f,
            turbo_button: if b[30] & 0x80 != 0 {
                TurboButton::R2
            } else {
                TurboButton::R1
            },
            vary_timing: b[30] & 0x40 != 0,
            burst: b[31] & 3,
            adaptive: (b[31] >> 2) & 3,
            stabilization: [(b[31] >> 4) & 3, b[31] >> 6],
            map: b[14..30].try_into().ok()?,
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub name: String,
    pub settings: Settings,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Library {
    pub profiles: Vec<Profile>,
    pub index: usize,
}
impl Default for Library {
    fn default() -> Self {
        // Editable starting points. Only Standard is active on a new receiver.
        Self {
            index: 0,
            profiles: vec![
                Profile {
                    name: "Standard".into(),
                    settings: Settings::default(),
                },
                Profile {
                    name: "Shooter".into(),
                    settings: Settings {
                        dead: [8, 5],
                        curve: [0, 1],
                        hair: [12, 12],
                        aim: 1,
                        gain: 45,
                        strong: 40,
                        weak: false,
                        ..Settings::default()
                    },
                },
                Profile {
                    name: "Racing".into(),
                    settings: Settings {
                        dead: [6, 6],
                        curve: [1, 0],
                        strong: 75,
                        ..Settings::default()
                    },
                },
            ],
        }
    }
}
impl Library {
    pub fn path() -> Result<PathBuf, String> {
        ProjectDirs::from("org", "S3Bridge", "S3 Studio")
            .map(|p| p.config_dir().join("profiles-v3.json"))
            .ok_or("Cannot find profile directory".into())
    }
    pub fn load() -> Result<Self, String> {
        Self::load_from(&Self::path()?)
    }
    fn load_from(path: &std::path::Path) -> Result<Self, String> {
        // Keep v0.2 Studio from stripping extended fields when it saves.
        let data = match std::fs::read(path).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                std::fs::read(path.with_file_name("profiles.json"))
            } else {
                Err(e)
            }
        }) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let lib: Self = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        if lib.index >= lib.profiles.len()
            || lib.profiles.iter().any(|p| {
                p.name.trim().is_empty() || Settings::decode(p.settings.packet()).is_none()
            })
        {
            return Err("Invalid profile library".into());
        }
        Ok(lib)
    }
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path()?;
        let dir = path.parent().unwrap();
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        tmp.write_all(&serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        tmp.persist(path).map_err(|e| e.to_string())?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_library_is_a_fallback_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profiles-v3.json");
        let old = dir.path().join("profiles.json");
        let mut lib = Library::default();
        std::fs::write(&old, serde_json::to_vec(&lib).unwrap()).unwrap();
        assert_eq!(Library::load_from(&path).unwrap(), lib);
        lib.profiles[0].settings.extra.notify = true;
        std::fs::write(&path, serde_json::to_vec(&lib).unwrap()).unwrap();
        assert_eq!(Library::load_from(&path).unwrap(), lib);
        std::fs::write(&path, b"{").unwrap();
        assert!(Library::load_from(&path).is_err());
    }
    #[test]
    fn r1_repeat_round_trip_and_legacy_settings() {
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        for key in [
            "extra",
            "r1_hz",
            "turbo_button",
            "vary_timing",
            "burst",
            "adaptive",
            "stabilization",
        ] {
            old.as_object_mut().unwrap().remove(key);
        }
        let mut p: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(p.turbo_hz, 0);
        for hz in TURBO_RATES {
            p.turbo_hz = hz;
            assert_eq!(p.packet()[30..], [hz, 0]);
            assert_eq!(Settings::decode(p.packet()), Some(p));
            assert_eq!(
                serde_json::from_str::<Settings>(&serde_json::to_string(&p).unwrap()).unwrap(),
                p
            );
        }
        let mut b = p.packet();
        b[30] = 11;
        assert!(Settings::decode(b).is_none());
        b[30] = 0;
        b[31] = 1;
        assert!(Settings::decode(b).is_none());
    }
    #[test]
    fn timing_and_trigger_flags_round_trip_only_with_valid_rates() {
        let mut b = Settings::default().packet();
        for flags in 0..=255 {
            b[30] = flags;
            let rate = flags & 0x3f;
            let decoded = Settings::decode(b);
            assert_eq!(
                decoded.is_some(),
                rate <= 10 && (rate != 0 || flags & 0x40 == 0)
            );
            if let Some(p) = decoded {
                assert_eq!(p.vary_timing, flags & 0x40 != 0);
                assert_eq!(p.packet(), b);
                assert_eq!(
                    serde_json::from_str::<Settings>(&serde_json::to_string(&p).unwrap()).unwrap(),
                    p
                );
            }
        }
    }
    #[test]
    fn options_round_trip_and_reject_invalid_imports() {
        let mut b = Settings::default().packet();
        b[30] = 8;
        for v in 0..=255 {
            b[31] = v;
            let decoded = Settings::decode(b);
            assert_eq!(decoded.is_some(), v & 3 != 3 && v & 12 != 12);
            if let Some(p) = decoded {
                assert_eq!(p.packet(), b);
            }
        }
        let invalid = Settings {
            stabilization: [4, 0],
            ..Default::default()
        };
        assert!(Settings::decode(invalid.packet()).is_none());
    }
    #[test]
    fn r2_roundtrip_and_existing_r1_profile() {
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        old.as_object_mut().unwrap().remove("turbo_button");
        old["r1_hz"] = 8.into();
        let mut p: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(p.turbo_button, TurboButton::R1);
        assert_eq!(p.packet()[30], 8);
        p.turbo_button = TurboButton::R2;
        for hz in TURBO_RATES {
            p.turbo_hz = hz;
            assert_eq!(p.packet()[30], 0x80 | hz);
            assert_eq!(Settings::decode(p.packet()), Some(p));
        }
        p.turbo_hz = 0x88;
        assert!(Settings::decode(p.packet()).is_none());
    }
    #[test]
    fn presets() {
        for p in Library::default().profiles {
            assert_eq!(p.settings.turbo_hz, 0);
            assert_eq!(Settings::decode(p.settings.packet()), Some(p.settings));
        }
        let mut b = Settings::default().packet();
        assert_eq!(&b[..14], &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 100, 0, 100, 1]);
        b[15] = 17;
        assert!(Settings::decode(b).is_none());
    }
}
