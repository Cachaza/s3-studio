# S3 Studio • Set up your ESP32-S3 wireless gamepad receiver

> **v0.3.0 preview.** Switch between three profiles while you play, share a setup with a friend and choose a firmware channel. The screenshots show the development build. Public downloads may have fewer features. [Try the development builds](docs/profiles.md#try-the-v030-development-builds).

**Turn one ESP32-S3 into a USB receiver for your DualShock 3.** S3 Studio installs the firmware and pairs the controller. After that, plug in the receiver and press **PS** to play. Studio can stay closed.

[**Download for Mac, Windows or Linux**](https://github.com/Cachaza/s3-studio/releases/latest) · [Setup and recovery](docs/setup.md) · [Receiver firmware](https://github.com/Cachaza/esp32-s3-ds3-bridge)

I built this because my PS3 controller wouldn’t connect to my Mac over Bluetooth. The ESP32-S3 handles the Bluetooth connection for the computer. Games see a USB DualShock 4, so you might see PS4 button prompts.

I’ve played wirelessly on an Apple Silicon Mac. Windows and Linux builds are available for testing. [See what’s been verified on each platform](#downloads-and-tests).

## See what the game gets

[![Studio showing the Shooter profile, stick position, trigger pressure and the buttons sent to the game](docs/studio-monitor.png)](docs/studio-monitor.png)

*Amber shows what you pressed. Blue shows what the game receives. Here a light squeeze on each trigger becomes a full press. The preview uses simulated input mapped through the receiver code.*

| [Switch profiles or share a setup](docs/studio-manager.png) | [Pick a firmware channel](docs/studio-setup.png) |
| --- | --- |
| [![Three receiver slots with Shooter active, export and import controls](docs/studio-manager.png)](docs/studio-manager.png) | [![Receiver setup with Stable and Beta firmware options](docs/studio-setup.png)](docs/studio-setup.png) |

Put two profiles on the receiver, then hold **PS** and tap **D-pad Left or Right**. Studio can stay closed. On Mac, leave it running for a brief readout over your game. Here’s the overlay with simulated input.

![Shooter, slot 2, R1 Turbo at 8 Hz](docs/studio-overlay.png)

## Which controller do you have?

**DualShock 3** is the controller you can pair in Studio today. The receiver works on its own once you’ve set it up. Open Studio again to see what the game receives, tune your controls or update the firmware.

**Xbox Series X/S, Xbox One S with BLE firmware, DualShock 4, DualSense or original Switch Pro?** [Try the experimental receiver builds](https://github.com/Cachaza/esp32-s3-ds3-bridge/tree/controller-lab/controllers). They’re separate source builds for testing basic controls. Only simulated inputs have been tested so far. The Classic build still lacks standard Bluetooth pairing. [Share your results](https://github.com/Cachaza/esp32-s3-ds3-bridge/issues/new) to help bring another controller to Studio.

**Playing together?** Each receiver pairs to one DS3. Set up one board and pad at a time. With both pads connected, open **Profile manager → Find receivers** to choose which board Studio edits and monitors. This multi-receiver workflow still needs a two-player hardware test. A Wii Remote isn’t supported.

## From USB cables to wireless play

You need a DualShock 3, an ESP32-S3 with a native USB data port and two USB data cables for setup.

1. Connect the controller and the board to your computer. Use a fully erased board or an existing DS3 receiver.
2. In Studio, open **Receiver setup** and choose **Check devices**. Confirm the board and controller, then choose **Install and pair**. The [beta installer](docs/setup.md) backs up the board and the controller’s previous Bluetooth host.
3. Unplug the controller. Leave the receiver plugged in and press **PS**. Set the pad down for three seconds while it calibrates, then start your game.

Next time, just press **PS**. When you’re done, hold PS until the lights go out. The receiver saves your settings and frees up the player slot.

## Downloads and tests

| Download | What’s been tested |
| --- | --- |
| [macOS · Apple Silicon](https://github.com/Cachaza/s3-studio/releases/latest/download/S3-Studio-macOS-arm64.zip) | Wireless play, Apple Game Controller and the in-game rate overlay. Ad-hoc signed, no notarization. |
| [Windows · x64](https://github.com/Cachaza/s3-studio/releases/latest/download/S3-Studio-Windows-x64.zip) | [Window opened under Wine](docs/windows.log). Unsigned. Native hardware testing pending. |
| [Linux · x64](https://github.com/Cachaza/s3-studio/releases/latest/download/S3-Studio-Linux-x64.zip) | [Window opened on Debian under Xvfb](docs/linux.log). Physical USB testing pending. |

[All downloads](https://github.com/Cachaza/s3-studio/releases/latest) · [Controller test results](docs/results.log)

## Optional controller settings

| Profile | What you get |
| --- | --- |
| **Standard** | Original stick response, full trigger travel and rumble. |
| **Shooter** | Hair triggers at 12%, finer control near the center of the right stick and lighter rumble. |
| **Racing** | Finer steering near center and the full range of both triggers for throttle and braking. |

Choose **New profile** to copy a preset and make it your own. Remap buttons, tune each stick independently and set rumble strength. The monitor shows held buttons, trigger pressure and battery level.

[![S3 Studio showing the Shooter profile. A 12% squeeze of R2 produces 100% output.](docs/hair-trigger.png)](docs/hair-trigger.png)

*One light squeeze, one full press. Studio is replaying [a real wireless input](docs/results.log) where R2 reached 31 out of 255 and the receiver sent 255.*

### Make it feel right

If a stick drifts, open **Sticks** and let go. The ring shows the physical position. The blue dot shows what the game receives. Adjust the deadzone a little, choose **Apply to receiver** and check again.

For optional Turbo, open **Turbo → Trigger button** (under **Buttons** in v0.2.x) and choose **R1** or **R2** with Studio and firmware v0.2.5 or later. It’s off by default. The [profile guide](docs/profiles.md) covers shortcuts, burst mode, the Mac overlay, gyro aiming and rumble.

## How it works

The [interface](src/views.rs) uses egui. A [Rust worker](src/device.rs) talks to the receiver through hidapi and verifies each settings change by reading it back. The [profile library](src/model.rs) stores JSON locally. There’s no Python runtime, background service or network account.

The monitor samples status roughly every 22 ms. The board sends game inputs directly over USB without waiting for Studio. See the [firmware timing measurements](https://github.com/Cachaza/esp32-s3-ds3-bridge#latency-while-playing).

## Who made the radio work possible

[h0m3us3r’s original demo](https://www.reddit.com/r/esp32/comments/1wq37xz/got_raw_iq_streaming_out_of_an_esp32s3_at_80_mss/) showed how to get raw radio samples out of the ESP32-S3. [ESPARGOS](https://espargos.net/espsdr/) credits them with the first public disclosure on the S3 and independently developed ESP-SDR. The receiver uses [yu1745’s software Bluetooth implementation](https://github.com/yu1745/esp32s3-classic-bt), built on [NoModem](https://github.com/jonathanmuller/NoModem). [DsHidMini’s motion research](https://github.com/nefarius/DsHidMini/blob/master/docs/MOTION.md) helped me read the controller’s factory calibration.

## Update your receiver

Open [Receiver setup](docs/setup.md) to see the latest compatible DualShock 3 firmware on GitHub. Connect both devices by USB and choose **Check devices**. Studio verifies the download and waits for you to confirm **Install and pair**. After pairing, press PS to play. You can switch input timing from Normal to Beta without reinstalling.

The installer is in beta. Physical installation through Studio still needs testing on each platform. Download a new Studio release to update the app itself.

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
