# USB HID interface version 1

Studio uses shared USB HID access on macOS. Only the matching bridge product is opened for live editing. The separate installer uses native serial and a wired DS3. Connecting a second matching bridge prevents automatic selection. The D3, D4 and D9 feature payloads are 32 bytes, excluding their report IDs. Multibyte fields are little-endian. The firmware also accepts zero padding for the 60-byte maximum Windows HID feature payload.

| D3 read/write offset | Meaning |
| --- | --- |
| 0 | Version 1 |
| 1–2, 3–4, 5–6 | Left/right deadzone 0–99, anti-deadzone 0–100, curve 0 linear, 1 precision, 2 quick |
| 7–8 | L2 and R2 thresholds 0–100 |
| 9–11 | Aim 0 off, 1 hold L2, 2 always. Gain 0–200%. Invert 0 or 1 |
| 12–13 | Large motor 0–100%, small motor 0 or 1 |
| 14–29 | Destinations in order Cross, Circle, Square, Triangle, L1, R1, L2, R2, Select, Start, L3, R3, Up, Right, Down, Left. Zero-based. 16 disables |
| 30 | Bits 0–5 select Turbo speed in taps per second. 0 off, 1–10 with extended settings, otherwise 5, 8 or 10. A rate requires D4 byte 31 bit 0. Bit 6 enables variable timing with a nonzero rate and requires D9 byte 2 bit 1. Bit 7 selects physical R2 when set and R1 when clear. Only set it if D9 byte 2 bit 0 is set |
| 31 | Zero without extended settings. Bits 0–1 select hold (0), three taps (1) or five taps (2). Bursts require a nonzero rate. Bits 2–3 select adaptive rumble off (0), physical L1 (1) or L2 (2). Bits 4–5 and 6–7 select left and right stabilization in raw counts (0–3). |

D4 is read-only. Bytes 0–4 are version, input freshness, raw battery, gyro calibrated and storage state (0 clean, 1 pending, 2 volatile, 3 invalid saved value). Bytes 5–13 and 14–22 carry physical and mapped pad states (LX, LY, RX, RY, L2, R2, hat and a 16-bit button mask). Bytes 23–24 hold signed yaw in sixteenths of a degree per second. Bytes 25–28 count mapped reports. Byte 29 is delivery mode (0 legacy, 1 Normal, 2 Beta). Byte 30 reports its storage state (0 saved, 1 pending disconnect, 2 volatile). Byte 31 is a capability mask. Bit 0 advertises Turbo. Bit 1 advertises the PS + trigger shortcut and bit 2 reports whether Turbo is active. Bit 3 advertises extended settings and live rate control. When set, bits 4–7 contain the session rate even while paused. D3 always reports the saved profile rate. Firmware v0.2.1 reports only bit 0 and older receivers report zero. Repeat transitions update the mapped state without increasing the wireless report count.

D9 reads and writes delivery mode. Byte 0 is version 1 and byte 1 is 1 or 2. On GET, byte 2 bit 0 advertises R2 selection in firmware v0.2.5 or newer. Bit 1 advertises variable timing in v0.2.6 or newer. Receivers before v0.2.5 return zero or lack D9. On SET, bytes 2 onward must be zero. Studio requires a live D4 with a supported mode and verifies each write via D4. The receiver saves mode separately from D3, after the radio session ends.

Status polling follows the measured 22 ms wireless interval. The UI repaints at about 30 Hz when connected and checks for devices twice a second while idle. Settings are reread every second so external changes are visible. A 300 ms debounce coalesces local file writes during editing. These UI intervals are estimates independent of the receiver's game input loop.
