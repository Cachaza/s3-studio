# Game profiles

## Use it

1. Plug in the receiver. Leave the DS3 unplugged and press PS. Keep the pad still for about three seconds for gyro calibration. Studio shows Connected when its status report confirms live wireless data.
2. Select Standard, Shooter or Racing, or use **New profile** to copy the current settings. Edits save locally. The green dot identifies settings matching the receiver. Profiles are selected manually, without scanning running games.
3. Choose **Apply to receiver**. Studio reads the profile back. The monitor shows applied output. Move a stick and compare the physical ring with the blue output dot. The monitor stays visible above or beside the settings. It names held buttons and shows L2 and R2 as percentages. On the Triggers tab, compare physical travel with the output the game receives.
4. Hold PS until the lights go out **before removing USB power**. This saves the last applied profile on the receiver. Flash writes occur only after radio and USB shutdown. Removing power while a change is pending loses that change on the board. The local profile remains available. Check the match on reconnect. If storage is unavailable, the receiver applies changes for the session only.

To return to unmodified input, choose Standard, reset that profile and apply. Profile options can copy the receiver’s settings into the selected local profile. Custom profiles can be renamed or deleted. The three starter profiles can be edited and reset. Profiles are saved as profiles.json in the platform configuration directory from the directories crate. A malformed library is left untouched.

## Controls

* **Sticks** — Independent radial deadzones suppress drift. Anti-deadzone sets minimum active output for games with a built-in threshold. Use small steps. Excessive anti-deadzone makes aiming jumpy. Precision squares the remaining travel. Quick uses 1 − (1 − x)². Full corners and direction are preserved.
* **Triggers** — 0% retains analog pressure. Any positive threshold switches the trigger to digital, with full output at that percentage. Keep analog travel for racing.
* **Motion** — Turn horizontally to add yaw to the right stick. Choose physical L2 or continuous activation, direction and sensitivity. At 100%, 90°/s adds full horizontal travel. The DS3 has no vertical gyro axis. Native motion reports remain active, so avoid enabling both in-game gyro aiming and stick conversion.
* **Buttons** — Map each of 16 controls or disable it. PS is reserved. Simultaneous sources combine. Triggers preserve pressure when routed to another trigger. A button mapped to a trigger produces full pressure.
* **R1 Turbo** — Under **Buttons**, choose Off, 5, 8 or 10 taps per second and apply. Hold physical R1 to repeat the button it maps to. Release R1 to stop. If another held button maps to the same output, that output stays down. Turbo defaults to Off and runs on the receiver even after Studio closes. Turn it off and reapply before playing games that prohibit automated input. Games can limit how often an action occurs.
* **Mid-game shortcut** — With firmware v0.2.2 or newer and a rate applied, hold **PS** and tap **R1** to pause or resume Turbo. Let go of R1 before using it again. LED 1 indicates the connection and LED 2 indicates active Turbo. A solo PS tap goes through on release. Long-press PS to turn off as usual. The shortcut leaves the saved profile alone. Reconnecting or applying a profile restores its configured setting. To keep Turbo off across sessions, apply **Off**.
* **Rumble** — Scale the large motor and enable or disable the binary small motor. To mute both, use 0% and turn off the small motor.
* **Battery** — The DS3 reports coarse charge bands. Approximate values follow Linux hid-sony. Unknown or charging states have no numeric estimate.

Shooter and Racing are editable suggestions. Shooter uses 8% and 5% deadzones, a precision right stick, 12% trigger thresholds, L2 yaw assist at 45% and reduced rumble. Racing uses 6% deadzones, precision steering, analog triggers and 75% large-motor strength. These are starting points, not measured optimum values.

R1 Turbo requires Studio and receiver firmware v0.2.1 or later. Existing profiles load with Turbo off. The older Studio app cannot read a receiver profile with Turbo enabled. Turn Turbo off and apply with the newer app before switching back.
