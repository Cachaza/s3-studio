# S3 Studio

**A Rust desktop app for tuning a wireless DualShock 3 on the [ESP32-S3 receiver](https://github.com/Cachaza/esp32-s3-ds3-bridge).** Save a setup for each game, apply it to the board and close the app.

I wanted the same controller to keep its full trigger travel for racing and fire with a light squeeze in a shooter. The monitor shows what my fingers are doing and what the game gets.

[![The same trigger squeeze in Standard and Shooter. At 31 out of 255, Standard passes 31 through and Shooter sent 255.](docs/trigger.svg)](docs/results.log)

[Download v0.1.0](https://github.com/Cachaza/s3-studio/releases/tag/v0.1.0) · [Receiver setup](https://github.com/Cachaza/esp32-s3-ds3-bridge/blob/main/docs/setup.md) · [Game profiles](docs/profiles.md) · [USB protocol](docs/protocol.md)

> **You need the experimental S3 receiver.** Studio opens its USB HID interface. A DS3 plugged directly into the computer won’t appear in the app. Use the receiver only in a controlled RF setup.

## Try it

1. Plug in the paired receiver, press PS on the wireless pad and leave it still for about three seconds. Studio waits for a live controller.
2. Select **Standard**, **Shooter** or **Racing**. Move a stick and compare the physical ring with the blue output dot. Adjust the settings and choose **Apply to receiver**.
3. Hold PS until the lights go out before unplugging the board. The receiver saves its active settings after disconnecting. Your other profiles stay on the computer.

You can tune each stick’s deadzone, anti-deadzone and response curve, set each trigger independently, remap buttons, aim horizontally by turning the pad and adjust both rumble motors. The battery gauge shows the charge band reported by the DS3. Profile selection is manual.

## What I tested

I tried Shooter with the trigger threshold at 12%. The receiver saw 131 distinct R2 values. The highest reading that stayed off was 29 out of 255. The lowest that fired was 31. With L2 held and the right stick inside its deadzone, rotating the pad moved the horizontal output from 0 to 255. I [switched back to Standard](docs/results.log) and checked that the input passed through unchanged.

| Download | Test |
| --- | --- |
| [macOS · Apple Silicon](https://github.com/Cachaza/s3-studio/releases/download/v0.1.0/S3-Studio-macOS-arm64.zip) | Live wireless DS3 and Apple Game Controller together. Ad-hoc signed, no notarization. |
| [Windows · x64](https://github.com/Cachaza/s3-studio/releases/download/v0.1.0/S3-Studio-Windows-x64.zip) | [Window opened under Wine](docs/windows.log). Unsigned. Native hardware testing pending. |
| [Linux · x64](https://github.com/Cachaza/s3-studio/releases/download/v0.1.0/S3-Studio-Linux-x64.zip) | [Window opened on Debian under Xvfb](docs/linux.log). Physical USB testing pending. |

## How it works

The [interface](src/views.rs) uses egui. A [Rust worker](src/device.rs) talks to the receiver through hidapi and verifies each settings change by reading it back. The [profile library](src/model.rs) stores JSON locally. There’s no Python runtime, background service or network account.

The monitor samples status roughly every 22 ms. The board sends game inputs directly over USB without waiting for Studio. See the [firmware timing measurements](https://github.com/Cachaza/esp32-s3-ds3-bridge#latency-while-playing).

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
