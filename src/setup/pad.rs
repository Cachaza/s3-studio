//! USB setup only. The live gamepad uses a separate HID interface and worker.
use super::Address;
use anyhow::{ensure, Context, Result};
use hidapi::{BusType, HidApi, HidDevice};

pub(super) fn open() -> Result<HidDevice> {
    let api = HidApi::new()?;
    #[cfg(target_os = "macos")]
    api.set_open_exclusive(false);
    let mut pads = api.device_list().filter(|d| {
        d.vendor_id() == 0x054c && d.product_id() == 0x0268 && matches!(d.bus_type(), BusType::Usb)
    });
    let pad = pads
        .next()
        .context("Connect the DualShock 3 directly by USB with a data cable.")?;
    // macOS may enumerate multiple collections on one USB HID path.
    ensure!(
        pads.all(|p| p.path() == pad.path()),
        "Connect just one wired DualShock 3."
    );
    Ok(pad.open_device(&api)?)
}

fn feature<const N: usize>(device: &HidDevice, id: u8) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    bytes[0] = id;
    let n = device.get_feature_report(&mut bytes)?;
    ensure!(n==N,"DS3 feature {id:#x} returned {n} bytes. Expected {N}. Check the USB cable and controller revision.");
    Ok(bytes)
}
pub(super) fn identity(device: &HidDevice) -> Result<(Address, Address)> {
    let peer: Address = feature::<17>(device, 0xf2)?[4..10].try_into()?;
    ensure!(
        peer != [0; 6] && peer != [255; 6],
        "Invalid DS3 identity. Reconnect the controller."
    );
    let host = feature::<8>(device, 0xf5)?[2..].try_into()?;
    Ok((peer, host))
}

fn decode(peer: Address, id: &[u8; 49], page: &[u8; 64]) -> Result<[u8; 32]> {
    let count = id[37] as usize;
    ensure!(
        id[..2] == [0, 1]
            && page[..2] == [0, 0xef]
            && id[2..5] == page[2..5]
            && page[5..8] == [3, 1, 0xa0]
            && (1..=11).contains(&count),
        "Unknown DS3 calibration format. Use the manual setup guide."
    );
    let mut record = [0; 32];
    record[..8].copy_from_slice(b"DS3BIND1");
    record[8..14].copy_from_slice(&peer);
    let word = |i: usize| u16::from_be_bytes([page[17 + 2 * i], page[18 + 2 * i]]);
    for i in 0..3 {
        let v = word(i * 2);
        let g = word(i * 2 + 1);
        ensure!(
            g > 0 && g < v && v < 1024,
            "Invalid DS3 calibration for axis {}. Check the controller.",
            i + 1
        );
        record[16 + i * 2..18 + i * 2].copy_from_slice(&v.to_le_bytes());
        record[22 + i * 2..24 + i * 2].copy_from_slice(&(v - g).to_le_bytes());
    }
    ensure!(
        (1..1024).contains(&word(6)) && word(7) <= 255,
        "Invalid DS3 gyro calibration."
    );
    if id[38..38 + count].contains(&7) {
        record[14] = word(7) as u8;
    }
    let crc = crc32fast::hash(&record[..28]);
    record[28..].copy_from_slice(&crc.to_le_bytes());
    Ok(record)
}
pub(super) fn binding(device: &HidDevice, peer: Address) -> Result<[u8; 32]> {
    let id = feature(device, 1)?;
    // Select factory calibration page A0. This does not write the saved host.
    let mut select = [0; 48];
    select[..7].copy_from_slice(&[0xef, 0, 0, 0, 3, 1, 0xa0]);
    device.send_feature_report(&select)?;
    decode(peer, &id, &feature(device, 0xef)?)
}
pub(super) fn pair(device: &HidDevice, old: (Address, Address), host: Address) -> Result<()> {
    ensure!(
        identity(device)? == old,
        "Controller or saved host changed. Check both USB devices again."
    );
    ensure!(
        host != [0; 6] && host != [255; 6] && host != old.0,
        "Invalid receiver address. Check the board."
    );
    if old.1 != host {
        let mut output = [0xf5, 0, 0, 0, 0, 0, 0, 0];
        output[2..].copy_from_slice(&host);
        device.send_feature_report(&output)?;
    }
    ensure!(
        identity(device)? == (old.0, host),
        "The DS3 did not confirm the new host. Keep the backup and retry with both cables."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calibration_layout_and_corruption() {
        let mut id = [0; 49];
        id[1] = 1;
        id[37] = 1;
        id[38] = 7;
        let mut page = [0; 64];
        page[1] = 0xef;
        page[5..8].copy_from_slice(&[3, 1, 0xa0]);
        for (pair, v) in page[17..33]
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip([508u16, 397, 503, 387, 511, 396, 511, 119])
        {
            pair.copy_from_slice(&v.to_be_bytes());
        }
        let b = decode([1; 6], &id, &page).unwrap();
        assert_eq!(
            &b[14..28],
            &[119, 0, 252, 1, 247, 1, 255, 1, 111, 0, 116, 0, 115, 0]
        );
        // Same fixture as the receiver host test.
        assert_eq!(&b[28..], &0xae271a73_u32.to_le_bytes());
        id[38] = 0;
        assert_eq!(decode([1; 6], &id, &page).unwrap()[14], 0);
        page[19] = 3;
        assert!(decode([1; 6], &id, &page).is_err());
        id[37] = 12;
        assert!(decode([1; 6], &id, &page).is_err());
    }
}
