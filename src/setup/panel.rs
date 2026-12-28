use super::{
    board::Images,
    hex, install,
    release::{self, Channel, Listing, Release},
    scan, Target,
};
use crate::{
    device::{Link, Snapshot},
    views::*,
};
use eframe::egui::*;
use std::sync::mpsc::{self, Receiver, TryRecvError};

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
    checking: Option<Receiver<anyhow::Result<Listing>>>,
    channel: Channel,
    releases: Vec<Release>,
    skipped: Option<String>,
    choice: usize,
    selected: Option<(Target, Images)>,
    consent: bool,
    rollback: bool,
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
    fn cancel(&mut self) {
        self.selected = None;
        self.consent = false;
        self.rollback = false;
    }
    /// Forget everything learned from the previous GitHub and device checks.
    fn invalidate(&mut self) {
        self.cancel();
        self.checking = None;
        self.choice = 0;
        self.releases.clear();
        self.skipped = None;
        self.failed = false;
        self.status.clear();
    }
    /// Returns whether the new channel needs a GitHub check. USB work in
    /// progress keeps its channel.
    fn switch(&mut self, channel: Channel) -> bool {
        if self.busy() || channel == self.channel {
            return false;
        }
        self.channel = channel;
        self.invalidate();
        true
    }
    fn refresh(&mut self) {
        self.invalidate();
        let channel = self.channel;
        let (tx, rx) = mpsc::channel();
        self.checking = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(release::list(channel));
        });
    }
    fn start(&mut self, target: Option<(Target, Images)>) {
        let Some(release) = self.releases.get(self.choice).cloned() else {
            return;
        };
        self.cancel();
        self.failed = false;
        self.done = false;
        self.status = "Checking USB devices…".into();
        let (tx, rx) = mpsc::channel();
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
                Ok(list) => {
                    self.releases = list.releases;
                    self.skipped = list.skipped;
                }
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
                    if l.delivery() == mode
                        && l.session == s.session
                        && !l.rescan
                        && l.select.is_none()
                    {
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
        title(ui, "Install receiver firmware  ·  Beta installer");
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
                *self = Self {
                    channel: self.channel,
                    ..Default::default()
                };
            }
            return;
        }
        if s.active.is_some() || !s.receivers.is_empty() {
            self.cancel();
        }
        let mut channel = self.channel;
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("Firmware channel", 15., INK));
            ui.radio_value(&mut channel, Channel::Stable, "Stable");
            ui.radio_value(&mut channel, Channel::Beta, "Beta prereleases");
        });
        if self.switch(channel) {
            self.refresh();
        }
        ui.add_space(4.);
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
                        match (self.channel, self.choice) {
                            (Channel::Stable, 0) => "Latest compatible release",
                            (Channel::Stable, _) => "Earlier release",
                            (Channel::Beta, 0) => "Latest beta, may be unstable",
                            (Channel::Beta, _) => "Earlier beta, may be unstable",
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
                } else if self.channel == Channel::Beta {
                    note(ui, "No beta firmware is available right now. Choose Stable or check GitHub again later.");
                }
                return;
            }
            if let Some(reason) = &self.skipped {
                note(ui, reason);
            }
            if self.choice > 0 {
                note(ui, "To roll back, follow the same steps with both devices wired. After the check, allow the rollback. Studio pairs the controller again, so keep both cables connected.");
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
            // The installed version is only known once the backup is read.
            ui.checkbox(
                &mut self.rollback,
                format!(
                    "If this board has a newer version or a development build, roll it back to v{}.",
                    self.releases[self.choice].version
                ),
            );
            if self.rollback {
                note(ui, "Settings stay on the board, but older firmware may not read ones saved by a newer version.");
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.consent, primary("Install and pair"))
                    .clicked()
                {
                    let mut install = self.selected.take();
                    if let Some((_, images)) = &mut install {
                        images.rollback = self.rollback;
                    }
                    self.start(install);
                }
                if ui.button("Cancel").clicked() {
                    self.cancel();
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
                    .add_enabled(
                        s.active.is_none() && s.receivers.is_empty(),
                        primary("Check devices"),
                    )
                    .clicked()
                {
                    self.start(None);
                }
                note(
                    ui,
                    if s.active.is_some() || !s.receivers.is_empty() {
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

    fn list(rows: &str, channel: Channel) -> Listing {
        release::fixture(rows, channel).unwrap()
    }
    /// Draws one frame per batch of events and returns the last frame's text.
    fn draw(ctx: &Context, setup: &mut Setup, frames: Vec<Vec<Input>>) -> Vec<(String, Pos2)> {
        let mut text = vec![];
        for events in frames {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(812., 710.))),
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                setup.show(ctx, &Snapshot::default(), &Link::default())
            });
            text = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some((
                        t.galley.text().to_string(),
                        t.visual_bounding_rect().center(),
                    )),
                    _ => None,
                })
                .collect();
        }
        text
    }
    fn click(ctx: &Context, setup: &mut Setup, label: &str) {
        let text = draw(ctx, setup, vec![vec![], vec![]]);
        let pos = text
            .iter()
            .find(|(t, _)| t.starts_with(label))
            .unwrap_or_else(|| panic!("{label} not in {text:?}"))
            .1;
        let button = |pressed| {
            vec![
                Input::PointerMoved(pos),
                Input::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        draw(ctx, setup, vec![button(true), button(false)]);
    }
    fn verified() -> Option<(Target, Images)> {
        Some((
            Target {
                port: "port".into(),
                serial: [1; 6],
                peer: [2; 6],
                host: [3; 6],
            },
            Images {
                loader: vec![],
                table: vec![],
                app: vec![],
                rollback: false,
            },
        ))
    }
    fn has(text: &[(String, Pos2)], s: &str) -> bool {
        text.iter().any(|(t, _)| t.contains(s))
    }

    #[test]
    fn channel_change_drops_every_earlier_check() {
        let (tx, rx) = mpsc::channel();
        let mut setup = Setup {
            checking: Some(rx),
            releases: list("v0.3.0 v0.2.0", Channel::Stable).releases,
            skipped: Some("old".into()),
            choice: 1,
            selected: verified(),
            consent: true,
            rollback: true,
            status: "old".into(),
            failed: true,
            ..Default::default()
        };
        assert!(setup.channel == Channel::Stable && !setup.switch(Channel::Stable));
        assert!(setup.selected.is_some());
        assert!(setup.switch(Channel::Beta));
        assert!(tx.send(Ok(list("v0.3.0", Channel::Stable))).is_err());
        setup.poll();
        assert!(setup.releases.is_empty() && setup.skipped.is_none() && setup.choice == 0);
        assert!(setup.selected.is_none() && !setup.consent && !setup.rollback);
        assert!(!setup.failed && setup.status.is_empty());
        // USB work can't be detached from its channel.
        let (_tx, rx) = mpsc::channel();
        setup.pending = Some(rx);
        assert!(!setup.switch(Channel::Stable));
        assert!(setup.busy() && setup.channel == Channel::Beta);
    }
    #[test]
    fn empty_beta_channel_offers_no_install() {
        let ctx = Context::default();
        theme(&ctx);
        let (tx, rx) = mpsc::channel();
        let mut setup = Setup {
            channel: Channel::Beta,
            checking: Some(rx),
            ..Default::default()
        };
        tx.send(Ok(list("v0.3.0", Channel::Beta))).unwrap();
        let text = draw(&ctx, &mut setup, vec![vec![], vec![]]);
        assert!(has(&text, "No beta firmware is available"));
        assert!(has(&text, "Stable") && !has(&text, "v0.3.0"));
        assert!(!has(&text, "Check devices"));
    }
    #[test]
    fn earlier_version_explains_rollback_and_consent_starts_clear() {
        let ctx = Context::default();
        theme(&ctx);
        let mut setup = Setup {
            releases: list("v0.3.0 v0.2.0", Channel::Stable).releases,
            ..Default::default()
        };
        assert!(!has(
            &draw(&ctx, &mut setup, vec![vec![], vec![]]),
            "To roll back"
        ));
        setup.choice = 1;
        assert!(has(
            &draw(&ctx, &mut setup, vec![vec![], vec![]]),
            "To roll back"
        ));
        setup.selected = verified();
        // Allowing a rollback alone never enables the installation.
        click(&ctx, &mut setup, "If this board has a newer version");
        assert!(setup.rollback && !setup.consent);
        click(&ctx, &mut setup, "Install and pair");
        assert!(setup.selected.is_some() && !setup.busy());
        click(&ctx, &mut setup, "Cancel");
        assert!(setup.selected.is_none() && !setup.rollback && !setup.busy());
    }
}
