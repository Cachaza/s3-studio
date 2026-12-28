use super::{
    board::Images,
    hex, install,
    release::{self, Release},
    scan, Target,
};
use crate::{
    device::{Link, Snapshot},
    views::*,
};
use eframe::egui::*;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

enum Event {
    Progress(String),
    Ready(Target, Images),
    Installed(String),
    Failed(String),
}
#[derive(Default)]
pub struct Setup {
    pub visible: bool,
    pending: Option<Receiver<Event>>,
    checking: Option<Receiver<anyhow::Result<Vec<Release>>>>,
    releases: Vec<Release>,
    choice: usize,
    selected: Option<(Target, Images)>,
    consent: bool,
    status: String,
    failed: bool,
    done: bool,
}
impl Setup {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn open(&mut self) {
        self.visible = true;
        if !self.busy()
            && self.checking.is_none()
            && self.selected.is_none()
            && !self.done
            && (!self.failed || self.releases.is_empty())
        {
            self.refresh();
        }
    }
    fn refresh(&mut self) {
        self.selected = None;
        self.consent = false;
        self.choice = 0;
        self.releases.clear();
        self.failed = false;
        let (tx, rx) = channel();
        self.checking = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(release::list());
        });
    }
    fn start(&mut self, target: Option<(Target, Images)>) {
        let Some(release) = self.releases.get(self.choice).cloned() else {
            return;
        };
        self.selected = None;
        self.failed = false;
        self.consent = false;
        self.done = false;
        self.status = "Checking USB devices…".into();
        let (tx, rx) = channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let result = if let Some((t, images)) = target {
                install(&images, &t, |s| {
                    let _ = tx.send(Event::Progress(s.into()));
                })
                .map(|dir| Event::Installed(dir.display().to_string()))
            } else {
                scan().and_then(|t| {
                    let _ = tx.send(Event::Progress(format!(
                        "Downloading and verifying v{}…",
                        release.version
                    )));
                    Ok(Event::Ready(t, release.download()?))
                })
            };
            let _ = tx.send(result.unwrap_or_else(|e| Event::Failed(format!("{e:#}"))));
        });
    }
    fn poll(&mut self) {
        if let Some(rx) = &self.checking {
            let result = match rx.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    Err(anyhow::anyhow!("GitHub check interrupted."))
                }
            };
            self.checking = None;
            match result {
                Ok(releases) => self.releases = releases,
                Err(e) => {
                    self.failed = true;
                    self.status = format!("{e:#}");
                }
            }
        }
        while let Some(rx) = &self.pending {
            let event = match rx.try_recv() {
                Ok(e) => e,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Event::Failed(
                    "Setup stopped unexpectedly. Check the board before trying again.".into(),
                ),
            };
            match event {
                Event::Progress(s) => {
                    self.status = s;
                    continue;
                }
                Event::Ready(t, images) => {
                    self.selected = Some((t, images));
                    self.status.clear()
                }
                Event::Installed(dir) => {
                    self.done = true;
                    self.status=format!("Installed and paired. Unplug only the controller and press PS. Backups saved in {dir}");
                }
                Event::Failed(s) => {
                    self.failed = true;
                    self.status = s
                }
            }
            self.pending = None;
        }
    }
    fn delivery(&self, ui: &mut Ui, s: &Snapshot, link: &Link) {
        title(ui, "Input timing");
        ui.add_space(4.);
        let mode = s.delivery();
        ui.columns(2, |cols| {
            for (i, (name, desc)) in [
                ("Normal", "Wait for the complete wireless report."),
                (
                    "Beta",
                    "Send sticks, buttons and triggers with the first packet.",
                ),
            ]
            .iter()
            .enumerate()
            {
                let id = i as u8 + 1;
                let ui = &mut cols[i];
                let on = mode == Some(id);
                let label = if on {
                    format!("{name}  ·  Active")
                } else {
                    name.to_string()
                };
                let b = Button::new(txt(label, 15., if on { WHITE } else { INK }).strong())
                    .fill(if on { BLUE } else { BG })
                    .corner_radius(8)
                    .min_size(vec2(ui.available_width(), 38.));
                if ui
                    .add_enabled(
                        mode.is_some() && !self.busy() && s.delivery_request.is_none(),
                        b,
                    )
                    .clicked()
                    && !on
                {
                    let mut l = link.lock().unwrap();
                    if l.delivery() == mode {
                        l.delivery_request = Some(id);
                        l.delivery_result.clear();
                    }
                }
                note(ui, desc);
            }
        });
        ui.add_space(4.);
        let message = if !s.delivery_result.is_empty() {
            s.delivery_result.as_str()
        } else if !s.live() {
            "Connect with PS after setup to switch timing without reinstalling."
        } else if mode.is_none() {
            "Install the receiver update to switch timing modes."
        } else if s.data[30] == 1 {
            "Applied. Turn off the controller before unplugging the receiver to save."
        } else if s.data[30] == 2 {
            "Session only. Receiver storage is unavailable."
        } else {
            "Changes take effect immediately and leave your game profile untouched."
        };
        ui.label(txt(message, 14., BLUE));
    }
    fn installer(&mut self, ui: &mut Ui, s: &Snapshot) {
        title(ui, "Install receiver firmware  ·  Beta");
        ui.add_space(3.);
        if self.busy() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(&self.status);
            });
            return;
        }
        if self.done {
            ui.label(txt(&self.status, 15., INK));
            if ui.button("Done").clicked() {
                *self = Self::default();
            }
            return;
        }
        if s.active.is_some() {
            self.selected = None;
            self.consent = false;
        }
        if self.checking.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                note(ui, "Checking GitHub for DS3 firmware…");
            });
            return;
        }
        if self.selected.is_none() {
            ui.horizontal_wrapped(|ui| {
                if let Some(release) = self.releases.get(self.choice) {
                    let label = format!("DS3  v{}", release.version);
                    if self.releases.len() == 1 {
                        ui.label(txt(label, 16., INK).strong());
                    } else {
                        ComboBox::from_id_salt("firmware")
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                for (i, r) in self.releases.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut self.choice,
                                        i,
                                        format!("DS3  v{}", r.version),
                                    );
                                }
                            });
                    }
                    note(
                        ui,
                        if self.choice == 0 {
                            "Latest compatible release"
                        } else {
                            "Earlier release"
                        },
                    );
                }
                if ui.button("Check GitHub").clicked() {
                    self.refresh();
                }
            });
            if self.releases.is_empty() {
                if self.failed {
                    ui.label(txt(&self.status, 14., Color32::from_rgb(165, 50, 37)));
                }
                return;
            }
            ui.add_space(8.);
        }
        if let Some((t, _)) = &self.selected {
            ui.label(
                txt(
                    format!(
                        "DS3  v{}   ·   SHA-256 verified",
                        self.releases[self.choice].version
                    ),
                    16.,
                    BLUE,
                )
                .strong(),
            );
            ui.label(txt(
                format!(
                    "{}    ·    Board …{}    ·    Controller …{}",
                    t.port,
                    &hex(t.serial)[8..],
                    &hex(t.peer)[8..]
                ),
                15.,
                INK,
            ));
            note(ui,"Studio backs up the board and saved host, verifies the firmware, then pairs the controller. Keep both devices plugged in.");
            ui.checkbox(
                &mut self.consent,
                "I want to replace this board’s firmware and the controller’s saved host.",
            );
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.consent, primary("Install and pair"))
                    .clicked()
                {
                    let install = self.selected.take();
                    self.start(install);
                }
                if ui.button("Cancel").clicked() {
                    self.selected = None;
                    self.consent = false;
                }
            });
        } else {
            for (i, line) in [
                "Hold PS until the controller lights go out.",
                "Connect one fully erased ESP32-S3 or existing receiver by native USB.",
                "Plug the DualShock 3 into this computer with a USB data cable.",
            ]
            .iter()
            .enumerate()
            {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(24., 24.), Sense::hover());
                    ui.painter().circle_filled(r.center(), 12., SKY);
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        (i + 1).to_string(),
                        FontId::proportional(14.),
                        BLUE,
                    );
                    ui.label(txt(*line, 15., INK));
                });
            }
            ui.add_space(4.);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(s.active.is_none(), primary("Check devices"))
                    .clicked()
                {
                    self.start(None);
                }
                note(
                    ui,
                    if s.active.is_some() {
                        "Waiting for gamepad USB to disconnect."
                    } else {
                        "This check won’t write to either device."
                    },
                );
            });
            if self.failed {
                ui.label(txt(&self.status, 14., Color32::from_rgb(165, 50, 37)));
            }
        }
    }
    pub fn show(&mut self, ctx: &Context, s: &Snapshot, link: &Link) {
        self.poll();
        CentralPanel::default().frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(28,24))).show(ctx,|ui|{
            ScrollArea::vertical().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.label(txt("Receiver setup",28.,INK).strong());
                ui.add_space(12.);
                card().show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    self.delivery(ui,s,link);
                });
                ui.add_space(10.);
                card().show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    self.installer(ui,s);
                });
                ui.add_space(8.);
                note(ui,"Experimental radio for controlled setups. Use your own hardware. A backup may contain private data.");
            });
        });
    }
}
fn primary(name: &str) -> Button<'static> {
    Button::new(txt(name, 15., WHITE).strong())
        .fill(BLUE)
        .stroke(Stroke::NONE)
        .corner_radius(8)
        .min_size(vec2(155., 40.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Event as Input;

    #[test]
    fn timing_buttons_require_a_live_supported_receiver_and_never_request_a_profile() {
        for (live, mode, button, expected) in [
            (1, 0, "Beta", None),
            (0, 1, "Beta", None),
            (1, 1, "Beta", Some(2)),
            (1, 2, "Normal", Some(1)),
        ] {
            let ctx = Context::default();
            theme(&ctx);
            let mut s = Snapshot {
                active: Some(Default::default()),
                ..Default::default()
            };
            s.data[1] = live;
            s.data[29] = mode;
            let link = Link::default();
            *link.lock().unwrap() = s.clone();
            let mut setup = Setup::default();
            let mut frame = |events| {
                ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(812., 710.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| setup.show(ctx, &s, &link),
                )
            };
            frame(vec![]);
            let pos = frame(vec![])
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == button => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .expect("timing button");
            for pressed in [true, false] {
                frame(vec![
                    Input::PointerMoved(pos),
                    Input::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            let state = link.lock().unwrap();
            assert_eq!(state.delivery_request, expected);
            assert!(state.request.is_none());
        }
    }
}
