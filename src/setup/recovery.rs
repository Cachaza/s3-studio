//! Journal only writes the installer has already been authorized to perform.
//! A partial layout alone is never permission to overwrite an unrelated board.
use super::{
    board::{Images, SECTOR},
    Address,
};
use anyhow::{ensure, Context, Result};
use espflash::image_format::Segment;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

#[derive(Serialize, Deserialize)]
struct Pending {
    serial: Address,
    backup: [u8; 32],
    recipe: [u8; 32],
    #[serde(default)]
    version: Option<String>,
}
pub(super) fn filename(sum: &[u8; 32]) -> String {
    let digest: String = sum.iter().map(|b| format!("{b:02x}")).collect();
    format!("board-{digest}.bin")
}
fn recipe(segments: &[Segment<'_>]) -> [u8; 32] {
    let mut sha = Sha256::new();
    for s in segments {
        sha.update(s.addr.to_le_bytes());
        sha.update((s.data.len() as u64).to_le_bytes());
        sha.update(&s.data);
    }
    sha.finalize().into()
}
fn journal(dir: &Path) -> std::path::PathBuf {
    dir.join("installing.json")
}

pub(super) fn prepare<'a>(
    images: &'a Images,
    dir: &Path,
    serial: Address,
    old: &[u8],
    record: &'a [u8; 32],
) -> Result<Vec<Segment<'a>>> {
    let path = journal(dir);
    // A stale journal must not stand in for rollback consent.
    images.check_downgrade(old)?;
    // A successful boot may have changed NVS after a lost startup reply.
    // Re-evaluate complete, digest-checked installations as ordinary updates.
    // Only rely on the previous recipe when the current flash is incomplete.
    let current = images.plan(old, record);
    let pending = path.try_exists()?;
    if current.is_err() && pending {
        let p: Pending = serde_json::from_slice(&fs::read(path)?)?;
        ensure!(
            p.serial == serial,
            "Previous installation belongs to another receiver. Preserve the backup."
        );
        let backup = fs::read(dir.join(filename(&p.backup)))
            .context("Original backup unavailable. Keep all backup files together.")?;
        ensure!(
            backup.len() == old.len() && <[u8; 32]>::from(Sha256::digest(&backup)) == p.backup,
            "Original backup or board size changed. No write made."
        );
        let plan = images.plan(&backup, record)?;
        ensure!(
            recipe(&plan) == p.recipe,
            "Retry with {} and the same wired controller as the interrupted install.",
            p.version
                .as_deref()
                .unwrap_or("the original firmware version")
        );
        for (i, (a, b)) in old.chunks(SECTOR).zip(backup.chunks(SECTOR)).enumerate() {
            let allowed = plan.iter().any(|s| {
                let first = s.addr as usize / SECTOR;
                (first..first + s.data.len().div_ceil(SECTOR)).contains(&i)
            });
            ensure!(a==b || allowed,"Flash changed outside the previous installation at sector {i}. Stopped to protect existing data.");
        }
        Ok(plan)
    } else {
        let plan = current?;
        let backup = Sha256::digest(old).into();
        ensure!(
            fs::read(dir.join(filename(&backup)))? == old,
            "Verified backup required before installation."
        );
        let p = Pending {
            serial,
            backup,
            recipe: recipe(&plan),
            version: super::release::version(&images.app).map(|v| format!("v{v}")),
        };
        let mut f = tempfile::NamedTempFile::new_in(dir)?;
        f.write_all(&serde_json::to_vec(&p)?)?;
        f.as_file().sync_all()?;
        if pending {
            f.persist(path)?;
        } else {
            f.persist_noclobber(path)?;
        }
        #[cfg(unix)]
        fs::File::open(dir)?.sync_all()?;
        Ok(plan)
    }
}
pub(super) fn finish(dir: &Path) -> Result<()> {
    fs::remove_file(journal(dir))?;
    Ok(())
}

#[cfg(all(test, bundled_receiver))]
mod tests {
    use super::super::board::{fixtures, relabel};
    use super::*;
    fn save(dir: &Path, bytes: &[u8]) -> std::path::PathBuf {
        let path = dir.join(filename(&Sha256::digest(bytes).into()));
        fs::write(&path, bytes).unwrap();
        path
    }
    #[test]
    fn interrupted_install_and_update_are_recoverable_only_for_the_original_target() {
        let images = fixtures();
        let mut bytes = vec![255; 2 * 1024 * 1024];
        let serial = [2; 6];
        let record = [1; 32];
        for blank in [true, false] {
            let tmp = tempfile::tempdir().unwrap();
            let dir = tmp.path();
            let file = save(dir, &bytes);
            let plan = prepare(&images, dir, serial, &bytes, &record).unwrap();
            assert_eq!(plan.len(), if blank { 4 } else { 2 });
            for s in &plan {
                let start = s.addr as usize;
                let dst = start..start + s.data.len();
                bytes[dst.clone()].fill(255);
                save(dir, &bytes);
                assert!(prepare(&images, dir, serial, &bytes, &record).is_ok());
                // Include enough of the app to pass a header-only check.
                let n = 96.min(s.data.len());
                bytes[start..start + n].copy_from_slice(&s.data[..n]);
                save(dir, &bytes);
                assert!(prepare(&images, dir, serial, &bytes, &record).is_ok());
                if start == 0x10000 {
                    assert!(prepare(&images, dir, [4; 6], &bytes, &record).is_err());
                    assert!(prepare(&images, dir, serial, &bytes, &[3; 32]).is_err());
                    bytes[0x9000] ^= 1;
                    save(dir, &bytes);
                    assert!(prepare(&images, dir, serial, &bytes, &record).is_err());
                    bytes[0x9000] ^= 1;
                    let p: Pending =
                        serde_json::from_slice(&fs::read(journal(dir)).unwrap()).unwrap();
                    let original = dir.join(filename(&p.backup));
                    let copy = fs::read(&original).unwrap();
                    fs::write(&original, [0; 32]).unwrap();
                    assert!(prepare(&images, dir, serial, &bytes, &record).is_err());
                    fs::write(original, copy).unwrap();
                }
                bytes[dst].copy_from_slice(&s.data);
                save(dir, &bytes);
                assert!(prepare(&images, dir, serial, &bytes, &record).is_ok());
            }
            assert!(file.is_file());
            finish(dir).unwrap();
        }
    }
    #[test]
    fn rollback_needs_consent_and_resumes_from_the_newer_backup() {
        let mut images = fixtures();
        let (serial, record) = ([2; 6], [1; 32]);
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut bytes = vec![255; 2 * 1024 * 1024];
        save(dir, &bytes);
        for s in prepare(&images, dir, serial, &bytes, &record).unwrap() {
            let start = s.addr as usize;
            bytes[start..start + s.data.len()].copy_from_slice(&s.data);
        }
        relabel(
            &mut bytes[0x10000..0x10000 + images.app.len()],
            "v99.0.0-beta.1",
        );
        bytes[0x9000] = 0x42;
        let newer = save(dir, &bytes);
        // The journal of the same older version is still here from above.
        let journaled = fs::read(journal(dir)).unwrap();
        let refused = |images: &Images, bytes: &[u8]| {
            let error = prepare(images, dir, serial, bytes, &record).unwrap_err();
            assert!(error.to_string().contains("allow the rollback"), "{error}");
        };
        refused(&images, &bytes);
        assert_eq!(fs::read(journal(dir)).unwrap(), journaled);

        images.rollback = true;
        let plan = prepare(&images, dir, serial, &bytes, &record).unwrap();
        // Settings, bootloader and partition table stay in place.
        assert_eq!(
            plan.iter().map(|s| s.addr).collect::<Vec<_>>(),
            [0x10f000, 0x10000]
        );
        bytes[0x10000..0x11000].fill(255);
        assert!(prepare(&images, dir, serial, &bytes, &record).is_ok());
        images.rollback = false;
        refused(&images, &bytes);
        assert_eq!(fs::read(newer).unwrap()[0x9000], 0x42);
    }
    #[test]
    fn working_board_with_stale_journal_can_save_settings_and_rebind() {
        let images = fixtures();
        let mut bytes = vec![255; 2 * 1024 * 1024];
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let serial = [2; 6];
        let original = save(dir, &bytes);
        for s in prepare(&images, dir, serial, &bytes, &[1; 32]).unwrap() {
            let start = s.addr as usize;
            bytes[start..start + s.data.len()].copy_from_slice(&s.data);
        }
        // The firmware booted and saved settings before Studio saw the reply.
        bytes[0x9000] = 0x42;
        let current = save(dir, &bytes);
        let update = prepare(&images, dir, serial, &bytes, &[3; 32]).unwrap();
        assert_eq!(
            update.iter().map(|s| s.addr).collect::<Vec<_>>(),
            [0x10f000, 0x10000]
        );
        assert_eq!(fs::read(current).unwrap()[0x9000], 0x42);
        assert!(fs::read(original).unwrap().iter().all(|b| *b == 255));
        // A subsequent interruption must use the most recent verified backup.
        bytes[0x10000] = 255;
        assert!(prepare(&images, dir, serial, &bytes, &[3; 32]).is_ok());
    }
}
