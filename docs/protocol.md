# USB HID interface version 1

Studio uses shared USB HID access on macOS. Only the matching bridge product is opened for live editing. The separate installer uses native serial and a wired DS3. Feature 12 bytes 0–5 identify the board by its Bluetooth address in reverse order. Studio refuses duplicate addresses. With multiple boards at discovery it waits for an explicit choice. A second board appearing during automatic selection pauses editing until you choose a receiver. An explicit selection stays bound to its board. The D3, D4 and D9 feature payloads are 32 bytes, excluding their report IDs. Multibyte fields are little-endian. The firmware also accepts zero padding for the 60-byte maximum Windows HID feature payload.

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

## Live link diagnostics (read-only)

While the wireless controller is live and no settings write is in flight, Studio optionally reads existing firmware diagnostic feature reports without triggering any RF traffic:

* **D7** (60 bytes): three 20-byte `radio_sample_t` entries (`id`, `first_us`, `accepted_us`, `slot_to_first_us`, `first_type`, `fragments`, `controls_us`). Polled every 250 ms for the compact summary and every 66 ms when details are expanded (matching the 3-entry ring at ~22.5 ms/report). Actual report rate uses `Δid / Δaccepted_us` over a 3 s window so skipped poll samples do not bias the rate; interval jitter (`p95(|Δt - median|)`) uses strictly consecutive report IDs (`id_b == id_a + 1`) so polling gaps never appear as wireless jitter.
* **D0** (60 bytes) and **D1** (12 bytes): polled every 500 ms (or 250 ms when details are expanded, matching the firmware's 250 ms stats refresh) for baseband CRC/weak-symbol retry counts (`D0` word 14), late radio replies (`D1` word 0) and chip temperature (`D1` word 2). All reads use 61-byte feature buffers for Windows compatibility and back off cleanly if a firmware omits any optional report, falling back to `D4`'s `MAPPED` count for rate when `D7` is absent.

The diagnostic thresholds are estimates for the measured 44.4 Hz pad. A three-second window usually spans 133 reports. Refreshing D7 every three 22 ms monitor ticks in the expanded view covers approximately the three stored samples. USB scheduling can still leave holes. Studio excludes those holes from the jitter calculation. The compact view samples less often to limit USB traffic. After three consecutive failed feature reads, Studio stops polling that feature for this session. This permits a transient failure and a retry before backing off. D4 remains available for an approximate report rate based on the Mac's clock.

## Onboard profiles in v0.3.0 development builds

D9 GET byte 2 bit 2 advertises DA and DB. Never send these writes without that bit. A receiver with this capability still reads D3 as the active base profile. It accepts a legacy D3 write only if the active extension is at its defaults.

DA and DB each carry 60 bytes plus report ID, within the existing maximum feature size. Byte 0 is 1. Byte 1 is the zero-based slot (0–2). Bytes 6–9 are the little-endian settings revision. Unused payload bytes must be zero.

* GET DA or DB reads the active slot. Byte 2 is the occupied slot bitmask, byte 3 shows whether Shift is held, and bytes 4–5 contain the physical toggle latches. Read DA alongside D4 and fetch DB on revision changes. Discard a pair if the revision or slot changed during the reads.
* SET DA stages the base. SET DB completes the edit and activates the destination. Both headers must match, with the current revision and the same four-byte transaction tag in bytes 2–5. Studio uses CRC32 over the base followed by the extension to distinguish concurrent edits. The receiver compares tags for equality. It validates both payloads before activating either. A slot change or mismatched second write discards the staged edit. Read both pages back to verify.
* DA bytes 10–41 contain the original 32-byte D3 payload. DB carries the following extension. Percentages use integer steps.

| DB bytes | Meaning |
| --- | --- |
| 10–11 | Toggle source mask, limited to bits 0–5 and 8–11 |
| 12 | Shift source, same allowed buttons or 16 for off |
| 13–28 | Shift destinations, same order as the base map |
| 29–30 | L2 and R2 second-stage percentages, zero for off |
| 31–32 | Additional output destinations, 0–15 |
| 33–34 | L2 and R2 reset distances, zero for off |
| 35–38, 39–42, 43–46 | Center, minimum and maximum for LX, LY, RX, RY |
| 47 | Shortcut rumble, 0 or 1 |

A toggle cannot be the Shift source. R1 Turbo reserves R1. R2 Turbo excludes both R2 trigger options. Second stages must exceed the corresponding hair threshold. Quick reset requires a nonzero threshold. Every center must fall strictly inside its axis range.

The receiver stores all three slots and the active index in one NVS blob on disconnect. An existing v0.2 profile becomes slot 1 on first load. The old record is retained for rollback. Downgrading restores the old record and ignores subsequent slot edits. On upgrading again, a saved bank takes precedence over that legacy record.

## Slot management

D9 GET byte 2 bit 3 enables DC and named DA writes. With this bit, DA SET byte 42 may be 1, followed by a 16-byte name and a final zero. Studio computes the shared transaction tag over the full DA and DB payloads after their ten-byte headers for named writes. A legacy write removes the overwritten name. Names are UTF-8, padded with zeroes, with no control characters.

DC GET uses the DA GET header. Bytes 10–25, 26–41 and 42–57 hold three names. Bytes 58–59 are zero. Read DC on revision changes and check agreement with DA and DB.

DC SET is 60 bytes. Bytes 0–3 are version 1, operation, source and destination. Use zero-based indices. Bytes 6–9 carry the observed little-endian revision. The operations are 1 rename (name at 10–25), 2 swap, 3 copy into an empty slot, 4 clear and 5 activate. Only swap and copy use a destination. All unused bytes are zero. Verify DC readback against the predicted active slot, mask, names and revision increment. A mismatched revision invalidates pending edits.
