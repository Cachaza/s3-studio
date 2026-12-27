# S3 Studio

**Set up gyro aiming, stick response and trigger travel on a wireless DualShock 3.** S3 Studio is a Rust app for the [ESP32-S3 receiver](https://github.com/Cachaza/esp32-s3-ds3-bridge). Apply a profile and close the app. The receiver runs it.

I wanted to use the same pad for shooters and racing. In **Shooter** I can hold L2 and turn the pad to aim left and right. In **Racing** I get the full travel of both triggers back for braking and acceleration.

[Download v0.1.0](https://github.com/Cachaza/s3-studio/releases/tag/v0.1.0) · [Receiver setup](https://github.com/Cachaza/esp32-s3-ds3-bridge/blob/main/docs/setup.md) · [Game profiles](docs/profiles.md) · [USB protocol](docs/protocol.md)

> **You need the experimental S3 receiver.** Studio opens its USB HID interface. A wired DS3 won’t appear in the gamepad monitor. Use the receiver only in a controlled RF setup.

## Try gyro aiming

1. Plug in the paired receiver. Press **PS** on the wireless pad and leave it still for about three seconds while the gyro calibrates.
2. Choose **Shooter → Motion → Hold L2** and click **Apply to receiver**. Switch to **Sticks** and scroll to **Right stick**.
3. Leave the stick alone. Hold **L2** and rotate the pad as if it were lying flat on a table. The blue output dot moves while the ring showing the physical stick stays near the center. Release L2 to bring the pad back without moving the dot.

The [gyro inside the DS3](https://github.com/nefarius/DsHidMini/blob/master/docs/MOTION.md) measures how fast you turn left or right. The receiver adds that movement to the right stick. You can still aim up and down with your thumb. If a game reads the gyro directly, turn off one of the two aiming methods to avoid moving the camera twice.

**Shooter** starts at 45% sensitivity. You can adjust it, invert the direction or choose **Always**. To keep your current trigger and stick settings, change **Motion** in your own profile instead.

In the [bench test](docs/results.log), the horizontal output reached 0 and 255 with L2 held and the stick inside its deadzone. I haven’t tuned it in a game yet.

## One trigger, two profiles

At 31 out of 255, **Standard** sent the original R2 pressure. **Shooter** sent full pressure because I’d set its threshold to 12%.

[![The same trigger squeeze in Standard and Shooter. At 31 out of 255, Standard passes 31 through and Shooter sent 255.](docs/trigger.svg)](docs/results.log)

[Profiles](docs/profiles.md) also let you set deadzones, anti-deadzones and response curves for each stick, remap buttons and adjust rumble. The monitor shows the controller’s battery level in coarse steps.

Switch profiles manually. **Apply to receiver** updates the board immediately. Hold PS until the lights go out before unplugging the receiver so it can save the active settings. Your other profiles stay on the computer.

## Downloads and tests

| Download | Test |
| --- | --- |
| [macOS · Apple Silicon](https://github.com/Cachaza/s3-studio/releases/download/v0.1.0/S3-Studio-macOS-arm64.zip) | Live wireless DS3 and Apple Game Controller together. Ad-hoc signed, no notarization. |
| [Windows · x64](https://github.com/Cachaza/s3-studio/releases/download/v0.1.0/S3-Studio-Windows-x64.zip) | [Window opened under Wine](docs/windows.log). Unsigned. Native hardware testing pending. |
| [Linux · x64](https://github.com/Cachaza/s3-studio/releases/download/v0.1.0/S3-Studio-Linux-x64.zip) | [Window opened on Debian under Xvfb](docs/linux.log). Physical USB testing pending. |

## How it works

The [interface](src/views.rs) uses egui. A [Rust worker](src/device.rs) talks to the receiver through hidapi and verifies each settings change by reading it back. The [profile library](src/model.rs) stores JSON locally. There’s no Python runtime, background service or network account.

The monitor samples status roughly every 22 ms. The board sends game inputs directly over USB without waiting for Studio. See the [firmware timing measurements](https://github.com/Cachaza/esp32-s3-ds3-bridge#latency-while-playing).

## Who made the radio work possible

[h0m3us3r’s original demo](https://www.reddit.com/r/esp32/comments/1wq37xz/got_raw_iq_streaming_out_of_an_esp32s3_at_80_mss/) showed how to get raw radio samples out of the ESP32-S3. [ESPARGOS](https://espargos.net/espsdr/) credits them with the first public disclosure on the S3 and independently developed ESP-SDR. The receiver uses [yu1745’s software Bluetooth implementation](https://github.com/yu1745/esp32s3-classic-bt), built on [NoModem](https://github.com/jonathanmuller/NoModem). [DsHidMini’s motion research](https://github.com/nefarius/DsHidMini/blob/master/docs/MOTION.md) helped me read the controller’s factory calibration.

## Build

Use a stable Rust toolchain from the repository root.

```sh
cargo test --locked
cargo run --release --locked
```

On macOS, `./mac.sh` builds an ad-hoc signed bundle in `target`. Swift draws the app icon at build time. On Linux, use X11 or Wayland with OpenGL and give your desktop user read/write access to the matching hidraw device. Review the [example udev rule](70-s3-studio.rules) before installing it.

## Contributing

I’d like to hear how the app works with a physical receiver on Linux and Windows. Please [open an issue](https://github.com/Cachaza/s3-studio/issues) with the OS, app and receiver versions, and the controls you tried. Leave out personal paths, Bluetooth addresses and serial numbers. PRs are welcome.

## Credits and license

Built with [egui](https://github.com/emilk/egui) and [hidapi-rs](https://github.com/ruabmbua/hidapi-rs). I used Codex, Claude and Gemini for this project. This is an independent experiment, unaffiliated with Sony or Espressif.

[AGPL-3.0-or-later](LICENSE). The release archives include third-party notices.
