//! Share a single draft, never the library, pairing records or USB identity.
use crate::model::{Library, Profile, Settings};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

// A full pretty-printed preset is under 2 KiB. Leave room for formatting
// and names while bounding reads from a dropped file to a small text document.
pub const LIMIT: usize = 16 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    s3_profile: u8,
    profile: Profile,
}
fn validate(p: &Profile) -> Result<()> {
    ensure!(
        !p.name.trim().is_empty() && !p.name.chars().any(char::is_control),
        "Give the profile a single-line name."
    );
    ensure!(
        Settings::decode(p.settings.packet()).is_some(),
        "Some settings are outside the receiver’s range."
    );
    if let Some(reason) = p.settings.problem() {
        anyhow::bail!("{reason}");
    }
    Ok(())
}
fn check_size(n: usize) -> Result<()> {
    ensure!(
        n <= LIMIT,
        "Profile uses {n} bytes. Limit is {LIMIT} bytes. Export just one profile."
    );
    Ok(())
}
pub fn encode(profile: &Profile) -> Result<String> {
    validate(profile)?;
    let data = serde_json::to_string_pretty(&File {
        s3_profile: 1,
        profile: profile.clone(),
    })?;
    check_size(data.len())?;
    Ok(data)
}
pub fn decode(data: &str) -> Result<Profile> {
    check_size(data.len())?;
    let file: File = serde_json::from_str(data).context("Use a profile exported by S3 Studio.")?;
    ensure!(
        file.s3_profile == 1,
        "Unknown profile version. Check for a newer Studio."
    );
    // Settings also supports older local libraries. Shared profiles must be
    // complete so unsupported features never silently become defaults.
    ensure!(
        serde_json::to_value(&file)? == serde_json::from_str::<serde_json::Value>(data)?,
        "Unexpected or missing profile fields. Export again with this Studio version."
    );
    validate(&file.profile)?;
    Ok(file.profile)
}
pub fn add(lib: &mut Library, mut profile: Profile) {
    let base = profile.name.trim().to_owned();
    profile.name = base.clone();
    let mut n = 1;
    while lib
        .profiles
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case(&profile.name))
    {
        n += 1;
        profile.name = format!("{base} ({n})");
    }
    lib.index = lib.profiles.len();
    lib.profiles.push(profile);
}
pub fn read(path: &Path) -> Result<String> {
    let f = std::fs::File::open(path)?;
    let metadata = f.metadata()?;
    ensure!(metadata.is_file(), "Drop one JSON file.");
    check_size(metadata.len() as usize)?;
    let mut s = String::new();
    f.take((LIMIT + 1) as u64).read_to_string(&mut s)?;
    check_size(s.len())?;
    Ok(s)
}
fn save_to(dir: &Path, profile: &Profile) -> Result<PathBuf> {
    let data = encode(profile)?;
    // Don't use a shared profile's arbitrary name as a filesystem path.
    let mut f = tempfile::Builder::new()
        .prefix("S3-profile-")
        .suffix(".json")
        .tempfile_in(dir)?;
    f.write_all(data.as_bytes())?;
    let (_, path) = f.keep()?;
    Ok(path)
}
pub fn save(profile: &Profile) -> Result<PathBuf> {
    let dirs = directories::UserDirs::new().context("No home directory. Use Copy JSON.")?;
    let dir = dirs
        .download_dir()
        .filter(|p| p.is_dir())
        .context("No Downloads folder. Use Copy JSON.")?;
    save_to(dir, profile)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_overwrite_no_device_metadata() {
        let mut lib = Library::default();
        lib.profiles[1].settings.extra.notify = true;
        let mut p = lib.profiles[1].clone();
        let data = encode(&p).unwrap();
        assert!(!data.contains("Standard") && !data.contains("receiver"));
        add(&mut lib, decode(&data).unwrap());
        assert_eq!(lib.profiles[3].name, "Shooter (2)");
        assert_eq!(lib.profiles[3].settings, p.settings);
        p.name = "../Test".into();
        let dir = tempfile::tempdir().unwrap();
        let path = save_to(dir.path(), &p).unwrap();
        assert_eq!(path.parent(), Some(dir.path()));
        assert_ne!(path, save_to(dir.path(), &p).unwrap());
        assert_eq!(decode(&read(&path).unwrap()).unwrap(), p);
    }
    #[test]
    fn refuses_invalid_imports() {
        let data = encode(&Library::default().profiles[0]).unwrap();
        for bad in [
            data.replace("\"s3_profile\": 1", "\"s3_profile\": 2"),
            data.replace("\"shift\": 16", "\"shift\": 88"),
            data.replace("\"r1_hz\": 0", "\"r1_hz\": 20"),
            data.replace("notify", "unknown"),
            " ".repeat(LIMIT + 1),
        ] {
            assert!(decode(&bad).is_err());
        }
    }
}
