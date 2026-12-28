use crate::{
    bank::{self, Change, Edit},
    device::{Link, Snapshot},
    model::{Library, Profile},
    share,
    views::*,
};
use eframe::egui::*;

#[derive(Default)]
pub struct Manager {
    pending: Option<Change>,
    error: String,
    draft: String,
    shared: String,
    profile: Option<usize>,
}
pub enum Action {
    Close,
    Import(Profile),
    Prepare(usize, u8),
}

fn button(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        Button::new(txt(label, 14., WHITE).strong())
            .fill(BLUE)
            .corner_radius(7),
    )
    .clicked()
}

fn chooser(ui: &mut Ui, id: &str, index: &mut usize, lib: &Library) {
    ComboBox::from_id_salt(id)
        .width(ui.available_width())
        .selected_text(&lib.profiles[*index].name)
        .show_ui(ui, |ui| {
            for (i, p) in lib.profiles.iter().enumerate() {
                ui.selectable_value(index, i, &p.name);
            }
        });
}

impl Manager {
    fn receivers(&mut self, ui: &mut Ui, s: &Snapshot, link: &Link) {
        ui.horizontal_wrapped(|ui| {
            let label = s.receiver.map_or_else(
                || "Choose a receiver".to_string(),
                |r| format!("Receiver {}", r.label()),
            );
            if s.receivers.len() > 1 || s.receiver.is_none() && !s.receivers.is_empty() {
                ComboBox::from_id_salt("boards")
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for &id in &s.receivers {
                            if ui
                                .selectable_label(
                                    Some(id) == s.receiver,
                                    format!("Receiver {}", id.label()),
                                )
                                .clicked()
                                && Some(id) != s.receiver
                            {
                                let mut l = link.lock().unwrap();
                                if l.session == s.session
                                    && !l.applying
                                    && l.receivers.contains(&id)
                                {
                                    l.select = Some(id);
                                }
                            }
                        }
                    });
            } else if s.receiver.is_some() {
                ui.label(txt(label, 14., INK));
            }
            if ui.button("Find receivers").clicked() {
                link.lock().unwrap().rescan = true;
            }
            note(ui, "Use a separate receiver for each player.");
        });
    }
    fn slots(
        &mut self,
        ui: &mut Ui,
        s: &Snapshot,
        link: &Link,
        profile: usize,
        action: &mut Option<Action>,
    ) {
        title(ui, "Receiver slots");
        if !s.live() {
            note(
                ui,
                if s.error.is_empty() {
                    "Press PS on a paired controller to see its slots."
                } else {
                    &s.error
                },
            );
            return;
        }
        if s.turbo_caps & 4 == 0 {
            note(
                ui,
                "This firmware has one profile. Onboard slots require v0.3 firmware.",
            );
            return;
        }
        note(
            ui,
            "Hold PS and tap D-pad Left or Right to switch during play.",
        );
        for i in 0..3 {
            ui.separator();
            let occupied = s.occupied & (1 << i) != 0;
            let name = &s.names[i as usize];
            ui.horizontal(|ui| {
                let color = if s.slot == i { BLUE } else { MUTE };
                ui.label(txt(format!("Slot {}", i + 1), 14., color).strong());
                let label = if !occupied {
                    "Empty"
                } else if name.is_empty() {
                    "Unnamed"
                } else {
                    name
                };
                // Keep the Active label and Manage menu visible even for wide glyphs.
                let reserve = if s.slot == i { 148. } else { 96. };
                ui.add_sized(
                    [ui.available_width() - reserve, ui.spacing().interact_size.y],
                    Label::new(txt(label, 16., if occupied { INK } else { MUTE }).strong())
                        .truncate()
                        .halign(Align::Min),
                )
                .on_hover_text(label);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !occupied {
                        if ui.button("Fill slot").clicked() {
                            *action = Some(Action::Prepare(profile, i));
                        }
                    } else if s.turbo_caps & 8 != 0 {
                        ui.menu_button("Manage", |ui| {
                            let mut item = |ui: &mut Ui, text: &str, edit: Edit| {
                                if ui.button(text).clicked() {
                                    self.error.clear();
                                    self.pending = Some(Change::new(s, i, edit));
                                    ui.close_menu();
                                }
                            };
                            if s.slot != i {
                                item(ui, "Activate", Edit::Activate);
                            }
                            item(ui, "Rename", Edit::Rename(name.clone()));
                            for to in 0..3 {
                                if i == to {
                                    continue;
                                }
                                if s.occupied & (1 << to) == 0 {
                                    item(ui, &format!("Copy to slot {}", to + 1), Edit::Copy(to));
                                    item(ui, &format!("Move to slot {}", to + 1), Edit::Swap(to));
                                } else {
                                    item(ui, &format!("Swap with slot {}", to + 1), Edit::Swap(to));
                                }
                            }
                            if s.occupied.count_ones() > 1 {
                                ui.separator();
                                item(ui, "Clear slot…", Edit::Clear);
                            }
                        });
                    }
                    if s.slot == i {
                        ui.label(txt("Active", 14., BLUE));
                    }
                });
            });
        }
        ui.separator();
        if s.turbo_caps & 8 == 0 {
            note(
                ui,
                "Update the receiver to manage names, order and copies. Existing slots still work.",
            );
        }
        if let Some(c) = &mut self.pending {
            if c.session != s.session || c.revision != s.revision {
                self.pending = None;
                self.error = "Receiver changed. Check the slots again.".into();
            } else {
                note(ui, "Saving a slot change releases toggled buttons and restores the profile’s saved Turbo settings.");
                let n = c.slot + 1;
                let label = match &mut c.edit {
                    Edit::Rename(name) => {
                        ui.label(format!("Name slot {n}"));
                        ui.text_edit_singleline(name);
                        note(
                            ui,
                            &format!(
                                "{} / {} UTF-8 bytes. Leave blank to remove.",
                                name.len(),
                                bank::LABEL
                            ),
                        );
                        "Save name".to_string()
                    }
                    Edit::Activate => format!("Activate slot {n}"),
                    Edit::Swap(to) => format!("Swap slots {n} and {}", *to + 1),
                    Edit::Copy(to) => format!("Copy slot {n} to {}", *to + 1),
                    Edit::Clear => {
                        note(
                            ui,
                            if c.slot == s.slot {
                                "This clears the active slot and selects the first remaining profile. Local copies stay on this computer."
                            } else {
                                "This removes the receiver copy only."
                            },
                        );
                        format!("Clear slot {n}")
                    }
                };
                let mut close = false;
                ui.horizontal(|ui| {
                    if button(ui, &label) {
                        let mut l = link.lock().unwrap();
                        if let Err(e) = c.prepare(&l) {
                            self.error = e;
                        } else if !l.applying && l.select.is_none() && !l.rescan {
                            l.change = Some(c.clone());
                            l.applying = true;
                            l.message.clear();
                            close = true;
                            self.error.clear();
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                        self.error.clear();
                    }
                });
                if close {
                    self.pending = None;
                }
            }
        }
        if !self.error.is_empty() {
            note(ui, &self.error);
        } else if !s.message.is_empty() {
            note(ui, &s.message);
        }
        if s.data[4] == 2 {
            note(
                ui,
                "Storage unavailable. Changes last for this session only.",
            );
        } else {
            note(
                ui,
                "Hold PS until the lights go out before unplugging the receiver to save changes.",
            );
        }
    }

    fn sharing(
        &mut self,
        ui: &mut Ui,
        lib: &Library,
        index: &mut usize,
        readonly: bool,
        action: &mut Option<Action>,
    ) {
        title(ui, "Share a profile");
        note(ui,"Export one local profile, including its stick calibration. Pairing details stay private.");
        chooser(ui, "export", index, lib);
        let p = &lib.profiles[*index];
        ui.horizontal_wrapped(|ui| {
            if button(ui, "Save to Downloads") {
                self.shared = match share::save(p) {
                    Ok(path) => format!("Saved {}", path.file_name().unwrap().to_string_lossy()),
                    Err(e) => e.to_string(),
                };
            }
            if ui.button("Copy JSON").clicked() {
                self.shared = match share::encode(p) {
                    Ok(data) => {
                        ui.ctx().copy_text(data);
                        "Copied to clipboard.".into()
                    }
                    Err(e) => e.to_string(),
                };
            }
        });
        if !self.shared.is_empty() {
            note(ui, &self.shared);
        }
        ui.separator();
        title(ui, "Import a copy");
        note(ui,"Drop a profile file here or paste JSON. Review the copy in the editor before applying it.");
        ui.add_enabled_ui(!readonly, |ui| {
            ui.input(|i| match &i.raw.dropped_files[..] {
                [] => (),
                [file] => {
                    self.draft.clear();
                    if let Some(path) = &file.path {
                        match share::read(path) {
                            Ok(s) => self.draft = s,
                            Err(e) => self.shared = e.to_string(),
                        }
                    }
                }
                _ => {
                    self.draft.clear();
                    self.shared = "Drop one profile at a time.".into();
                }
            });
            // Keep Import visible even for a full pretty-printed preset.
            ScrollArea::vertical()
                .id_salt("import json")
                .max_height(ui.text_style_height(&TextStyle::Body) * 4.)
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(&mut self.draft)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .hint_text("Paste profile JSON"),
                    );
                });
            if !self.draft.trim().is_empty() {
                match share::decode(&self.draft) {
                    Ok(profile) => {
                        ui.add(Label::new(txt(&profile.name, 15., INK).strong()).truncate());
                        if button(ui, "Import and review") {
                            *action = Some(Action::Import(profile));
                        }
                    }
                    Err(e) => note(ui, &e.to_string()),
                }
            }
        });
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        s: &Snapshot,
        link: &Link,
        lib: &Library,
        readonly: bool,
    ) -> Option<Action> {
        let mut action = None;
        let mut index = self
            .profile
            .filter(|&i| i < lib.profiles.len())
            .unwrap_or(lib.index);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(28, 24)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(txt("Profile manager", 28., INK).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Back to editor").clicked() {
                            action = Some(Action::Close);
                        }
                    });
                });
                ui.add_enabled_ui(!s.applying, |ui| self.receivers(ui, s, link));
                ScrollArea::vertical().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.columns(2, |cols| {
                        card().show(&mut cols[0], |ui| {
                            ui.set_width(ui.available_width());
                            ui.add_enabled_ui(!s.applying && !readonly, |ui| {
                                self.slots(ui, s, link, index, &mut action)
                            });
                        });
                        card().show(&mut cols[1], |ui| {
                            ui.set_width(ui.available_width());
                            self.sharing(ui, lib, &mut index, readonly, &mut action);
                        });
                    });
                });
            });
        self.profile = Some(index);
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn click(m: &mut Manager, link: &Link, labels: &[&str]) -> Option<Action> {
        let ctx = Context::default();
        theme(&ctx);
        let lib = Library::default();
        let mut action = None;
        let mut run = |events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(980. - 212., 590.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    let s = link.lock().unwrap().clone();
                    if let Some(a) = m.show(ctx, &s, link, &lib, false) {
                        action = Some(a);
                    }
                },
            )
        };
        for label in labels {
            run(vec![]);
            let pos = run(vec![])
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == *label => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{label} not visible"));
            assert!(
                pos.x < 768. && pos.y < 590.,
                "{label} outside minimum window"
            );
            for pressed in [true, false] {
                run(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
        }
        action
    }

    #[test]
    fn manager_queues_only_after_confirmation_on_same_receiver() {
        let mut m = Manager::default();
        let link = Link::default();
        {
            let mut s = link.lock().unwrap();
            s.data[1] = 1;
            s.active = Some(Default::default());
            s.turbo_caps = 15;
            s.occupied = 3;
            s.names[0] = "ABCDEFGHIJKLMNOP".into();
        }
        click(&mut m, &link, &["Manage", "Copy to slot 3"]);
        assert!(m.pending.is_some() && link.lock().unwrap().change.is_none());
        link.lock().unwrap().session += 1;
        click(
            &mut m,
            &link,
            &["Manage", "Copy to slot 3", "Copy slot 1 to 3"],
        );
        let s = link.lock().unwrap();
        let c = s.change.as_ref().unwrap();
        assert_eq!((c.session, &c.edit), (1, &Edit::Copy(2)));
    }
    #[test]
    fn importing_never_applies_a_profile() {
        let lib = Library::default();
        let link = Link::default();
        let mut m = Manager {
            draft: share::encode(&lib.profiles[2]).unwrap(),
            ..Default::default()
        };
        let Some(Action::Import(p)) = click(&mut m, &link, &["Import and review"]) else {
            panic!("Import failed");
        };
        assert_eq!(p, lib.profiles[2]);
        let s = link.lock().unwrap();
        assert!(s.change.is_none() && s.request.is_none());
    }
}
