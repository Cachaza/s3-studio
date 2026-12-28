//! Offline help. Navigation may prepare a draft. Only the editor can Apply it.
use crate::{device::Snapshot, model::Library, pad, views::*};
use eframe::egui::*;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Page {
    Connect,
    Profiles,
    Controls,
    Shortcuts,
}
use Page::*;

const PAGES: [(Page, &str); 4] = [
    (Connect, "Connect"),
    (Profiles, "Profiles"),
    (Controls, "Controls"),
    (Shortcuts, "Shortcuts"),
];

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Open(Page),
    Close,
    Setup,
    Edit(usize),
    Prepare { profile: usize, slot: u8 },
}

// Existing installations already have a library. A new user may finish
// onboarding without ever changing a profile, so remember dismissal separately.
fn first_run(path: &Path) -> bool {
    !path.exists()
        && !path.with_file_name("profiles.json").exists()
        && !path.with_file_name("guide-seen").exists()
}

pub fn welcome() -> Option<Page> {
    Library::path()
        .ok()
        .filter(|p| first_run(p))
        .map(|_| Connect)
}

pub fn dismiss() {
    if let Ok(path) = Library::path() {
        if first_run(&path) {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir)
                    .and_then(|_| std::fs::write(dir.join("guide-seen"), b""));
            }
        }
    }
}

pub fn start(s: &Snapshot) -> Page {
    if !s.live() {
        Connect
    } else if s.turbo_caps & 4 != 0 && s.occupied.count_ones() == 1 {
        Profiles
    } else {
        Shortcuts
    }
}

pub fn slot_hint(s: &Snapshot) -> Option<&'static str> {
    if !s.live() || s.turbo_caps & 4 == 0 {
        None
    } else if s.occupied.count_ones() < 2 {
        Some("Add a second profile to switch in game")
    } else {
        Some("Switch profiles with PS + D-pad Left or Right")
    }
}

fn next_slot(s: &Snapshot) -> Option<u8> {
    if !s.live() || s.turbo_caps & 4 == 0 {
        return None;
    }
    (0..3).find(|n| s.occupied & (1 << n) == 0)
}

fn step(ui: &mut Ui, heading: &str, body: &str) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        ui.label(txt(heading, 16., INK).strong());
        note(ui, body);
    });
}

fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        Button::new(txt(label, 15., WHITE).strong())
            .fill(BLUE)
            .stroke(Stroke::NONE)
            .corner_radius(8)
            .min_size(vec2(110., 36.)),
    )
    .clicked()
}

fn connect(ui: &mut Ui, s: &Snapshot, action: &mut Option<Action>) {
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        title(ui, "First time here?");
        step(
            ui,
            "1   Connect both USB cables",
            "Connect a blank ESP32-S3 or an existing receiver through its native USB data port. Plug your DualShock 3 directly into the computer.",
        );
        step(
            ui,
            "2   Pair once",
            "In Receiver setup, choose Check devices. Verify both devices before you choose Install and pair. This replaces the controller’s saved host. Keep the backups.",
        );
        step(
            ui,
            "3   Play wirelessly",
            "Unplug only the controller. Press PS and keep it still for three seconds. Start your game when LED 1 stays on.",
        );
        if !s.live() {
            if !env!("CARGO_PKG_VERSION_PRE").is_empty() {
                note(ui, "Setup lists published Stable and Beta versions. Keep your development build if the listed versions lack the features you use.");
            }
            if primary(ui, "Open receiver setup") {
                *action = Some(Action::Setup);
            }
        }
        if ui.button("Learn about profiles").clicked() {
            *action = Some(Action::Open(Profiles));
        }
        let ui = &mut cols[1];
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            title(ui, if s.live() { "Controller connected" } else { "Already paired?" });
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(w, w * pad::SIZE.y / pad::SIZE.x), Sense::hover());
            pad::draw(ui.painter(), r, s);
            note(
                ui,
                if s.live() {
                    "Move a stick or tap Cross. Amber shows what you press. Blue shows what the game gets."
                } else {
                    "Leave the receiver plugged in. Press PS on the wireless pad. Skip installation if you’ve already paired it."
                },
            );
        });
    });
}

fn profiles(ui: &mut Ui, s: &Snapshot, lib: &Library, readonly: bool, action: &mut Option<Action>) {
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        title(ui, "Switch while you play");
        step(ui, "1   Pick a local profile", "Choose a profile on this computer. The green dot in the sidebar marks settings that match the receiver.");
        step(
            ui,
            "2   Fill a second slot",
            "Open the slot menu beside Profile options. Pick an empty slot and choose Apply to slot. This activates the profile immediately.",
        );
        step(
            ui,
            "3   Hold PS and tap Left or Right",
            "Use the D-pad and let it return to center between taps. Empty slots are skipped. The shortcut works with Studio closed.",
        );
        step(ui, "Save before unplugging", "Hold PS until the lights go out. Leave USB connected while the receiver saves.");
        step(ui,"Profile manager","Rename or rearrange slots on supported receivers. Export a file to share, or import a copy to review. On Mac, keep Studio open to see the slot when you switch.");
        let ui = &mut cols[1];
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            title(ui, "On your receiver");
            if !s.live() {
                note(ui, "Press PS to see your three slots. The sidebar lists local profiles even when your pad is off.");
                return;
            }
            if s.turbo_caps & 4 == 0 {
                note(ui, "This firmware supports one active profile. Switching requires Studio and receiver firmware v0.3.0 or later.");
                return;
            }
            for n in 0..3 {
                let (state, color) = if n == s.slot {
                    ("Active", BLUE)
                } else if s.occupied & (1 << n) != 0 {
                    ("In use", INK)
                } else {
                    ("Empty", MUTE)
                };
                ui.horizontal(|ui| {
                    ui.label(txt(format!("Slot {}", n + 1), 15., INK));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(txt(state, 15., color).strong());
                    });
                });
                ui.separator();
            }
            if s.occupied.count_ones() == 1 {
                note(ui, "One slot is in use. Add another to enable the shortcut.");
            } else {
                note(ui, "Try PS + Left or Right now. The active slot above follows your controller.");
            }
            if let Some(slot) = next_slot(s).filter(|_| !readonly && !s.applying) {
                ui.add_space(3.);
                ui.label("Prepare a local profile");
                // Leave the selected draft alone until the user opens the editor.
                let id = ui.id().with(("guide profile", s.slot, s.occupied));
                let mut index = ui
                    .data(|d| d.get_temp::<usize>(id))
                    .filter(|&i| i < lib.profiles.len())
                    .unwrap_or_else(|| lib.profiles.iter().position(|p| Some(p.settings) != s.active).unwrap_or(lib.index));
                ComboBox::from_id_salt(id).width(ui.available_width()).selected_text(&lib.profiles[index].name).show_ui(ui, |ui| {
                    for (i, p) in lib.profiles.iter().enumerate() {
                        ui.selectable_value(&mut index, i, &p.name);
                    }
                });
                ui.data_mut(|d| d.insert_temp(id, index));
                if primary(ui, &format!("Open slot {} in editor", slot + 1)) {
                    *action = Some(Action::Prepare { profile: index, slot });
                }
                note(ui, "Review the settings, then choose Apply to slot to send them.");
            }
            if s.data[4] == 2 {
                note(ui, "Storage unavailable. Changes last for this session only.");
            } else if s.data[4] == 1 {
                note(ui, "Save pending. Power off the pad before disconnecting USB.");
            }
        });
    });
}

pub const TABS: [&str; 6] = ["Sticks", "Triggers", "Motion", "Buttons", "Rumble", "Turbo"];
const DETAILS: [&str; 6] = [
    "Calibrate center and travel. Adjust deadzones for drift, response curves for sensitivity and stabilization for small shakes.",
    "Set when a squeeze counts. Add a second action deeper in the pull or use quick reset to release as you ease off.",
    "Use the controller’s rotation for horizontal aiming. Keep it still for three seconds after connecting.",
    "Remap controls, click Hold to toggle a button, or hold a Shift button for a second layout.",
    "Set motor strength, soften rumble while aiming or enable a pulse when switching profiles or changing Turbo.",
    "Choose R1 or R2, a repeat rate and hold or burst behavior. Use repeated inputs only where allowed.",
];

fn controls(ui: &mut Ui, action: &mut Option<Action>) {
    title(ui, "What would you like to change?");
    note(ui, "Open a tab to edit your local profile. The controller monitor always shows the applied settings.");
    for (i, name) in TABS.iter().enumerate() {
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .add(
                    Button::new(txt(*name, 15., BLUE))
                        .fill(SKY)
                        .min_size(vec2(112., 34.)),
                )
                .clicked()
            {
                *action = Some(Action::Edit(i));
            }
            ui.add(Label::new(txt(DETAILS[i], 15., INK)).wrap());
        });
    }
}

fn shortcuts(ui: &mut Ui, s: &Snapshot) {
    let trigger = s.active.map_or("R1 or R2", |p| {
        if p.turbo_hz == 0 {
            "R1 or R2"
        } else {
            p.turbo_button.label()
        }
    });
    title(ui, "Controller shortcuts");
    note(
        ui,
        "Hold PS first, then tap the second button. Use the D-pad for directions.",
    );
    if let Some((hz, on)) = s.turbo_state() {
        let state = if on { "active" } else { "paused" };
        ui.label(txt(
            format!("{trigger} Turbo · {hz} Hz · {state}"),
            15.,
            BLUE,
        ));
    }
    for (key, description) in [
        ("Tap PS".into(), "Connect a paired controller. When connected, a short tap sends PS to the game."),
        ("PS + Left or Right".into(), "Switch profiles with the D-pad. Save at least two slots on a v0.3 receiver first."),
        (format!("PS + {trigger}"), "Pause or resume Turbo on the configured trigger. Set a rate in Turbo first."),
        ("PS + Up or Down".into(), "Change Turbo by one tap per second for this session. Release the D-pad between taps."),
        (
            "Hold PS briefly".into(),
            "With Turbo configured, hold for half a second to check the rate. Add the lit LED numbers. On Mac, keep Studio open to see the overlay.",
        ),
        ("Hold PS to power off".into(), "Disconnect and save pending changes. Leave the receiver plugged in."),
    ] {
        ui.separator();
        ui.horizontal(|ui| {
            ui.allocate_ui(vec2(176., 26.), |ui| {
                ui.set_width(176.);
                ui.label(txt(key, 15., BLUE).strong());
            });
            ui.add(Label::new(txt(description, 15., INK)).wrap());
        });
    }
    note(
        ui,
        "Switching profiles clears toggled buttons and restores the new profile’s saved Turbo rate. LED 1 normally means connected. LED 2 means Turbo is active.",
    );
}

pub fn show(
    ctx: &Context,
    page: Page,
    s: &Snapshot,
    lib: &Library,
    readonly: bool,
) -> Option<Action> {
    let mut action = None;
    CentralPanel::default()
        .frame(
            Frame::new()
                .fill(BG)
                .inner_margin(Margin::symmetric(28, 24)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(txt("Quick guide", 28., INK).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Back to editor").clicked() {
                        action = Some(Action::Close);
                    }
                });
            });
            ui.add_space(4.);
            ui.horizontal(|ui| {
                for (p, name) in PAGES {
                    if ui
                        .selectable_label(
                            page == p,
                            txt(name, 15., if page == p { WHITE } else { INK }),
                        )
                        .clicked()
                    {
                        action = Some(Action::Open(p));
                    }
                }
            });
            ui.separator();
            ui.add_space(3.);
            ScrollArea::vertical().id_salt(page).show(ui, |ui| {
                ui.set_width(ui.available_width());
                match page {
                    Connect => connect(ui, s, &mut action),
                    Profiles => profiles(ui, s, lib, readonly, &mut action),
                    Controls => controls(ui, &mut action),
                    Shortcuts => shortcuts(ui, s),
                }
            });
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Settings;

    fn receiver(occupied: u8) -> Snapshot {
        let mut s = Snapshot {
            active: Some(Library::default().profiles[1].settings),
            occupied,
            turbo_caps: 7,
            ..Default::default()
        };
        s.data[1] = 1;
        s
    }

    #[test]
    fn welcome_is_only_for_a_new_library() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profiles-v3.json");
        assert!(first_run(&path));
        for file in ["profiles-v3.json", "profiles.json", "guide-seen"] {
            let file = dir.path().join(file);
            std::fs::write(&file, b"").unwrap();
            assert!(!first_run(&path));
            std::fs::remove_file(file).unwrap();
        }
    }

    #[test]
    fn tips_follow_the_live_receiver() {
        let mut s = receiver(1);
        assert_eq!(start(&s), Profiles);
        assert!(slot_hint(&s).unwrap().contains("second"));
        assert_eq!(next_slot(&s), Some(1));
        s.occupied = 5;
        assert_eq!(start(&s), Shortcuts);
        assert!(slot_hint(&s).unwrap().contains("Left or Right"));
        assert_eq!(next_slot(&s), Some(1));
        s.occupied = 7;
        assert_eq!(next_slot(&s), None);
        s.occupied = 1;
        s.turbo_caps = 3;
        assert!(slot_hint(&s).is_none() && next_slot(&s).is_none());
        s.data[1] = 0;
        s.turbo_caps = 7;
        assert_eq!(start(&s), Connect);
        assert!(slot_hint(&s).is_none() && next_slot(&s).is_none());
    }

    // Exercise guide links at the minimum editor width with real egui events.
    fn click(page: Page, s: &Snapshot, label: &str) -> Option<Action> {
        let ctx = Context::default();
        theme(&ctx);
        let lib = Library::default();
        let mut result = None;
        let mut frame = |events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(980. - 212., 590.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    if let Some(action) = show(ctx, page, s, &lib, false) {
                        result = Some(action);
                    }
                },
            )
        };
        frame(vec![]);
        let pos = frame(vec![]).shapes.iter().find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect().center()),
            _ => None,
        })?;
        for pressed in [true, false] {
            frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        result
    }

    #[test]
    fn guide_prepares_an_empty_slot_without_applying() {
        let mut s = receiver(1);
        assert_eq!(
            click(Profiles, &s, "Open slot 2 in editor"),
            Some(Action::Prepare {
                profile: 0,
                slot: 1
            })
        );
        s.active = Some(Settings::default());
        assert_eq!(
            click(Profiles, &s, "Open slot 2 in editor"),
            Some(Action::Prepare {
                profile: 1,
                slot: 1
            })
        );
        assert_eq!(click(Profiles, &receiver(7), "Open slot 2 in editor"), None);
        assert_eq!(
            click(Connect, &Snapshot::default(), "Open receiver setup"),
            Some(Action::Setup)
        );
        assert_eq!(click(Connect, &s, "Profiles"), Some(Action::Open(Profiles)));
        assert_eq!(click(Shortcuts, &s, "Back to editor"), Some(Action::Close));
        for (i, name) in TABS.iter().enumerate() {
            assert_eq!(click(Controls, &s, name), Some(Action::Edit(i)));
        }
    }
}
