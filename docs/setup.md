# Set up a receiver with Studio

Download [S3 Studio v0.2.0 or later](https://github.com/Cachaza/s3-studio/releases/latest). The USB installer is in beta. The installer has passed software tests with simulated devices and images. A physical install and pairing through Studio still need testing on all three platforms.

The experimental radio link is unencrypted and unauthenticated. The firmware uses Sony USB identifiers for compatibility. Keep your board and controller backups private.

## Install and pair

1. Close the game and other copies of Studio. Hold PS until the pad goes dark. This returns the receiver’s shared USB port to serial mode.
2. Connect one ESP32-S3 through its **native USB data port**. Disconnect other native ESP boards. Connect one DualShock 3 directly to the computer with a USB data cable.
3. Open **Receiver setup** and check the version from GitHub. Choose **Check devices** to identify both devices and verify the download without writing to USB. Check the displayed port and the ends of the board and controller addresses.
4. Confirm the replacement and choose **Install and pair**. Leave both cables connected. Studio saves a full local backup, verifies the written segments, checks that the receiver loaded the correct binding, then saves the previous controller host if it needs changing and verifies the new one.
5. After success unplug only the controller. Press PS and leave it still for about three seconds for gyro calibration.

The installer needs a fully erased S3 or a recognized DS3 receiver with the same partition layout, at least 2 MiB of flash and a native USB serial number matching the chip. Factory demo firmware, UART adapters, secure boot and encrypted flash are unsupported. Studio won't erase another project for you. The flash target uses DIO at 80 MHz. The original bench board had 16 MiB. On Linux, setup needs serial and wired HID permissions in addition to gamepad access. Native Windows DS3 feature report support and driver compatibility remain unverified.

### Linux permissions

Review the included [udev rules](../70-s3-studio.rules). The two optional setup rules grant the active desktop user access to wired DualShock 3 pads and native Espressif USB serial devices with those IDs, including other attached boards. On a system using systemd-logind, install the file from the extracted download, then unplug and reconnect both devices.

```sh
sudo install -m 0644 70-s3-studio.rules /etc/udev/rules.d/70-s3-studio.rules
sudo udevadm control --reload-rules
```

## Choose a channel or an earlier version

**Firmware channel** offers **Stable** releases by default. **Beta prereleases** lists only versions published as prereleases, which may be unstable. If there are none, Studio says so and offers nothing to install from that channel. Changing the channel discards the previous GitHub check, verified download, devices and confirmations. Studio starts on Stable each time you open it. This setting is separate from the Beta input timing below.

To go back to an earlier version:

1. Choose the version in the menu beside **Check GitHub**. To leave a beta, choose **Stable** first. Its latest version can still be older than your beta.
2. Connect both devices, choose **Check devices** and check the addresses as in a normal installation.
3. Tick the replacement confirmation and **If this board has a newer version or a development build, roll it back**. Without the second one Studio stops before writing when it finds a newer release or a development version it can’t compare. It reads the installed version from the backup, so it can't tell you earlier.
4. Choose **Install and pair**. A rollback writes the controller binding and checks pairing again, so keep both cables connected until it finishes. Then unplug only the controller and press PS.

A rollback keeps the bootloader, partition table and saved settings. Older firmware may not read settings saved by a newer version. For example, v0.2 ignores the onboard slots added in v0.3 and uses the profile last saved by v0.2. The slots stay stored for when you update again. Profiles in Studio’s own library aren't changed. If a rollback is interrupted, retry the same version and allow the rollback again.

## Compare timings in the same game

With the wireless pad connected, open **Receiver setup → Input timing**. Choose **Normal** for complete reports or **Beta** to forward sticks, buttons and triggers with the first validated fragment. The second fragment still supplies motion and battery. Beta follows the early delivery used by v0.1.0. Normal is the default when the receiver has no saved mode.

Studio reads back the active mode. The switch leaves your game profile alone. Power down the controller before unplugging the board so it can save the choice. Older receiver firmware leaves these controls disabled. Switching modes does not change the firmware version.

## Check the wireless connection

In the development build, connect the pad and choose **Controller monitor → Details**. Let the graph fill for three seconds. Compare the same game and controller position with each timing mode.

* **Report rate** counts complete wireless inputs. This DS3 usually delivers about 44 per second, roughly 22.5 ms apart. Sending changed controls early can help even when that rate stays the same.
* **Jitter** shows how far report intervals vary from the median. The p95 value covers 95% of the consecutive intervals Studio observed. The longest observed gap can be larger.
* **CRC / weak** counts packets the receiver asked the controller to repeat. A retry can succeed before you notice it. **Late replies** count missed radio deadlines.

The link rating is an estimate based on those readings. It cannot measure the time between pressing a button and seeing the game respond. With older firmware you may see only the report rate. If the graph shows repeated spikes, try moving the controller closer to the receiver and compare the same movement again.

## Recovery

Backups are grouped by the board’s native USB serial under the following folders.

* macOS — `~/Library/Application Support/org.S3Bridge.S3-Studio/Backups`
* Windows — `%LOCALAPPDATA%\S3Bridge\S3 Studio\data\Backups`
* Linux — `$XDG_DATA_HOME/s3studio/Backups`, usually `~/.local/share/s3studio/Backups`

Keep the entire folder, including any `installing.json`. Backups can contain private device data. If a cable comes loose, reconnect the same board and wired pad and retry with the same firmware version. Recovery needs internet access. Use the same channel and the version menu if a newer release has appeared. If the board no longer starts, hold BOOT, tap RESET and release BOOT to enter the ROM loader. If flashing verifies but Studio cannot confirm startup, release BOOT, tap RESET and try setup again. A retry checks the original backup, board, planned bytes and untouched sectors. If it refuses, stop and inspect the backup. A single factory slot cannot guarantee uninterrupted operation during a power failure.

To restore a controller host, use the matching firmware checkout and its [helper environment](https://github.com/Cachaza/esp32-s3-ds3-bridge/blob/main/docs/setup.md). In that checkout with just the matching pad wired, run `.venv/bin/python tools/pair.py restore "/full/path/to/peer-host.host"` using the actual filename. The helper checks the controller and file contents and verifies the write. A controller already paired to this receiver produces no new host backup. Keep the one from its original pairing.

For a supervised full board restore, choose the original pre-install `board-<sha256>.bin`, not a later failed attempt. Verify its SHA-256 against its filename and its size against the flash capacity. Check the base MAC from `esptool --chip esp32s3 -p "$DS3_PORT" read-mac` matches the folder name without separators. Never use another board’s image. A full restore replaces all current settings. With that same native serial port and the verified absolute path in `$BACKUP`, run `esptool --chip esp32s3 -p "$DS3_PORT" write-flash 0 "$BACKUP"`, then `esptool --chip esp32s3 -p "$DS3_PORT" verify-flash 0 "$BACKUP"`. Restoring a blank backup leaves the board blank.

## Where updates come from

Opening **Receiver setup** checks the [firmware releases](https://github.com/Cachaza/esp32-s3-ds3-bridge/releases) over HTTPS. **Check GitHub** refreshes the list. Studio lists compatible versions of the chosen channel from the 100 most recent releases, starting at v0.2.0, and selects the highest. A release is a beta if GitHub marks it as a prerelease or its tag ends in `-alpha.N`, `-beta.N` or `-rc.N`. Studio skips drafts, other tag suffixes and other controller families. If the newest release has missing or invalid files, Studio says why it isn’t offered. No account is needed. The request sends no board identifiers, calibration or profiles. You can edit profiles and switch input timing offline.

Studio checks each file’s size and SHA-256 against GitHub’s release metadata, checks the ESP32-S3 image headers, exact partition layout and app version, then holds those bytes until you confirm or cancel. This trusts the GitHub repository and its maintainers. It does not independently verify a publisher signature. A failed check stops setup. Updating firmware still needs the wired controller and your confirmation. Studio itself is updated separately.

## Test a release from source

Run `cargo test --locked` for offline tests. To include real-image recovery tests, copy the three release binaries into `firmware/` and rename `ds3bridge-studio-v1.bin` to `ds3bridge.bin`. These files are test fixtures only. Run `cargo test --locked public_release -- --ignored --nocapture` to verify the newest stable release against GitHub and any local fixtures without accessing USB.
