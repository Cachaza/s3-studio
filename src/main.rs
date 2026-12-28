#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod bank;
mod device;
mod diag;
mod guide;
mod manager;
mod model;
#[cfg(target_os = "macos")]
mod overlay;
mod pad;
mod setup;
mod share;
mod views;
use device::{Link, Snapshot};
use eframe::egui::*;
use model::{Library, Profile};
use std::time::{Duration, Instant};
use views::*;

#[derive(PartialEq, Clone, Copy)]
enum Dialog {
    New,
    Rename,
    Remove,
    Reset,
    Import(u32),
    Replace(u8, u32),
}
impl Dialog {
    fn valid(self, s: &Snapshot) -> bool {
        match self {
            Self::Import(rev) | Self::Replace(_, rev) => s.live() && s.revision == rev,
            _ => true,
        }
    }
}

fn needs_replace(s: &Snapshot, slot: u8, draft: model::Settings) -> bool {
    s.occupied & (1 << slot) != 0 && (slot != s.slot || s.active != Some(draft))
}

struct Studio {
    setup: setup::Setup,
    guide: Option<guide::Page>,
    manager: Option<manager::Manager>,
    session: u64,
    link: Link,
    lib: Library,
    tab: usize,
    diag_open: bool,
    target: Option<u8>,
    dialog: Option<Dialog>,
    name: String,
    error: String,
    save: Option<Instant>,
    readonly: bool,
}
impl Studio {
    fn new(ctx: &Context) -> Self {
        theme(ctx);
        let (lib, error) = match Library::load() {
            Ok(l) => (l, String::new()),
            Err(e) => (
                Library::default(),
                format!("Cannot load profiles. Editing is disabled. {e}"),
            ),
        };
        Self {
            setup: setup::Setup::default(),
            guide: guide::welcome(),
            manager: None,
            session: 0,
            link: device::monitor(),
            lib,
            tab: 0,
            diag_open: false,
            target: None,
            dialog: None,
            name: String::new(),
            readonly: !error.is_empty(),
            error,
            save: None,
        }
    }
    fn persist(&mut self) {
        if self.save.take().is_some() && !self.readonly {
            self.error = self.lib.save().err().unwrap_or_default();
        }
    }
    fn leave_guide(&mut self) {
        if self.guide.take().is_some() {
            guide::dismiss();
        }
    }
    fn toggle_guide(&mut self, s: &Snapshot) {
        if self.guide.is_some() {
            self.leave_guide();
        } else {
            self.navigate(guide::Action::Open(guide::start(s)));
        }
    }
    fn navigate(&mut self, action: guide::Action) {
        use guide::Action;
        self.manager = None;
        if !matches!(action, Action::Open(_)) {
            self.leave_guide();
        }
        match action {
            Action::Open(page) => {
                self.setup.visible = false;
                self.guide = Some(page);
            }
            Action::Setup => self.setup.open(),
            Action::Edit(tab) => self.tab = tab,
            Action::Prepare { profile, slot } => {
                self.lib.index = profile;
                self.target = Some(slot);
                self.tab = 0;
                self.save = Some(Instant::now());
            }
            Action::Close => (),
        }
    }
    fn sidebar(&mut self, ctx: &Context, s: &Snapshot) {
        SidePanel::left("profiles")
            .exact_width(212.)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(INK)
                    .inner_margin(Margin::symmetric(16, 24)),
            )
            .show(ctx, |ui| {
                ui.set_width(180.);
                if self.setup.busy() {
                    ui.disable();
                }
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(42., 40.), Sense::hover());
                    logo(ui.painter(), r.center());
                    ui.label(txt("S3 Studio", 22., WHITE).strong());
                });
                ui.add_space(18.);
                ui.horizontal(|ui| {
                    ui.add_space(3.);
                    ui.label(txt("GAME PROFILES", 12., FADE).strong());
                });
                ui.spacing_mut().item_spacing.y = 5.;
                // Keep all three starter rows visible even in the 590 pt window.
                // Reserve the measured space for navigation and multiline status.
                let row_height = 43.;
                let starters = 3. * row_height + 2. * ui.spacing().item_spacing.y;
                ScrollArea::vertical()
                    .max_height((ui.available_height() - 322.).max(starters))
                    .show(ui, |ui| {
                        for (i, p) in self.lib.profiles.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width(), row_height),
                                Sense::click(),
                            );
                            let on = i == self.lib.index
                                && !self.setup.visible
                                && self.guide.is_none()
                                && self.manager.is_none();
                            if on || resp.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    9,
                                    if on {
                                        BLUE
                                    } else {
                                        Color32::from_rgb(44, 56, 78)
                                    },
                                );
                            }
                            resp.widget_info(|| {
                                WidgetInfo::selected(
                                    WidgetType::SelectableLabel,
                                    resp.enabled(),
                                    on,
                                    &p.name,
                                )
                            });
                            if resp.has_focus() {
                                ui.painter()
                                    .rect_stroke(r, 9, (2., MINT), StrokeKind::Inside);
                            }
                            let c = if on { WHITE } else { FADE };
                            profile_icon(ui.painter(), r.left_center() + vec2(21., 0.), i, c);
                            let region = r.shrink2(vec2(16., 0.));
                            ui.painter().with_clip_rect(region).text(
                                r.left_center() + vec2(42., 0.),
                                Align2::LEFT_CENTER,
                                &p.name,
                                FontId::proportional(15.),
                                c,
                            );
                            if s.live() && s.active == Some(p.settings) {
                                ui.painter().circle_filled(
                                    r.right_center() - vec2(12., 0.),
                                    3.5,
                                    MINT,
                                );
                            }
                            if resp
                                .on_hover_text(&p.name)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.setup.visible = false;
                                self.manager = None;
                                if self.guide.take().is_some() {
                                    guide::dismiss();
                                }
                                self.lib.index = i;
                            }
                        }
                    });
                ui.add_space(7.);
                if ui
                    .add_enabled(
                        !self.readonly,
                        Button::new(txt("+  New profile", 14., FADE))
                            .fill(INK)
                            .stroke((1., Color32::from_rgb(68, 81, 105)))
                            .corner_radius(8)
                            .min_size(vec2(180., 37.)),
                    )
                    .clicked()
                {
                    self.setup.visible = false;
                    self.manager = None;
                    self.leave_guide();
                    self.name.clear();
                    self.dialog = Some(Dialog::New);
                }
                if ui
                    .add(
                        Button::new(txt("Profile manager", 15., WHITE))
                            .fill(if self.manager.is_some() { BLUE } else { INK })
                            .stroke((1., Color32::from_rgb(68, 81, 105)))
                            .corner_radius(8)
                            .min_size(vec2(180., 36.)),
                    )
                    .clicked()
                {
                    self.leave_guide();
                    self.setup.visible = false;
                    self.manager = if self.manager.is_some() {
                        None
                    } else {
                        Some(manager::Manager::default())
                    };
                }
                ui.add_space(5.);
                if ui
                    .add(
                        Button::new(txt("Receiver setup", 15., WHITE).strong())
                            .fill(if self.setup.visible {
                                BLUE
                            } else {
                                Color32::from_rgb(44, 56, 78)
                            })
                            .corner_radius(8)
                            .min_size(vec2(180., 40.)),
                    )
                    .clicked()
                {
                    self.navigate(guide::Action::Setup);
                }
                if ui
                    .add(
                        Button::new(txt("Quick guide     F1", 14., WHITE))
                            .fill(if self.guide.is_some() { BLUE } else { INK })
                            .stroke((1., Color32::from_rgb(68, 81, 105)))
                            .corner_radius(8)
                            .min_size(vec2(180., 36.)),
                    )
                    .clicked()
                {
                    self.toggle_guide(s);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 9.;
                    if s.live() {
                        ui.label(txt(format!("Battery   {}", s.battery()), 14., FADE));
                    } else {
                        ui.label(txt(
                            if !s.receivers.is_empty() && s.receiver.is_none() {
                                "Choose a board in Profile manager."
                            } else if s.active.is_some() {
                                "No live wireless input"
                            } else {
                                "Press PS on the controller to connect."
                            },
                            14.,
                            FADE,
                        ));
                    }
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(9., 10.), Sense::hover());
                        let color = if s.live() { MINT } else { FADE };
                        ui.painter().circle_filled(r.center(), 4., color);
                        ui.label(txt(
                            if s.live() {
                                "Connected"
                            } else {
                                "Disconnected"
                            },
                            14.,
                            color,
                        ));
                    });
                    if let Some(id) = s.receiver {
                        ui.label(txt(format!("DS3  ·  {}", id.label()), 14., WHITE).strong());
                    } else {
                        ui.label(txt("DualShock 3", 17., WHITE).strong());
                    }
                    ui.add_space(6.);
                    let (r, _) = ui.allocate_exact_size(vec2(180., 1.), Sense::hover());
                    ui.painter().line_segment(
                        [r.left_top(), r.right_top()],
                        (1., Color32::from_rgb(59, 73, 97)),
                    );
                });
            });
    }
    fn apply(&mut self, slot: u8, revision: u32) {
        let settings = self.lib.profiles[self.lib.index].settings;
        let mut l = self.link.lock().unwrap();
        if l.live()
            && l.session == self.session
            && l.select.is_none()
            && !l.rescan
            && !l.applying
            && l.revision == revision
            && device::compatible(&settings, &l.data, l.turbo_caps)
        {
            l.apply_name = bank::label(&self.lib.profiles[self.lib.index].name).to_owned();
            l.request = Some((settings, slot, revision));
            l.applying = true;
            l.message.clear();
        }
    }
    fn footer(&mut self, ctx: &Context, s: &Snapshot) {
        let settings = self.lib.profiles[self.lib.index].settings;
        let slot = self.target.unwrap_or(s.slot);
        let active = slot == s.slot
            && s.active == Some(settings)
            && s.live()
            && s.turbo_state()
                .is_none_or(|(hz, on)| on && hz == settings.turbo_hz);
        let supported = device::compatible(&settings, &s.data, s.turbo_caps);
        let pending = s.live() && s.data[4] == 1;
        TopBottomPanel::bottom("actions")
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke((1., LINE))
                    .inner_margin(Margin::symmetric(28, 16)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.readonly,
                            Button::new("Reset profile")
                                .corner_radius(8)
                                .min_size(vec2(110., 38.)),
                        )
                        .clicked()
                    {
                        self.dialog = Some(Dialog::Reset);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let caption = if s.applying {
                            "Applying…".to_string()
                        } else if active {
                            "Applied".to_string()
                        } else if s.turbo_caps & 4 != 0 {
                            format!("Apply to slot {}", slot + 1)
                        } else {
                            "Apply to receiver".to_string()
                        };
                        if ui
                            .add_enabled(
                                s.live() && supported && !s.applying && (!active || s.data[4] == 3),
                                Button::new(txt(caption, 15., WHITE).strong())
                                    .fill(BLUE)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(8)
                                    .min_size(vec2(164., 40.)),
                            )
                            .clicked()
                        {
                            if needs_replace(s, slot, settings) {
                                self.dialog = Some(Dialog::Replace(slot, s.revision));
                            } else {
                                self.apply(slot, s.revision);
                            }
                        }
                        let message = if !self.error.is_empty() {
                            self.error.as_str()
                        } else if !s.error.is_empty() {
                            &s.error
                        } else if let Some(reason) = settings.problem() {
                            reason
                        } else if s.live() && !supported {
                            "Update receiver firmware to use these settings."
                        } else if pending
                            && !s.message.is_empty()
                            && s.message != "Applied and verified"
                        {
                            "Apply failed. Power off the pad to save the active slot."
                        } else if pending {
                            "Turn off the pad before unplugging to finish saving."
                        } else if !s.message.is_empty() && s.message != "Applied and verified" {
                            &s.message
                        } else if s.live() && s.data[4] == 2 {
                            "Receiver storage unavailable. Session only."
                        } else if s.live() && s.data[4] == 3 {
                            "Invalid stored settings. Apply to replace."
                        } else if active {
                            "Saved on receiver"
                        } else if self.save.is_some() {
                            "Saving profile…"
                        } else if !s.live() {
                            "Connect with PS to apply"
                        } else {
                            "Local profile"
                        };
                        ui.label(txt(message, 13., MUTE)).on_hover_text(&s.message);
                    });
                });
            });
    }
    fn dialog(&mut self, ctx: &Context, s: &Snapshot) {
        let Some(kind) = self.dialog else { return };
        let title = match kind {
            Dialog::New => "New profile",
            Dialog::Rename => "Rename profile",
            Dialog::Remove => "Delete profile?",
            Dialog::Reset => "Reset profile?",
            Dialog::Import(..) => "Load receiver settings?",
            Dialog::Replace(..) => "Replace saved receiver slot?",
        };
        let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
        Modal::new(Id::new("profile dialog")).show(ctx,|ui|{
            ui.set_width(340.);ui.heading(title);
            let mut ok=kind.valid(s);
            let mut enter=false;
            if matches!(kind,Dialog::New|Dialog::Rename){
                if kind==Dialog::New{note(ui,"Starts with a copy of the selected profile.");}
                let field=ui.add(TextEdit::singleline(&mut self.name).hint_text("Profile name").desired_width(f32::INFINITY));
                field.request_focus();
                enter=ui.input(|i|i.key_pressed(Key::Enter));
                let name=self.name.trim();
                ok=!name.is_empty() && !self.lib.profiles.iter().enumerate().any(|(i,p)|(kind==Dialog::New || self.lib.index!=i) && p.name.eq_ignore_ascii_case(name));
                if !ok && !name.is_empty(){note(ui,"Choose a different name.");}
            }else if !ok {
                note(ui,"The receiver changed. Cancel and check the active slot.");
            }else if let Dialog::Replace(slot,_)=kind {
                note(ui,&format!("Replace the settings in slot {} and make it active? Your local profiles stay unchanged.",slot+1));
            }else if matches!(kind,Dialog::Import(_)) && s.turbo_caps&4!=0 {
                note(ui,&format!("Replace this local profile with the active settings from slot {}?",s.slot+1));
            }else{
                note(ui,match kind { Dialog::Import(..)=>"Replace this local profile with the receiver’s active settings.",Dialog::Remove=>"This deletes the local copy. The receiver keeps its current settings.",_=>"Restore the starting settings for this profile. Apply separately to change the receiver."});
            }

            ui.horizontal(|ui|{
                if ui.button("Cancel").clicked(){close=true;}
                let verb=match kind{Dialog::Replace(..)=>"Replace",Dialog::Remove=>"Delete",Dialog::Import(..)=>"Load",Dialog::Reset=>"Reset",_=>"Save"};
                if ui.add_enabled(ok,Button::new(txt(verb,14.,WHITE)).fill(BLUE)).clicked() || (ok && enter){
                    let i=self.lib.index;
                    match kind{
                        Dialog::New=>{let settings=self.lib.profiles[i].settings;self.lib.profiles.push(Profile{name:self.name.trim().into(),settings});self.lib.index=self.lib.profiles.len()-1;},
                        Dialog::Rename=>self.lib.profiles[i].name=self.name.trim().into(),
                        Dialog::Remove=>{self.lib.profiles.remove(i);self.lib.index=0;},
                        Dialog::Reset=>self.lib.profiles[i].settings=Library::default().profiles.get(i).map(|p|p.settings).unwrap_or_default(),
                        Dialog::Replace(slot,rev)=>self.apply(slot,rev),
                        Dialog::Import(..)=>self.lib.profiles[i].settings=s.active.unwrap(),
                    }
                    close=true;
                }
            });
        });
        if close {
            self.dialog = None;
        }
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let snapshot = self.link.lock().unwrap().clone();
        let old = self.lib.clone();
        let s = &snapshot;
        if s.session != self.session {
            self.session = s.session;
            self.target = None;
            if matches!(self.dialog, Some(Dialog::Import(_) | Dialog::Replace(..))) {
                self.dialog = None;
            }
            cancel_calibration(ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(if s.live() { 33 } else { 200 }));
        #[cfg(target_os = "macos")]
        if !self.setup.busy() && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.setup.busy() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        if !s.live() || s.turbo_caps & 4 == 0 || self.target == Some(s.slot) {
            self.target = None;
        }
        if matches!(self.dialog, Some(Dialog::Import(_) | Dialog::Replace(..))) && !s.live() {
            self.dialog = None;
        }
        if !self.setup.busy() && self.dialog.is_none() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
                self.toggle_guide(s);
            } else if (self.guide.is_some() || self.manager.is_some())
                && !ctx.memory(|m| m.any_popup_open())
                && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.leave_guide();
                self.manager = None;
            }
        }
        self.sidebar(ctx, s);
        if let Some(manager) = self.manager.as_mut().filter(|_| !self.setup.busy()) {
            cancel_calibration(ctx);
            let action = manager.show(ctx, s, &self.link, &self.lib, self.readonly);
            if let Some(action) = action {
                self.manager = None;
                match action {
                    manager::Action::Close => (),
                    manager::Action::Prepare(profile, slot) => {
                        self.navigate(guide::Action::Prepare { profile, slot })
                    }
                    manager::Action::Import(profile) => {
                        share::add(&mut self.lib, profile);
                        self.target = None;
                        self.tab = 0;
                        self.save = Some(Instant::now());
                    }
                }
            }
            self.persist();
            return;
        }
        if let Some(page) = self.guide.filter(|_| !self.setup.busy()) {
            self.persist();
            views::cancel_calibration(ctx);
            if let Some(action) = guide::show(ctx, page, s, &self.lib, self.readonly) {
                self.navigate(action);
            }
            return;
        }
        if self.lib.index != old.index || self.tab != 0 || self.setup.visible {
            views::cancel_calibration(ctx);
        }
        if self.setup.busy() {
            self.setup.visible = true;
            self.dialog = None;
        }
        if self.setup.visible {
            self.persist();
            self.setup.show(ctx, s, &self.link);
            return;
        }
        self.footer(ctx, s);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(28, 24)),
            )
            .show(ctx, |ui| {
                let i = self.lib.index;
                ui.horizontal(|ui| {
                    let name = &self.lib.profiles[i].name;
                    ui.allocate_ui_with_layout(
                        vec2(
                            ui.available_width()
                                - if s.live() && s.turbo_caps & 4 != 0 {
                                    350.
                                } else {
                                    190.
                                },
                            36.,
                        ),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add(Label::new(txt(name, 28., INK).strong()).truncate())
                                .on_hover_text(name);
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.menu_button("Profile options", |ui| {
                            if ui
                                .add_enabled(
                                    s.live() && !self.readonly,
                                    Button::new("Load receiver settings"),
                                )
                                .clicked()
                            {
                                self.dialog = Some(Dialog::Import(s.revision));
                                ui.close_menu();
                            }
                            if ui
                                .add_enabled(i >= 3 && !self.readonly, Button::new("Rename"))
                                .clicked()
                            {
                                self.name = name.clone();
                                self.dialog = Some(Dialog::Rename);
                                ui.close_menu();
                            }
                            if ui
                                .add_enabled(i >= 3 && !self.readonly, Button::new("Delete"))
                                .clicked()
                            {
                                self.dialog = Some(Dialog::Remove);
                                ui.close_menu();
                            }
                        });
                        if s.live() && s.turbo_caps & 4 != 0 {
                            let label = |n: u8| {
                                let state = if s.slot == n {
                                    "active"
                                } else if s.occupied & (1 << n) != 0 {
                                    "saved"
                                } else {
                                    "empty"
                                };
                                format!("Slot {} · {state}", n + 1)
                            };
                            ComboBox::from_id_salt("receiver_slot")
                                .width(142.)
                                .selected_text(label(self.target.unwrap_or(s.slot)))
                                .show_ui(ui, |ui| {
                                    for n in 0..3 {
                                        ui.selectable_value(
                                            &mut self.target,
                                            (n != s.slot).then_some(n),
                                            label(n),
                                        );
                                    }
                                    note(
                                        ui,
                                        "Apply activates the slot. Power off the pad to save.",
                                    );
                                });
                        }
                    });
                });
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.;
                    for (n, item) in guide::TABS.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(84., 36.), Sense::click());
                        let on = self.tab == n;
                        resp.widget_info(|| {
                            WidgetInfo::selected(
                                WidgetType::SelectableLabel,
                                resp.enabled(),
                                on,
                                *item,
                            )
                        });
                        focus_ring(ui, &resp);
                        let c = if on || resp.hovered() { BLUE } else { MUTE };
                        ui.painter().text(
                            r.center() - vec2(0., 3.),
                            Align2::CENTER_CENTER,
                            item,
                            FontId::proportional(15.),
                            c,
                        );
                        if on {
                            ui.painter()
                                .line_segment([r.left_bottom(), r.right_bottom()], (3., BLUE));
                        }
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.tab = n;
                        }
                    }
                });
                ui.add_space(6.);
                let was_open = self.diag_open;
                if workspace(
                    ui,
                    self.tab,
                    &mut self.lib.profiles[i].settings,
                    s,
                    !self.readonly,
                    &mut self.diag_open,
                ) {
                    self.guide = Some(guide::Page::Profiles);
                }
                if self.diag_open != was_open {
                    self.link.lock().unwrap().diag_detail = self.diag_open;
                }
            });
        self.dialog(ctx, s);
        if self.lib != old {
            self.save = Some(Instant::now());
        }
        if self
            .save
            .is_some_and(|t| t.elapsed() > Duration::from_millis(300))
        {
            self.persist();
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.persist();
    }
}
fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        // AppKit's default Quit menu bypasses winit CloseRequested.
        // Handle Command-Q here so it honors the same installation guard.
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            // Let macOS honor background launches while a game has focus.
            builder
                .with_default_menu(false)
                .with_activate_ignoring_other_apps(false);
        })),
        viewport: ViewportBuilder::default()
            .with_inner_size([1080., 710.])
            .with_min_inner_size([980., 590.]),
        ..Default::default()
    };
    eframe::run_native(
        "S3 Studio",
        opts,
        Box::new(|cc| Ok(Box::new(Studio::new(&cc.egui_ctx)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_cannot_redirect_an_edit_or_an_import() {
        let p = model::Settings::default();
        let mut s = Snapshot {
            active: Some(p),
            occupied: 3,
            ..Default::default()
        };
        s.data[1] = 1;
        let import = Dialog::Import(s.revision);
        let replace = Dialog::Replace(1, s.revision);
        assert!(import.valid(&s) && replace.valid(&s));
        assert!(!needs_replace(&s, 0, p));
        assert!(!needs_replace(&s, 2, p));
        assert!(needs_replace(&s, 1, p));
        s.revision += 1;
        s.slot = 1;
        s.active.as_mut().unwrap().extra.notify = true;
        assert!(needs_replace(&s, s.slot, p));
        assert!(!replace.valid(&s) && !import.valid(&s));
        s.data[1] = 0;
        assert!(!Dialog::Import(s.revision).valid(&s));
    }
}
