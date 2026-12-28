//! Setup runs only on explicit actions. Discovery never opens a serial port.
mod board;
mod pad;
mod panel;
mod recovery;
mod release;
use anyhow::{ensure, Context, Result};
use directories::ProjectDirs;
pub use panel::Setup;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

type Address = [u8; 6];
#[derive(Clone, PartialEq)]
struct Target {
    port: String,
    serial: Address,
    peer: Address,
    host: Address,
}
fn hex<const N: usize>(a: [u8; N]) -> String {
    a.iter().map(|b| format!("{b:02x}")).collect()
}
fn scan() -> Result<Target> {
    let (port, _, serial) = board::find()?;
    let (peer, host) = pad::identity(&pad::open()?)?;
    Ok(Target {
        port,
        serial,
        peer,
        host,
    })
}
fn folder() -> Result<PathBuf> {
    Ok(ProjectDirs::from("org", "S3Bridge", "S3 Studio")
        .context("No app data directory.")?
        .data_local_dir()
        .join("Backups"))
}
fn save_host(dir: &Path, t: &Target, receiver: Address) -> Result<()> {
    if t.host == receiver {
        return Ok(());
    }
    // One immutable backup per pad and original host, with a six-byte
    // payload compatible with tools/pair.py restore in the firmware project.
    let path = dir.join(format!("{}-{}.host", hex(t.peer), hex(t.host)));
    if !path.exists() {
        let mut f = tempfile::NamedTempFile::new_in(dir)?;
        f.write_all(&t.host)?;
        f.as_file().sync_all()?;
        f.persist_noclobber(&path)?;
    }
    ensure!(
        std::fs::read(&path)? == t.host,
        "Saved host backup differs. Preserve your backups and check the folder."
    );
    Ok(())
}
fn install(images: &board::Images, target: &Target, progress: impl Fn(&str)) -> Result<PathBuf> {
    ensure!(
        scan()? == *target,
        "Setup devices changed. Check both cables and scan again."
    );
    let d = pad::open()?;
    let original = (target.peer, target.host);
    ensure!(
        pad::identity(&d)? == original,
        "Controller changed. Scan again."
    );
    let binding = pad::binding(&d, target.peer)?;
    let dir = folder()?.join(hex(target.serial));
    std::fs::create_dir_all(&dir)?;
    progress("Checking the selected ESP32-S3…");
    let host = board::install(images, target, &dir, &binding, &progress)?;
    progress("Pairing the controller and reading the address back…");
    save_host(&dir, target, host)?;
    pad::pair(&d, original, host)?;
    Ok(dir)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_never_replaces_a_previous_host() {
        let tmp = tempfile::tempdir().unwrap();
        let mut t = Target {
            port: "port".into(),
            serial: [1; 6],
            peer: [2; 6],
            host: [3; 6],
        };
        let receiver = [4; 6];
        save_host(tmp.path(), &t, receiver).unwrap();
        save_host(tmp.path(), &t, receiver).unwrap();
        t.host = receiver;
        save_host(tmp.path(), &t, receiver).unwrap();
        assert_eq!(tmp.path().read_dir().unwrap().count(), 1);
        let first = tmp.path().join("020202020202-030303030303.host");
        t.host = [5; 6];
        save_host(tmp.path(), &t, receiver).unwrap();
        assert_eq!(std::fs::read(first).unwrap(), [3; 6]);
        let path = tmp.path().join("020202020202-050505050505.host");
        std::fs::write(&path, [0; 6]).unwrap();
        assert!(save_host(tmp.path(), &t, receiver).is_err());
    }
}
