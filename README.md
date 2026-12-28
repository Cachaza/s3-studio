# S3 Studio

**Make your DualShock 3 feel right for every game.** Set hair triggers for a shooter, keep full throttle control for racing and see what your sticks are doing in real time.

[**Download S3 Studio**](https://github.com/Cachaza/s3-studio/releases/latest) · [Build the ESP32-S3 receiver](https://github.com/Cachaza/esp32-s3-ds3-bridge/blob/main/docs/setup.md) · [Profile guide](docs/profiles.md)

Studio saves your setup to the [wireless receiver](https://github.com/Cachaza/esp32-s3-ds3-bridge). Close the app and get back to your game. The board handles every input.

[![S3 Studio showing the Shooter profile. A 12% squeeze of R2 produces 100% output.](docs/hair-trigger.png)](docs/hair-trigger.png)

*One light squeeze, one full press. Studio is replaying [a real wireless input](docs/results.log) where R2 reached 31 out of 255 and the receiver sent 255.*

## Pick a starting point

| Profile | What you get |
| --- | --- |
| **Standard** | Original stick response, full trigger travel and rumble. |
| **Shooter** | Hair triggers at 12%, finer control near the center of the right stick and lighter rumble. |
| **Racing** | Finer steering near center and the full range of both triggers for throttle and braking. |

Choose **New profile** to copy a preset and make it your own. Remap buttons, tune each stick independently and set rumble strength. The monitor shows held buttons, trigger pressure and battery level.

## Hold R1 to repeat a button

**R1 Turbo is off by default** for every preset and existing profile. With Studio and [receiver firmware](https://github.com/Cachaza/esp32-s3-ds3-bridge/releases/latest) v0.2.1 or later, open **Buttons → R1 Turbo**, choose 5, 8 or 10 taps per second and select **Apply to receiver**. Hold R1 to repeat its mapped button and release it to stop. The receiver keeps your choice when you close Studio. Choose **Off** and apply again to restore normal input.

**Pause or resume mid-game.** With a rate applied and firmware v0.2.2 or later, hold **PS** and tap **R1**. LED 1 stays on for the connection. LED 2 lights when Turbo is active. Studio shows the live state under **Buttons**. The rate stays saved across sessions. Reconnecting or applying a profile clears a temporary pause.

Use Turbo only where the game allows repeated inputs. The game controls how often an action can occur.

## Try it with your controller

First time here? [Install the receiver firmware and pair your DS3](docs/setup.md) with the new beta installer.

1. **Connect.** Plug in your [paired ESP32-S3 receiver](https://github.com/Cachaza/esp32-s3-ds3-bridge/blob/main/docs/setup.md) and press **PS** on the wireless pad. Studio needs the receiver. A DS3 plugged directly into the computer won’t appear in the monitor.
2. **Try the triggers.** Select **Shooter → Triggers** and choose **Apply to receiver**. Slowly squeeze R2. Watch the output jump to 100% as you cross the threshold. Switch to **Racing** and apply again to see the two bars move together.
3. **Check for drift.** Open **Sticks** and let go. The ring shows the physical stick. The blue dot shows what the game receives. If the dot wanders at rest, increase the deadzone a little, apply and check again.
4. **Save your setup.** Apply your favorite profile. When you’re done playing, hold PS until the lights go out before unplugging the receiver. The board saves the active settings and your other profiles stay on the computer.

The Shooter preset also enables horizontal gyro aiming while you hold L2. Select **Motion → Off** and apply to keep the trigger and stick settings without motion input.

## Downloads and tests

| Download | Earlier hardware and app tests (v0.1.0) |
| --- | --- |
| [macOS · Apple Silicon](https://github.com/Cachaza/s3-studio/releases/latest/download/S3-Studio-macOS-arm64.zip) | Live wireless DS3 and Apple Game Controller together. Ad-hoc signed, no notarization. |
| [Windows · x64](https://github.com/Cachaza/s3-studio/releases/latest/download/S3-Studio-Windows-x64.zip) | [Window opened under Wine](docs/windows.log). Unsigned. Native hardware testing pending. |
| [Linux · x64](https://github.com/Cachaza/s3-studio/releases/latest/download/S3-Studio-Linux-x64.zip) | [Window opened on Debian under Xvfb](docs/linux.log). Physical USB testing pending. |

[All downloads](https://github.com/Cachaza/s3-studio/releases/latest) · [Controller test results](docs/results.log)

## How it works

The [interface](src/views.rs) uses egui. A [Rust worker](src/device.rs) talks to the receiver through hidapi and verifies each settings change by reading it back. The [profile library](src/model.rs) stores JSON locally. There’s no Python runtime, background service or network account.

The monitor samples status roughly every 22 ms. The board sends game inputs directly over USB without waiting for Studio. See the [firmware timing measurements](https://github.com/Cachaza/esp32-s3-ds3-bridge#latency-while-playing).

## Who made the radio work possible

[h0m3us3r’s original demo](https://www.reddit.com/r/esp32/comments/1wq37xz/got_raw_iq_streaming_out_of_an_esp32s3_at_80_mss/) showed how to get raw radio samples out of the ESP32-S3. [ESPARGOS](https://espargos.net/espsdr/) credits them with the first public disclosure on the S3 and independently developed ESP-SDR. The receiver uses [yu1745’s software Bluetooth implementation](https://github.com/yu1745/esp32s3-classic-bt), built on [NoModem](https://github.com/jonathanmuller/NoModem). [DsHidMini’s motion research](https://github.com/nefarius/DsHidMini/blob/master/docs/MOTION.md) helped me read the controller’s factory calibration.

## Update your receiver

Open [Receiver setup](docs/setup.md) to see the latest compatible DualShock 3 firmware on GitHub. Connect both devices by USB and choose **Check devices**. Studio verifies the download and waits for you to confirm **Install and pair**. After pairing, press PS to play. You can switch input timing from Normal to Beta without reinstalling.

The installer is in beta and still needs a physical test on each platform. The earlier v0.1.0 app only edits profiles. Download the new app once to get firmware updates.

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
