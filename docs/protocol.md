# USB HID interface version 1

Studio uses shared USB HID access on macOS. No serial port or Bluetooth access is required. Only the matching bridge product is opened. Connecting a second matching bridge prevents automatic selection. Both feature payloads are 32 bytes, excluding their report IDs. Multibyte fields are little-endian. The firmware also accepts zero padding for the 60-byte maximum Windows HID feature payload.

| D3 read/write offset | Meaning |
| --- | --- |
| 0 | Version 1 |
| 1–2, 3–4, 5–6 | Left/right deadzone 0–99, anti-deadzone 0–100, curve 0 linear, 1 precision, 2 quick |
| 7–8 | L2 and R2 thresholds 0–100 |
| 9–11 | Aim 0 off, 1 hold L2, 2 always. Gain 0–200%. Invert 0 or 1 |
| 12–13 | Large motor 0–100%, small motor 0 or 1 |
| 14–29 | Destinations in order Cross, Circle, Square, Triangle, L1, R1, L2, R2, Select, Start, L3, R3, Up, Right, Down, Left. Zero-based. 16 disables |
| 30–31 | Reserved, must be zero |

D4 is read-only. Bytes 0–4 are version, input freshness, raw battery, gyro calibrated and storage state (0 clean, 1 pending, 2 volatile, 3 invalid saved value). Bytes 5–13 and 14–22 carry physical and mapped pad states (LX, LY, RX, RY, L2, R2, hat and a 16-bit button mask). Bytes 23–24 hold signed yaw in sixteenths of a degree per second. Bytes 25–28 count mapped reports. The remainder is reserved.

Status polling follows the measured 22 ms wireless interval. The UI repaints at about 30 Hz when connected and checks for devices twice a second while idle. Settings are reread every second so external changes are visible. A 300 ms debounce coalesces local file writes during editing. These UI intervals are estimates independent of the receiver's game input loop.
