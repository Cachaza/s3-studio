//! Native ESP32-S3 Serial/JTAG only. Never open a UART bridge.
use super::{recovery, Address, Target};
use anyhow::{bail, ensure, Context, Result};
use espflash::{
    connection::Connection,
    flasher::Flasher,
    image_format::Segment,
    target::{Chip, DefaultProgressCallback},
};
use serialport::{SerialPortType, UsbPortInfo};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::Path,
    time::{Duration, Instant},
};

pub(super) const TABLE: usize = 0x8000;
const APP: usize = 0x10000;
const FACTORY: usize = 0x100000;
pub(super) const SECTOR: usize = 4096;
pub(super) const MAX_APP: usize = FACTORY - SECTOR;
const RECORD: usize = APP + MAX_APP;
const MIN_FLASH: usize = 2 * 1024 * 1024;
const BAUD: u32 = 115200; // ROM and IDF console default
pub(super) struct Images {
    pub loader: Vec<u8>,
    pub table: Vec<u8>,
    pub app: Vec<u8>,
}
#[cfg(all(test, bundled_receiver))]
pub(super) fn fixtures() -> Images {
    Images {
        loader: include_bytes!("../../firmware/bootloader.bin").to_vec(),
        table: include_bytes!("../../firmware/partition-table.bin").to_vec(),
        app: include_bytes!("../../firmware/ds3bridge.bin").to_vec(),
    }
}
fn address(s: &str) -> Result<Address> {
    let digits = s.replace([':', '-'], "");
    ensure!(
        digits.len() == 12 && digits.bytes().all(|c| c.is_ascii_hexdigit()),
        "No unique native USB serial number. Use the S3 native data port."
    );
    let mut addr = [0; 6];
    for (i, b) in addr.iter_mut().enumerate() {
        *b = u8::from_str_radix(&digits[2 * i..2 * i + 2], 16)?;
    }
    ensure!(
        addr != [0; 6] && addr != [255; 6],
        "Invalid native USB serial number."
    );
    Ok(addr)
}
pub(super) fn find() -> Result<(String, UsbPortInfo, Address)> {
    let ports = serialport::available_ports()?;
    let mut candidates = ports.into_iter().filter_map(|p| match p.port_type {
        SerialPortType::UsbPort(info)
            if (info.vid, info.pid) == (0x303a, 0x1001)
                && !p.port_name.starts_with("/dev/tty.") =>
        {
            Some((p.port_name, info))
        }
        _ => None,
    });
    let (port, info) = candidates.next().context(
        "No receiver in setup mode. Turn off the wireless pad and connect the S3 native USB port.",
    )?;
    ensure!(
        candidates.next().is_none(),
        "Multiple native boards detected. Leave only the intended receiver on native USB."
    );
    let serial = address(info.serial_number.as_deref().unwrap_or_default())?;
    Ok((port, info, serial))
}
fn valid_s3(image: &[u8]) -> bool {
    // ESP-IDF image header, variable-length segments, checksum at the end
    // of a 16-byte block, then the appended 32-byte SHA-256. A partially
    // programmed app can contain a valid project name and still fail here.
    if image.len() < 24
        || image[0] != 0xe9
        || image[1] == 0
        || image[12..14] != [9, 0]
        || image[23] != 1
    {
        return false;
    }
    let mut end = 24;
    for _ in 0..image[1] {
        let Some(len) = image.get(end + 4..end + 8) else {
            return false;
        };
        let size = u32::from_le_bytes(len.try_into().unwrap()) as usize;
        if size > image.len() - end - 8 {
            return false;
        }
        end += 8 + size;
    }
    let digest = (end + 1).next_multiple_of(16);
    digest + 32 <= image.len() && Sha256::digest(&image[..digest])[..] == image[digest..digest + 32]
}
fn bridge(image: &[u8]) -> bool {
    valid_s3(image)
        && image.get(32..36) == Some(&[0x32, 0x54, 0xcd, 0xab])
        && image.get(80..90) == Some(b"ds3bridge\0")
}
impl Images {
    pub(super) fn check(&self) -> Result<()> {
        ensure!(
            self.loader.len() <= TABLE
                && valid_s3(&self.loader)
                && self.table.len() == 0xc00
                // Pin the entire v1 table, including NVS and the factory binding sector.
                && super::hex::<32>(Sha256::digest(&self.table).into()) == "7f00b6c042a89b15b0cac534f82ed988caf29278ff5700b0c511eb1b5bb7c820"
                && bridge(&self.app)
                && self.app.windows(8).any(|s| s == b"DS3BIND1"),
            "Unrecognized S3 image set. Rebuild the installer."
        );
        ensure!(
            self.app.len() <= MAX_APP,
            "Receiver image is {} bytes. Maximum is {}. Rebuild a smaller image.",
            self.app.len(),
            MAX_APP
        );
        Ok(())
    }
    pub(super) fn plan<'a>(
        &'a self,
        old: &[u8],
        binding: &'a [u8; 32],
    ) -> Result<Vec<Segment<'a>>> {
        self.check()?;
        ensure!(
            old.len() >= MIN_FLASH,
            "Flash is {} bytes. Use an S3 with at least {MIN_FLASH} bytes.",
            old.len()
        );
        let mut segments = Vec::new();
        if old.iter().all(|b| *b == 255) {
            segments.push(Segment::new(0, &self.loader[..]));
            segments.push(Segment::new(TABLE as u32, &self.table[..]));
        } else {
            ensure!(valid_s3(&old[..TABLE]) && old[TABLE..TABLE+self.table.len()]==self.table[..] && bridge(&old[APP..RECORD]),
                "Unrecognized firmware or partition layout. No write made. Use an erased S3 or an existing DS3 receiver.");
            if let Some(installed) = super::release::version(&old[APP..RECORD]) {
                ensure!(
                    super::release::version(&self.app).is_some_and(|new| new >= installed),
                    "This board already has v{installed}. Choose that version or newer."
                );
            }
        }
        // Keep the installed bootloader, partition table and all NVS on updates.
        segments.push(Segment::new(RECORD as u32, binding));
        segments.push(Segment::new(APP as u32, &self.app[..]));
        Ok(segments)
    }
}

fn save_flash(f: &mut Flasher, dir: &Path, len: u32) -> Result<Vec<u8>> {
    // Match espflash read-flash defaults for block size and outstanding packets.
    let tmp = tempfile::Builder::new()
        .prefix("board-")
        .suffix(".bin")
        .tempfile_in(dir)?;
    f.read_flash(0, len, SECTOR as u32, 64, tmp.path().to_path_buf())?;
    tmp.as_file().sync_all()?;
    let bytes = std::fs::read(tmp.path())?;
    ensure!(
        bytes.len() == len as usize,
        "Backup has {} bytes, expected {len}. No write made.",
        bytes.len()
    );
    let path = dir.join(recovery::filename(&Sha256::digest(&bytes).into()));
    if !path.exists() {
        tmp.persist_noclobber(&path)?;
    }
    ensure!(
        std::fs::read(path)? == bytes,
        "Backup readback failed. Check free disk space."
    );
    Ok(bytes)
}
pub(super) fn install(
    images: &Images,
    target: &Target,
    dir: &Path,
    binding: &[u8; 32],
    progress: &impl Fn(&str),
) -> Result<Address> {
    images.check()?;
    let (name, usb, serial) = find()?;
    ensure!(
        serial == target.serial && name == target.port,
        "The selected board changed. Scan again."
    );
    let port = serialport::new(&name, BAUD)
        .timeout(Duration::from_secs(3))
        .open_native()?;
    let conn = Connection::new(port, usb, Default::default(), Default::default(), BAUD);
    // Use verification for every segment. Only the S3 is accepted.
    let mut f = Flasher::connect(conn, true, true, false, Some(Chip::Esp32s3), None)?;
    let result = (|| -> Result<()> {
        ensure!(
            !f.secure_download_mode(),
            "Secure download mode is unsupported."
        );
        let sec = f.security_info()?;
        ensure!(
            sec.flags & 5 == 0 && sec.flash_crypt_cnt == 0,
            "Protected boards are unsupported. No changes made."
        );
        let info = f.device_info()?;
        ensure!(
            info.chip == Chip::Esp32s3
                && address(info.mac_address.as_deref().unwrap_or_default())? == target.serial,
            "Chip identity differs from the selected S3. Unplug other boards and check again."
        );
        progress("Backing up flash and checking the partition table…");
        let bytes = save_flash(&mut f, dir, info.flash_size.size())?;
        let plan = recovery::prepare(images, dir, serial, &bytes, binding)?;
        progress("Installing and verifying the receiver. Keep both cables connected.");
        f.write_bins_to_flash(&plan, &mut DefaultProgressCallback)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = f.connection().reset_after(true, Chip::Esp32s3);
    }
    result?;
    drop(f);
    progress("Waiting for verified firmware to start…");
    let host = wait_for_receiver(target.serial, u32::from_le_bytes(binding[28..].try_into()?))?;
    recovery::finish(dir)?;
    Ok(host)
}
fn wait_for_receiver(serial: Address, crc: u32) -> Result<Address> {
    // Allow USB detach, boot and re-enumeration (estimate, 4 link supervision intervals).
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
        let Ok((name, _, found)) = find() else {
            continue;
        };
        ensure!(
            found == serial,
            "Receiver changed after flashing. Pairing cancelled."
        );
        let Ok(mut port) = serialport::new(name, BAUD)
            .timeout(Duration::from_millis(250))
            .open()
        else {
            continue;
        };
        let _ = port.clear(serialport::ClearBuffer::Input);
        // Ask only this firmware for its loaded binding checksum and BT address.
        if port.write_all(b"I").is_err() {
            continue;
        }
        let mut data = Vec::new();
        let mut buf = [0; 128];
        while Instant::now() < until && data.len() < 4096 {
            match port.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => data.extend_from_slice(&buf[..n]),
            }
            if let Some(host) = boot_reply(&data, crc) {
                return Ok(host);
            }
        }
    }
    bail!("Flash verified but startup was not confirmed. No host change. Release BOOT, tap RESET and try setup again.")
}
fn boot_reply(data: &[u8], crc: u32) -> Option<Address> {
    let prefix = format!("DS3 studio=1 binding={crc:08x} host=");
    let text = String::from_utf8_lossy(data);
    text.split_terminator('\n')
        .filter_map(|line| line.strip_prefix(&prefix))
        .find_map(|s| address(s.trim_end_matches('\r')).ok())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boot_reply_requires_the_loaded_binding_and_address() {
        let msg = b"DS3 studio=1 binding=000000ff host=02:00:00:00:00:01\r\n";
        assert_eq!(boot_reply(msg, 255), Some([2, 0, 0, 0, 0, 1]));
        assert!(boot_reply(msg, 254).is_none());
        assert!(boot_reply(b"DS3 02:00:00:00:00:01\n", 255).is_none());
        assert!(boot_reply(&msg[..msg.len() - 4], 255).is_none());
    }
    #[test]
    fn identity_is_not_a_port_number() {
        assert_eq!(address("02:00:00:00:00:01").unwrap(), [2, 0, 0, 0, 0, 1]);
        for s in [
            "",
            "000000000000",
            "FFFFFFFFFFFF",
            "COM3",
            "é:00:00:00:00:01",
        ] {
            assert!(address(s).is_err());
        }
    }
    #[cfg(bundled_receiver)]
    #[test]
    fn blank_bridge_and_other_board() {
        let images = fixtures();
        let mut b = vec![255; MIN_FLASH];
        let binding = [0; 32];
        let offsets = |b: &[u8]| {
            images
                .plan(b, &binding)
                .map(|p| p.iter().map(|s| s.addr).collect::<Vec<_>>())
        };
        assert_eq!(offsets(&b).unwrap(), [0, 0x8000, 0x10f000, 0x10000]);
        assert!(offsets(&b[..MIN_FLASH / 2]).is_err());
        b[..images.loader.len()].copy_from_slice(&images.loader);
        b[TABLE..TABLE + images.table.len()].copy_from_slice(&images.table);
        assert!(offsets(&b).is_err());
        b[APP..APP + images.app.len()].copy_from_slice(&images.app);
        assert_eq!(offsets(&b).unwrap(), [0x10f000, 0x10000]);
        // Simulate a later valid app on the board by changing the version
        // in the first segment and rebuilding the image checksum and digest.
        let mut newer = b.clone();
        let v = super::super::release::version(&images.app).unwrap();
        let next = format!("v{}.0.0", v.major + 1);
        newer[APP + 48..APP + 80].fill(0);
        newer[APP + 48..APP + 48 + next.len()].copy_from_slice(next.as_bytes());
        let end = APP + images.app.len() - 32;
        for i in APP + 48..APP + 80 {
            newer[end - 1] ^= b[i] ^ newer[i];
        }
        let digest = Sha256::digest(&newer[APP..end]);
        newer[end..end + 32].copy_from_slice(&digest);
        assert!(offsets(&newer)
            .unwrap_err()
            .to_string()
            .contains("already has"));
        b[APP + 80] = 0;
        assert!(offsets(&b).is_err());
        b[APP + 80] = b'd';
        b[TABLE] = 0;
        assert!(offsets(&b).is_err());
    }
}
