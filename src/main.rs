#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod device;
mod model;
#[cfg(target_os = "macos")]
mod overlay;
mod pad;
mod setup;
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
    Import,
}
struct Studio {
    setup: setup::Setup,
    link: Link,
    lib: Library,
    tab: usize,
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
            link: device::monitor(),
            lib,
            tab: 0,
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
                ui.add_space(28.);
                ui.horizontal(|ui| {
                    ui.add_space(3.);
                    ui.label(txt("GAME PROFILES", 12., FADE).strong());
                });
                ui.spacing_mut().item_spacing.y = 5.;
                ScrollArea::vertical()
                    .max_height((ui.available_height() - 236.).max(110.))
                    .show(ui, |ui| {
                        for (i, p) in self.lib.profiles.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 43.),
                                Sense::click(),
                            );
                            let on = i == self.lib.index && !self.setup.visible;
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
                    self.name.clear();
                    self.dialog = Some(Dialog::New);
                }
                ui.add_space(14.);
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
                    self.setup.open();
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 9.;
                    if s.live() {
                        ui.label(txt(format!("Battery   {}", s.battery()), 14., FADE));
                    } else {
                        ui.label(txt(
                            if s.active.is_some() {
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
                    ui.label(txt("DualShock 3", 17., WHITE).strong());
                    ui.add_space(6.);
                    let (r, _) = ui.allocate_exact_size(vec2(180., 1.), Sense::hover());
                    ui.painter().line_segment(
                        [r.left_top(), r.right_top()],
                        (1., Color32::from_rgb(59, 73, 97)),
                    );
                });
            });
    }
    fn footer(&mut self, ctx: &Context, s: &Snapshot) {
        let settings = self.lib.profiles[self.lib.index].settings;
        let active = s.active == Some(settings)
            && s.live()
            && s.turbo_state()
                .is_none_or(|(hz, on)| on && hz == settings.turbo_hz);
        let supported = device::compatible(&settings, &s.data, s.supports_r2);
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
                            "Applying…"
                        } else if active {
                            "Applied"
                        } else {
                            "Apply to receiver"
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
                            let mut l = self.link.lock().unwrap();
                            if l.live() && device::compatible(&settings, &l.data, l.supports_r2) {
                                l.request = Some(settings);
                                l.applying = true;
                                l.message.clear();
                            }
                        }
                        let message = if !self.error.is_empty() {
                            self.error.as_str()
                        } else if !s.error.is_empty() {
                            &s.error
                        } else if s.live() && !supported {
                            "Update receiver firmware to use these settings."
                        } else if !s.message.is_empty() && s.message != "Applied and verified" {
                            &s.message
                        } else if pending {
                            "Turn off the pad before unplugging to finish saving."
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
                        ui.label(txt(message, 13., MUTE));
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
            Dialog::Import => "Load receiver settings?",
        };
        let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
        Modal::new(Id::new("profile dialog")).show(ctx,|ui|{
            ui.set_width(340.);ui.heading(title);
            let mut ok=true;
            let mut enter=false;
            if matches!(kind,Dialog::New|Dialog::Rename){
                if kind==Dialog::New{note(ui,"Starts with a copy of the selected profile.");}
                let field=ui.add(TextEdit::singleline(&mut self.name).hint_text("Profile name").desired_width(f32::INFINITY));
                field.request_focus();
                enter=ui.input(|i|i.key_pressed(Key::Enter));
                let name=self.name.trim();
                ok=!name.is_empty() && !self.lib.profiles.iter().enumerate().any(|(i,p)|(kind==Dialog::New || self.lib.index!=i) && p.name.eq_ignore_ascii_case(name));
                if !ok && !name.is_empty(){note(ui,"Choose a different name.");}
            }else{
                note(ui,match kind { Dialog::Remove=>"This deletes the local copy. The receiver keeps its current settings.",Dialog::Import=>"Replace this local profile with the receiver’s active settings.",_=>"Restore the starting settings for this profile. Apply separately to change the receiver."});
            }
            if kind==Dialog::Import && !s.live(){ok=false;}
            ui.horizontal(|ui|{
                if ui.button("Cancel").clicked(){close=true;}
                let verb=match kind{Dialog::Remove=>"Delete",Dialog::Import=>"Load",Dialog::Reset=>"Reset",_=>"Save"};
                if ui.add_enabled(ok,Button::new(txt(verb,14.,WHITE)).fill(BLUE)).clicked() || (ok && enter){
                    let i=self.lib.index;
                    match kind{
                        Dialog::New=>{let settings=self.lib.profiles[i].settings;self.lib.profiles.push(Profile{name:self.name.trim().into(),settings});self.lib.index=self.lib.profiles.len()-1;},
                        Dialog::Rename=>self.lib.profiles[i].name=self.name.trim().into(),
                        Dialog::Remove=>{self.lib.profiles.remove(i);self.lib.index=0;},
                        Dialog::Reset=>self.lib.profiles[i].settings=Library::default().profiles.get(i).map(|p|p.settings).unwrap_or_default(),
                        Dialog::Import=>self.lib.profiles[i].settings=s.active.unwrap(),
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
        ctx.request_repaint_after(Duration::from_millis(if s.live() { 33 } else { 200 }));
        #[cfg(target_os = "macos")]
        if !self.setup.busy() && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.setup.busy() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        self.sidebar(ctx, s);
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
                        vec2(ui.available_width() - 190., 36.),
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
                                self.dialog = Some(Dialog::Import);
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
                    });
                });
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.;
                    for (n, item) in ["Sticks", "Triggers", "Motion", "Buttons", "Rumble"]
                        .iter()
                        .enumerate()
                    {
                        let on = self.tab == n;
                        let (r, resp) = ui.allocate_exact_size(vec2(84., 36.), Sense::click());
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
                workspace(
                    ui,
                    self.tab,
                    &mut self.lib.profiles[i].settings,
                    s,
                    !self.readonly,
                );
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
