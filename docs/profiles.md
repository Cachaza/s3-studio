# Game profiles

## Use it

1. Plug in the receiver. Leave the DS3 unplugged and press PS. Keep the pad still for about three seconds for gyro calibration. Studio shows Connected when its status report confirms live wireless data.
2. Select Standard, Shooter or Racing, or use **New profile** to copy the current settings. Edits save locally. The green dot identifies settings matching the receiver. Profiles are selected manually, without scanning running games.
3. Choose **Apply to slot** on a v0.3 receiver or **Apply to receiver** on older firmware. Studio reads the profile back. The monitor shows applied output. Move a stick and compare the physical ring with the blue output dot. The monitor stays visible above or beside the settings. It names held buttons and shows L2 and R2 as percentages. On the Triggers tab, compare physical travel with the output the game receives.
4. Hold PS until the lights go out **before removing USB power**. This saves the last applied profile on the receiver. Flash writes occur only after radio and USB shutdown. Removing power while a change is pending loses that change on the board. The local profile remains available. Check the match on reconnect. If storage is unavailable, the receiver applies changes for the session only.

To return to unmodified input, choose Standard, reset that profile and apply. Profile options can copy the receiver’s settings into the selected local profile. Custom profiles can be renamed or deleted. The three starter profiles can be edited and reset. Studio reads the old `profiles.json` until the first edit, then saves to `profiles-v3.json` in the same configuration directory. Older Studio versions continue using the old file. Changes do not sync between versions. A malformed library is left untouched.

## Try the v0.3.0 development builds

The new controls need both development branches. The published v0.2.6 installer still installs released firmware. You can try the Studio editors offline. Nothing changes on a connected pad until you apply a profile.

### Take three profiles with you

Open **Quick guide → Profiles** in the sidebar. **F1** toggles the guide, which opens automatically on first launch for new users. With one slot in use, click **Add a second profile to switch in game** under the controller monitor. Choose a local profile, open the suggested empty slot in the editor and review the settings. Nothing changes on the receiver until you choose **Apply to slot**.

You can also choose a local profile and pick a destination in the **Slot** menu next to **Profile options**. Applying activates that slot immediately. Once two slots have settings, hold **PS** and tap **Left** or **Right** on the D-pad to switch. Release the D-pad between taps. Empty slots are skipped. This works with Studio closed.

Studio asks before replacing different settings in an occupied slot. The monitor shows the active slot. Your local draft stays selected when you switch on the controller. Use **Profile options → Load receiver settings** to copy the active slot into the selected local profile. Power off the pad before disconnecting USB to save the bank. Slot changes reset temporary Turbo adjustments and toggles. If you downgrade to v0.2, the old receiver profile returns. A later upgrade restores the slot bank, ignoring edits made on v0.2. When shortcuts are available, a short solo PS press reaches the game on release.

### Manage slots and share profiles

Open **Profile manager**. On a receiver with slot management, **Manage** lets you rename, activate, move, swap, copy or clear a slot. Review the action and confirm it. A copy needs an empty destination. Clearing the active slot selects the first remaining profile. You can’t clear the last profile. Any receiver edit resets held toggles and temporary Turbo changes. Turn off the controller before unplugging the receiver to save.

Names have 16 bytes of space on the receiver. Applying a local profile uses the part of its name that fits, keeping whole UTF-8 characters. Rename a slot to set a shorter label. When you switch, the Mac overlay shows the slot and its name if available, even with Turbo off. The first v0.3 firmware supports switching and slot numbers but lacks name storage and management commands.

**Share a profile** saves a JSON file in Downloads or copies the same text to the clipboard. It includes the selected local profile and its calibration. Check the name before sharing. Receiver addresses, pairing backups and other profiles stay private. To share settings that exist only on the receiver, first create a new local profile, activate the desired slot and use **Profile options → Load receiver settings**.

Drop a file into the manager or paste the JSON, then choose **Import and review**. Studio adds a local copy with a unique name. Check stick calibration and mappings on your own pad before applying the copy.

### Choose a receiver

For a second player, use another S3 and DS3. Install and pair one set at a time. Start both controllers and use **Profile manager → Find receivers**. Choose the board by its Bluetooth address. The monitor, edits and Mac overlay follow that board. If you connect another pad later, choose **Find receivers** again. If a second receiver appears after Studio selected the first one automatically, Studio pauses edits until you choose a board. An explicit selection stays in effect until you change it or quit Studio. The installer still requires a single setup target.

In a simulated USB session, Studio paused when a second board arrived, sent a timing change only to the selected board and waited for that board after it disconnected. It reconnected when the board returned, even with the other one unavailable. Two-player gameplay on real hardware is unverified. Three slots hold settings for one pad.

### Compare physical input and game output

Amber marks show physical controls. Blue shows what the receiver sends. A pin marks a toggled button that is still held. The monitor follows the applied profile. Trigger previews use the draft so you can test thresholds before applying.

* **Buttons → Toggle.** Click **Hold** beside a face button, bumper, stick click, Select or Start. Tap once to hold its output and again to release. Applying a profile or losing the connection clears held toggles.
* **Buttons → Shift layer.** Choose a modifier, then edit **Shift**. Its map starts as a copy of **Base**. The modifier is reserved while enabled. Held and toggled buttons follow the current layer. Turning Shift off clears the alternate map.
* **Triggers → Full-press action.** Add a second output at a deeper squeeze. For example, keep normal analog throttle and add Cross near the end. The second action ends when travel falls below its own threshold.
* **Triggers → Quick reset.** Set a hair-trigger threshold first. With a 10% reset, backing off by ten percentage points releases the trigger even above its threshold. Squeeze by ten points from the low point to press again. Returning below the threshold starts a new press cycle.
* **Sticks → Calibrate.** Release both sticks, then sweep both around the rims until every direction fills. Review the measured centers and travel before choosing **Use calibration**. **Clear** restores the original axis ranges. Calibration applies per profile.
* **Rumble.** Enable shortcut notifications to get a short small-motor pulse after switching to this slot or changing Turbo speed or pause state. This opt-in pulse is separate from game rumble strength.

## Controls

* **Sticks** — Independent radial deadzones suppress drift. Anti-deadzone sets minimum active output for games with a built-in threshold. Use small steps. Excessive anti-deadzone makes aiming jumpy. Precision squares the remaining travel. Quick uses 1 − (1 − x)². Full corners and direction are preserved.
* **Triggers** — 0% retains analog pressure. Any positive threshold switches the trigger to digital, with full output at that percentage. Keep analog travel for racing.
* **Motion** — Turn horizontally to add yaw to the right stick. Choose physical L2 or continuous activation, direction and sensitivity. At 100%, 90°/s adds full horizontal travel. The DS3 has no vertical gyro axis. Native motion reports remain active, so avoid enabling both in-game gyro aiming and stick conversion.
* **Buttons** — Map each of 16 controls or disable it. PS is reserved. Simultaneous sources combine. Triggers preserve pressure when routed to another trigger. A button mapped to a trigger produces full pressure.
* **Turbo** — Open **Turbo → Trigger button** (under **Buttons** in v0.2.x) and choose the physical **R1** or **R2**. Pick a rate of 1–10 taps per second and select **Apply to receiver**. Existing profiles keep R1. In Hold mode the chosen button repeats until released. Remapping still determines what the game receives. If a second button maps to the same output, holding it keeps the output down. Turbo defaults to Off. Use only where allowed.
* **R2 pressure** — With R2 selected, active Turbo uses the R2 hair-trigger threshold if set, otherwise the controller’s digital R2 press. It sends full presses with zero pressure between them. Pause or disable Turbo for normal trigger travel, including any hair-trigger setting. R1 stays independent.
* **Mid-game shortcut** — With a rate applied, hold **PS** and tap the chosen trigger to pause or resume. Use PS + R1 for R1 or PS + R2 for R2. Release the trigger before using it again. LED 1 indicates the connection and LED 2 indicates active Turbo. A short PS tap goes through on release. Long-press PS to power off. Apply **Off** to keep Turbo off across sessions.
* **Live speed** — Hold PS and tap D-pad Up or Down to change speed by one tap per second. Center the D-pad between taps. You can adjust the rate while paused. The Turbo tab shows the live rate. The dropdown sets the saved rate. Reconnecting or applying the profile restores the saved rate.
* **Check the rate** — On firmware v0.2.4 or newer with a rate configured, hold PS for half a second and release. A quick tap still sends PS to the game. The controller shows the rate for about 1.5 seconds after a query or speed adjustment. Add the lit numbers, so 3 + 4 means 7 Hz and all four mean 10 Hz. When the preview ends, LED 1 and LED 2 return to their connection and Turbo roles.
* **Mac overlay** — Keep Studio v0.2.4 or newer open or minimized. Look near the top center of the screen containing the pointer when you connect, change rate, check speed, pause or resume. The number is the receiver’s current setting, not a measurement of in-game shots. Some full-screen games may cover the overlay. The LEDs work independently of Studio on all platforms.
* **Vary timing** — Choose a rate, check **Vary timing** and apply. The first press is immediate. Later gaps can vary by up to 8% around the average, about 115–135 ms at 8 taps/s. This works with Hold, bursts and live speed changes. Short bursts can finish slightly earlier or later. Fixed timing is the default. Use Studio and receiver v0.2.6 or newer. Uncheck and apply before downgrading.
* **Burst** — With a rate selected, choose **3 taps** or **5 taps**. Tap the chosen trigger once for one burst. It continues after release. At a fixed 1 Hz, five presses take 4.5 seconds to finish. Press PS to cancel. Release the trigger and press again after the burst ends to start another. A held button never starts a second burst.
* **Stabilization** — Under **Sticks**, start at 1 on the stick that jitters. Each axis holds its last accepted value until movement exceeds the selected number of raw steps. Center and full travel pass immediately. Higher settings can hide intentional small movements.
* **Adaptive rumble** — Under **Rumble**, pick your physical aim button, L1 or L2. Holding it halves the large motor command and mutes the small motor. Release it to restore normal strength. If L1 is a toggle, rumble stays reduced until you tap it again. This needs a game that sends vibration.
* **Rumble** — Scale the large motor and enable or disable the binary small motor. To mute both, use 0% and turn off the small motor.
* **Battery** — The DS3 reports coarse charge bands. Approximate values follow Linux hid-sony. Unknown or charging states have no numeric estimate.

Shooter and Racing are editable suggestions. Shooter uses 8% and 5% deadzones, a precision right stick, 12% trigger thresholds, L2 yaw assist at 45% and reduced rumble. Racing uses 6% deadzones, precision steering, analog triggers and 75% large-motor strength. These are starting points, not measured optimum values.

R2 selection requires both Studio and receiver firmware v0.2.5 or later. Switch back to R1 and apply before downgrading. Use Studio and receiver v0.2.3 or later for the full range of rates, burst, adaptive rumble and stabilization. New options default to off. Earlier Turbo firmware supports only 5, 8 and 10 taps per second. Before downgrading, turn off the new options and apply a supported rate or Off. Older apps may be unable to read the profile.
