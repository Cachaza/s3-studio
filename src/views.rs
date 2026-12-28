use crate::{device::Snapshot, model::*, pad};
use eframe::egui::*;

pub const INK: Color32 = Color32::from_rgb(25, 34, 52);
pub const BLUE: Color32 = Color32::from_rgb(42, 91, 224);
pub const MUTE: Color32 = Color32::from_rgb(89, 104, 126);
pub const LINE: Color32 = Color32::from_rgb(216, 223, 234);
pub const BG: Color32 = Color32::from_rgb(245, 247, 251);
pub const WHITE: Color32 = Color32::WHITE;
pub const SKY: Color32 = Color32::from_rgb(229, 237, 255);
pub const MINT: Color32 = Color32::from_rgb(83, 224, 175);
pub const FADE: Color32 = Color32::from_rgb(175, 189, 211);

pub fn theme(ctx: &Context) {
    let mut style = Style {
        visuals: Visuals::light(),
        ..Default::default()
    };
    style.visuals.override_text_color = Some(INK);
    style.visuals.selection.bg_fill = BLUE;
    style.visuals.selection.stroke = Stroke::new(1_f32, WHITE);
    style.visuals.widgets.inactive.bg_fill = BG;
    style.visuals.widgets.inactive.weak_bg_fill = BG;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1_f32, LINE);
    style.visuals.widgets.hovered.weak_bg_fill = SKY;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1_f32, BLUE);
    style.visuals.widgets.active.bg_fill = BLUE;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
    style.spacing.item_spacing = vec2(10., 10.);
    style.spacing.button_padding = vec2(12., 7.);
    style.spacing.interact_size.y = 30.;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    ctx.set_style(style);
}
pub fn txt(s: impl Into<String>, size: f32, c: Color32) -> RichText {
    RichText::new(s).size(size).color(c)
}
pub fn card() -> Frame {
    Frame::new()
        .fill(WHITE)
        .stroke(Stroke::new(1_f32, LINE))
        .corner_radius(14)
        .inner_margin(20)
}
pub fn title(ui: &mut Ui, name: &str) {
    ui.label(txt(name, 19., INK).strong());
}
pub fn note(ui: &mut Ui, s: &str) {
    ui.label(txt(s, 14., MUTE));
}

pub fn logo(p: &Painter, c: Pos2) {
    p.rect_filled(Rect::from_center_size(c, vec2(37., 37.)), 11, BLUE);
    let at = |x, y| c + vec2(x, y);
    let mut points = vec![];
    for (x, y) in [
        (-12., 5.),
        (-10., -5.),
        (-7., -8.),
        (-4., -8.),
        (-2., -7.),
        (2., -7.),
        (4., -8.),
        (7., -8.),
        (10., -5.),
        (12., 5.),
        (11., 8.),
        (8., 8.),
        (4., 4.),
        (-4., 4.),
        (-8., 8.),
        (-11., 8.),
        (-12., 5.),
    ] {
        points.push(at(x, y))
    }
    p.add(Shape::line(points, Stroke::new(1.7_f32, WHITE)));
    for d in [vec2(3., 0.), vec2(0., 3.)] {
        p.line_segment([at(-5., -1.) - d, at(-5., -1.) + d], (1.7, WHITE));
    }
    for (x, y) in [(4., 0.), (7., -3.)] {
        p.circle_filled(at(x, y), 1.35, WHITE);
    }
}

pub fn profile_icon(p: &Painter, c: Pos2, i: usize, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    if i == 0 {
        for y in [-5., 0., 5.] {
            p.line_segment([c + vec2(-8., y), c + vec2(8., y)], s);
            p.circle_filled(c + vec2(if y == 0. { 4. } else { -3. }, y), 2., color);
        }
    } else if i == 1 {
        p.circle_stroke(c, 7., s);
        p.circle_filled(c, 1.8, color);
        for d in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
            p.line_segment([c + 5. * d, c + 10. * d], s);
        }
    } else if i == 2 {
        p.circle_stroke(c, 8., s);
        p.circle_filled(c, 2.4, color);
        for d in [vec2(8., -2.), vec2(-8., -2.), vec2(0., 8.)] {
            p.line_segment([c, c + d], s);
        }
    } else {
        p.rect_stroke(
            Rect::from_center_size(c, vec2(15., 16.)),
            3,
            s,
            StrokeKind::Inside,
        );
        p.line_segment([c - vec2(4., 1.), c + vec2(4., -1.)], s);
    }
}

pub fn percent(ui: &mut Ui, name: &str, value: &mut u8, max: u8, tip: &str) {
    ui.horizontal(|ui| {
        ui.label(name).on_hover_text(tip);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(DragValue::new(value).suffix("%").range(0..=max).speed(0.5));
        });
    });
    ui.spacing_mut().slider_width = ui.available_width();
    ui.scope(|ui| {
        // The handle scales with row height. 22 keeps it a clear, modest target.
        ui.spacing_mut().interact_size.y = 22.;
        ui.style_mut().visuals.widgets.inactive.bg_fill = LINE;
        ui.style_mut().visuals.widgets.inactive.fg_stroke = Stroke::new(1_f32, BLUE);
        ui.add(
            Slider::new(value, 0..=max)
                .show_value(false)
                .trailing_fill(true),
        )
        .on_hover_text(tip);
    });
}
fn choices(ui: &mut Ui, label_text: &str, value: &mut u8, options: &[&str]) {
    ui.label(label_text);
    let width = (ui.available_width() - 6. * (options.len() - 1) as f32) / options.len() as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        for (i, &name) in options.iter().enumerate() {
            let on = *value == i as u8;
            let b = Button::new(txt(name, 14., if on { BLUE } else { MUTE }))
                .fill(if on { SKY } else { BG })
                .stroke(Stroke::new(1_f32, if on { BLUE } else { LINE }))
                .corner_radius(7);
            if ui.add_sized([width, 34.], b).clicked() {
                *value = i as u8
            }
        }
    });
}
fn scope(ui: &mut Ui, p: &Settings, i: usize, s: &Snapshot) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.), Sense::hover());
    let pen = ui.painter();
    let radius = (r.width() * 0.21).min(63.);
    let c = pos2(r.left() + radius + 8., r.center().y);
    pen.circle_filled(c, radius, BG);
    for k in [0.5, 1.] {
        pen.circle_stroke(c, radius * k, Stroke::new(1_f32, LINE));
    }
    for d in [Vec2::X, Vec2::Y] {
        pen.line_segment([c - d * radius, c + d * radius], (1., LINE));
    }
    if p.dead[i] > 0 {
        pen.circle(
            c,
            radius * f32::from(p.dead[i]) / 100.,
            Color32::from_rgba_unmultiplied(55, 99, 240, 40),
            (1., BLUE),
        );
    }
    let pos = |n: usize| {
        vec2(
            s.data[n + i * 2] as f32 - 128.,
            s.data[n + i * 2 + 1] as f32 - 128.,
        )
    };
    if s.live() {
        pen.circle_stroke(c + pos(5) * radius / 128., 6., (2., MUTE));
        pen.circle_filled(c + pos(14) * radius / 128., 4.5, BLUE);
    } else {
        pen.circle_stroke(c, 4., (1.8, MUTE));
    }
    let graph = Rect::from_min_max(
        pos2(c.x + radius + 28., r.top() + 24.),
        pos2(r.right() - 8., r.bottom() - 32.),
    );
    for n in 0..=4 {
        let t = n as f32 / 4.;
        let x = graph.left() + graph.width() * t;
        let y = graph.top() + graph.height() * t;
        pen.line_segment([pos2(x, graph.top()), pos2(x, graph.bottom())], (1., LINE));
        pen.line_segment([pos2(graph.left(), y), pos2(graph.right(), y)], (1., LINE));
    }
    let pt = |t: f32, v: f32| {
        pos2(
            graph.left() + graph.width() * t,
            graph.bottom() - graph.height() * v,
        )
    };
    pen.line_segment([pt(0., 0.), pt(1., 1.)], (1., FADE));
    let dead = f32::from(p.dead[i]) / 100.;
    let anti = f32::from(p.anti[i]) / 100.;
    let mut points = vec![pt(0., 0.), pt(dead, 0.)];
    for n in 0..=100 {
        let t = n as f32 / 100.;
        let shaped = match p.curve[i] {
            1 => t * t,
            2 => t * (2. - t),
            _ => t,
        };
        points.push(pt(dead + t * (1. - dead), anti + (1. - anti) * shaped));
    }
    pen.add(Shape::line(points, Stroke::new(2.5_f32, BLUE)));
    pen.text(
        graph.center_bottom() + vec2(0., 9.),
        Align2::CENTER_TOP,
        "Response",
        FontId::proportional(12.),
        MUTE,
    );
}
/// Two cards side by side, or stacked once a card would be too narrow for its
/// scope, three-way choices and mapping menus (about 290 points).
fn pair(ui: &mut Ui, mut add: impl FnMut(usize, &mut Ui)) {
    if ui.available_width() >= 590. {
        ui.columns(2, |cols| {
            for (i, ui) in cols.iter_mut().enumerate() {
                add(i, ui);
            }
        });
    } else {
        for i in 0..2 {
            add(i, ui);
        }
    }
}
fn sticks(ui: &mut Ui, p: &mut Settings, s: &Snapshot) {
    pair(ui, |i, ui| {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            title(ui, if i == 0 { "Left stick" } else { "Right stick" });
            scope(ui, p, i, s);
            percent(
                ui,
                "Deadzone",
                &mut p.dead[i],
                99,
                "Ignore movement around the center to remove drift.",
            );
            percent(
                ui,
                "Anti-deadzone",
                &mut p.anti[i],
                100,
                "Minimum output after the deadzone. Raise to overcome a game's own threshold.",
            );
            choices(ui, "Response curve", &mut p.curve[i], &CURVES);
            choices(
                ui,
                "Stabilization",
                &mut p.stabilization[i],
                &["Off", "1", "2", "3"],
            );
            note(
                ui,
                "Ignore jitter up to this many stick steps. Start at 1 for fine aim.",
            );
        });
    });
    note(ui,"The ring shows the physical stick. The blue dot shows applied output. Curves preview your edits.");
}
fn triggers(ui: &mut Ui, p: &mut Settings, s: &Snapshot) {
    pair(ui, |i, ui| {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            title(
                ui,
                if i == 0 {
                    "L2   ·   Left trigger"
                } else {
                    "R2   ·   Right trigger"
                },
            );
            for (name, offset) in [("Physical travel", 9), ("Applied output", 18)] {
                let v = s.data[offset + i] as f32 / 255.;
                ui.horizontal(|ui| {
                    ui.label(name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        note(
                            ui,
                            &if s.live() {
                                format!("{:.0}%", 100. * v)
                            } else {
                                "—".into()
                            },
                        );
                    });
                });
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 10.), Sense::hover());
                ui.painter().rect_filled(r, 5, LINE);
                if v > 0. {
                    ui.painter().rect_filled(
                        Rect::from_min_size(r.min, vec2(r.width() * v, r.height())),
                        5,
                        BLUE,
                    );
                }
            }
            ui.add_space(12.);
            percent(
                ui,
                "Hair-trigger threshold",
                &mut p.hair[i],
                100,
                "0% keeps full analog travel.",
            );
            note(
                ui,
                if p.hair[i] == 0 {
                    "Analog travel is preserved."
                } else {
                    "Full press at the threshold. Released below it."
                },
            );
        });
    });
    note(
        ui,
        "Use 0% for racing games. Try a low threshold for a faster digital press in shooters.",
    );
}
fn motion(ui: &mut Ui, p: &mut Settings, s: &Snapshot) {
    card().show(ui,|ui|{
        ui.set_width(ui.available_width());
        title(ui,"Gyroscope aiming");
        note(ui,"Turn the controller left or right to steer the right stick. The DS3 has a single yaw axis.");
        choices(ui,"Activation",&mut p.aim,&["Off","Hold L2","Always"]);
        percent(ui,"Sensitivity",&mut p.gain,200,"At 100%, 90 degrees per second gives full stick travel.");
        ui.checkbox(&mut p.invert,"Invert horizontal aim");
        ui.separator();
        let yaw=i16::from_le_bytes([s.data[23],s.data[24]]) as f32/16.;
        if !s.live(){note(ui,"Connect with PS to monitor rotation.")}
        else if s.data[3]==0{note(ui,"Calibrating. Set the controller down for a few seconds.")}
        else{ui.label(format!("Yaw rate   {yaw:+.1}°/s")); }
    });
}
fn rumble(ui: &mut Ui, p: &mut Settings) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        title(ui, "Rumble strength");
        note(
            ui,
            "Scale the vibration requested by the game. Turn both motors off to conserve battery.",
        );
        ui.add_space(10.);
        percent(
            ui,
            "Large motor",
            &mut p.strong,
            100,
            "0% mutes the large motor.",
        );
        ui.checkbox(&mut p.weak, "Enable small motor");
        note(ui, "The small motor supports on and off only.");
        ui.separator();
        choices(ui, "Adaptive rumble", &mut p.adaptive, &["Off","Hold L1","Hold L2"]);
        note(ui,"Choose your physical aim button. Holding it halves the large motor and mutes the small one.");
    });
}
fn buttons(ui: &mut Ui, p: &mut Settings, s: &Snapshot) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            title(ui, "Turbo");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let rate = |hz: u8| {
                    if hz == 0 {
                        "Off".to_owned()
                    } else {
                        format!("{hz} taps/s")
                    }
                };
                // Make all eleven rates reachable without scrolling at the minimum window height.
                let row_height = ui.spacing().interact_size.y;
                ComboBox::from_id_salt("turbo_hz")
                    .height(row_height * TURBO_RATES.len() as f32)
                    .width(148.)
                    .selected_text(rate(p.turbo_hz))
                    .show_ui(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        for hz in TURBO_RATES {
                            ui.selectable_value(&mut p.turbo_hz, hz, rate(hz));
                        }
                    });
            });
        });
        ui.horizontal(|ui|{
            ui.label("Trigger button");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("turbo_button")
                    .width(148.)
                    .selected_text(p.turbo_button.label())
                    .show_ui(ui,|ui|{
                        for button in [TurboButton::R1,TurboButton::R2] {
                            ui.selectable_value(&mut p.turbo_button,button,button.label());
                        }
                    });
            });
        });
        if p.turbo_button==TurboButton::R2 {
            if s.live() && s.turbo_caps & 1 == 0 {
                note(ui,"R2 requires receiver firmware v0.2.5 or later.");
            } else {
                note(ui,"Turbo sends full R2 presses. Pause for normal trigger travel.");
            }
        }
        if p.turbo_hz==0 {
            p.burst=0;
            p.vary_timing=false;
        } else {
            choices(ui,"Behavior",&mut p.burst,&["Hold","3 taps","5 taps"]);
            ui.checkbox(&mut p.vary_timing,"Vary timing");
            if p.vary_timing {
                if s.live() && s.turbo_caps & 2 == 0 {
                    note(ui,"Vary timing requires receiver firmware v0.2.6 or later.");
                } else {
                    note(ui,"Gaps vary by up to 8% while keeping the same average rate.");
                }
            }
            if p.burst!=0 {
                note(ui,"One tap starts a burst. Press PS to cancel.");
            }
        }
        if let Some((hz, on)) = s.turbo_state() {
            let trigger=s.active.unwrap().turbo_button.label();
            let state = if on { "Active" } else { "Paused" };
            ui.label(
                txt(
                    format!("{trigger}  ·  {state}  ·  {hz} taps/s"),
                    15.,
                    if on { BLUE } else { INK },
                )
                .strong(),
            );
            if s.data[31]&8!=0 {
                note(ui,&format!("PS + {trigger} pauses or resumes. PS + Up or Down changes speed. LED 2 means active."));
            } else {
                note(ui,"Hold PS and tap R1 to pause or resume. Update firmware for live speed changes.");
            }
        } else if s.live() && s.data[31] & 2 == 0 && p.turbo_hz != 0 {
            note(
                ui,
                "Hold R1 to repeat. Update the receiver to v0.2.2 for the PS + R1 shortcut.",
            );
        } else {
            note(
                ui,
                "Choose a rate and apply to enable Turbo. Use only where allowed.",
            );
        }
    });
    note(
        ui,
        "Choose what each button sends. PS stays available for power and pairing.",
    );
    pair(ui, |col, ui| {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let keys = u16::from_le_bytes([s.data[12], s.data[13]]);
            let hat = [1u16, 3, 2, 6, 4, 12, 8, 9, 0]
                .get(s.data[11] as usize)
                .copied()
                .unwrap_or(0);
            for (j, &name) in BUTTONS[col * 8..col * 8 + 8].iter().enumerate() {
                let i = col * 8 + j;
                let down = s.live() && ((keys & 4095) | (hat << 12)) & (1 << i) != 0;
                ui.horizontal(|ui| {
                    ui.label(txt(name, 15., if down { BLUE } else { INK }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ComboBox::from_id_salt(("map", i))
                            .width(148.)
                            .selected_text(BUTTONS[p.map[i] as usize])
                            .show_ui(ui, |ui| {
                                for (n, &opt) in BUTTONS.iter().enumerate() {
                                    ui.selectable_value(&mut p.map[i], n as u8, opt);
                                }
                            });
                    });
                });
            }
        });
    });
}
pub fn page(ui: &mut Ui, n: usize, p: &mut Settings, s: &Snapshot) {
    match n {
        0 => sticks(ui, p, s),
        1 => triggers(ui, p, s),
        2 => motion(ui, p, s),
        3 => buttons(ui, p, s),
        _ => rumble(ui, p),
    }
}

/// Card padding, header and caption around the drawing, in points.
const MONITOR_CHROME: f32 = 116.;
/// Room for a full stick card and its note beneath a stacked monitor.
const SETTINGS_ROOM: f32 = 490.;
const GAP: f32 = 16.;

/// Shows the receiver's applied report, independent of the draft profile.
/// The card takes the available width and at most `max_height`.
pub fn monitor(ui: &mut Ui, s: &Snapshot, max_height: f32) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            title(ui, "Controller monitor");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (state, dot) = if s.live() {
                    ("Live output", MINT)
                } else if s.active.is_some() {
                    ("Waiting for PS", BLUE)
                } else {
                    ("Disconnected", FADE)
                };
                note(ui, state);
                let (r, _) = ui.allocate_exact_size(vec2(8., 10.), Sense::hover());
                ui.painter().circle_filled(r.center(), 4., dot);
            });
        });
        let width = ui.available_width();
        let height = (width * pad::SIZE.y / pad::SIZE.x)
            .min(max_height - MONITOR_CHROME)
            .max(0.);
        let (r, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        pad::draw(ui.painter(), r, s);
        ui.vertical_centered(|ui| {
            ui.add(Label::new(txt(pad::caption(s), 14., MUTE)).truncate());
        });
    });
}

/// Settings scroll while the monitor stays in view: above them in a tall
/// window, beside them otherwise.
pub fn workspace(ui: &mut Ui, tab: usize, p: &mut Settings, s: &Snapshot, enabled: bool) {
    let area = ui.available_rect_before_wrap();
    let mut settings = |ui: &mut Ui| {
        ScrollArea::vertical()
            .id_salt(tab)
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| page(ui, tab, p, s));
            });
    };
    // At 1.2 the stacked monitor still gets a useful height at minimum width.
    if area.height() > area.width() * 1.2 {
        monitor(ui, s, area.height() - SETTINGS_ROOM - GAP);
        ui.add_space(GAP - ui.spacing().item_spacing.y);
        settings(ui);
    } else {
        let split = area.right() - area.width() * 0.53;
        let left = area.with_max_x(split - GAP);
        ui.scope_builder(UiBuilder::new().max_rect(left), &mut settings);
        ui.scope_builder(UiBuilder::new().max_rect(area.with_min_x(split)), |ui| {
            monitor(ui, s, area.height())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lays out the workspace headlessly and returns its area and used bounds.
    fn lay_out(size: Vec2, tab: usize, s: &Snapshot) -> (Rect, Rect) {
        let ctx = Context::default();
        theme(&ctx);
        let mut found = (Rect::NOTHING, Rect::NOTHING);
        // Egui settles sizes on the second pass.
        for _ in 0..2 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().frame(Frame::new()).show(ctx, |ui| {
                    let area = ui.max_rect();
                    workspace(ui, tab, &mut Settings::default(), s, true);
                    found = (area, ui.min_rect());
                });
            });
        }
        found
    }
    #[test]
    fn turbo_and_burst_only_change_the_draft() {
        let ctx = Context::default();
        theme(&ctx);
        let mut p = Settings::default();
        let mut frame = |events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(812., 460.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default()
                        .show(ctx, |ui| buttons(ui, &mut p, &Snapshot::default()));
                },
            )
        };
        for label in ["Off", "8 taps/s", "R1", "R2", "5 taps", "Vary timing"] {
            frame(vec![]);
            let pos = frame(vec![])
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == label => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .expect("rate visible");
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
        }
        assert_eq!(
            p,
            Settings {
                turbo_hz: 8,
                turbo_button: TurboButton::R2,
                vary_timing: true,
                burst: 2,
                ..Default::default()
            }
        );
    }

    #[test]
    fn workspace_fits_without_page_scrolling() {
        let mut live = Snapshot {
            active: Some(Settings::default()),
            ..Snapshot::default()
        };
        live.data[1] = 1;
        // Workspace sizes for the minimum, default and tall windows, after
        // removing the sidebar, header and footer.
        for size in [vec2(712., 340.), vec2(812., 460.), vec2(712., 1120.)] {
            for tab in 0..5 {
                for s in [&live, &Snapshot::default()] {
                    let (area, used) = lay_out(size, tab, s);
                    assert!(
                        area.expand(1.).contains_rect(used),
                        "{size:?} tab {tab}: {used:?}"
                    );
                }
            }
        }
    }
}
