use crate::{device::Snapshot, diag, model::*, pad};
use eframe::egui::*;
use std::ops::RangeInclusive;

#[path = "calibrate.rs"]
mod calibrate;
pub use calibrate::cancel_calibration;
#[path = "trigger.rs"]
mod trigger;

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
    percent_in(ui, name, value, 0..=max, tip);
}
fn percent_in(ui: &mut Ui, name: &str, value: &mut u8, range: RangeInclusive<u8>, tip: &str) {
    let label = ui
        .horizontal(|ui| {
            let label = ui.label(name).on_hover_text(tip).id;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    DragValue::new(value)
                        .suffix("%")
                        .range(range.clone())
                        .speed(0.5),
                )
                .labelled_by(label);
            });
            label
        })
        .inner;
    ui.spacing_mut().slider_width = ui.available_width();
    ui.scope(|ui| {
        // The handle scales with row height. 22 keeps it a clear, modest target.
        ui.spacing_mut().interact_size.y = 22.;
        ui.style_mut().visuals.widgets.inactive.bg_fill = LINE;
        ui.style_mut().visuals.widgets.inactive.fg_stroke = Stroke::new(1_f32, BLUE);
        ui.add(
            Slider::new(value, range)
                .show_value(false)
                .trailing_fill(true),
        )
        .labelled_by(label)
        .on_hover_text(tip);
    });
}
/// Buttons with their own stroke hide egui's keyboard focus, so draw it here.
pub fn focus_ring(ui: &Ui, resp: &Response) {
    if resp.has_focus() {
        ui.painter()
            .rect_stroke(resp.rect, 7, Stroke::new(2_f32, INK), StrokeKind::Outside);
    }
}
/// A menu of game buttons on the right of a labelled row.
fn destination(
    ui: &mut Ui,
    salt: impl std::hash::Hash,
    name: &str,
    value: &mut u8,
    disabled: bool,
) {
    ui.horizontal(|ui| {
        let label = ui.label(name).id;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            outputs(ui, salt, label, value, disabled);
        });
    });
}
fn outputs(ui: &mut Ui, salt: impl std::hash::Hash, label: Id, value: &mut u8, disabled: bool) {
    let count = BUTTONS.len() - usize::from(!disabled);
    ComboBox::from_id_salt(salt)
        .width(118.)
        .selected_text(BUTTONS[usize::from(*value).min(16)])
        .show_ui(ui, |ui| {
            for (n, &name) in BUTTONS[..count].iter().enumerate() {
                ui.selectable_value(value, n as u8, name);
            }
        })
        .response
        .labelled_by(label);
}
/// Extra options need a receiver that reports the v0.3 capability.
fn needs_update(ui: &mut Ui, s: &Snapshot) {
    if s.live() && s.turbo_caps & 4 == 0 {
        note(ui, "Requires receiver firmware v0.3 or later.");
    }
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
            let resp = ui.add_sized([width, 34.], b);
            focus_ring(ui, &resp);
            resp.widget_info(|| {
                let info = format!("{label_text}: {name}");
                WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), on, info)
            });
            if resp.clicked() {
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
    calibrate::show(ui, p, s);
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
            trigger::show(ui, p, s, i);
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
fn rumble(ui: &mut Ui, p: &mut Settings, s: &Snapshot) {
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
        ui.separator();
        title(ui, "Notifications");
        ui.checkbox(&mut p.extra.notify, "Rumble when I switch profiles or Turbo");
        note(ui, "A short pulse confirms controller shortcuts without looking away.");
        if p.extra.notify {
            needs_update(ui, s);
        }
    });
}
/// Why Turbo cannot run on this trigger, given the profile's other options.
fn turbo_conflict(p: &Settings, button: TurboButton) -> Option<&'static str> {
    match button {
        TurboButton::R1 if p.extra.toggles & R1 != 0 => {
            Some("R1 is a toggle. Set it back to Hold to use Turbo on R1.")
        }
        TurboButton::R1 if p.extra.shift == 5 => {
            Some("R1 is the Shift button. Choose another one to use Turbo on R1.")
        }
        TurboButton::R2 if p.extra.stage[1] != 0 || p.extra.reset[1] != 0 => {
            Some("Turn off the R2 full-press action and quick reset to use Turbo on R2.")
        }
        _ => None,
    }
}
const R1: u16 = 1 << 5;
/// Triggers and the D-pad cannot be toggles or Shift.
fn latchable(i: usize) -> bool {
    i < 12 && !matches!(i, 6 | 7)
}
/// Why a button cannot take on a held role, or None if it is free.
fn role_conflict(p: &Settings, i: usize) -> Option<&'static str> {
    if i == 5 && p.turbo_hz != 0 && p.turbo_button == TurboButton::R1 {
        Some("R1 uses Turbo")
    } else if usize::from(p.extra.shift) == i {
        Some("This is the Shift button")
    } else if p.extra.toggles & (1 << i) != 0 {
        Some("This is a toggle")
    } else {
        None
    }
}
fn shift(ui: &mut Ui, p: &mut Settings, s: &Snapshot) -> bool {
    let id = Id::new("shift layer view");
    let mut view: u8 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            title(ui, "Shift layer");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let old = p.extra.shift;
                let text = if old < 16 {
                    format!("Hold {}", BUTTONS[usize::from(old)])
                } else {
                    "Off".into()
                };
                ComboBox::from_id_salt("shift")
                    .width(118.)
                    .selected_text(text)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut p.extra.shift, 16, "Off");
                        for i in (0..12).filter(|&i| latchable(i)) {
                            let busy = role_conflict(p, i).filter(|_| usize::from(old) != i);
                            ui.add_enabled_ui(busy.is_none(), |ui| {
                                let resp =
                                    ui.selectable_value(&mut p.extra.shift, i as u8, BUTTONS[i]);
                                if let Some(why) = busy {
                                    resp.on_disabled_hover_text(why);
                                }
                            });
                        }
                    });
                if old == 16 && p.extra.shift < 16 {
                    p.extra.layer = p.map;
                } else if old < 16 && p.extra.shift == 16 {
                    // An unused layer must not make the profile need new firmware.
                    p.extra.layer = Extra::default().layer;
                }
            });
        });
        if p.extra.shift >= 16 {
            view = 0;
            note(ui, "Hold one button to give the others a second job.");
            return;
        }
        needs_update(ui, s);
        choices(ui, "Edit mapping", &mut view, &["Base", "Shift"]);
        if view == 1 {
            note(ui, "Used while you hold the Shift button.");
            if ui
                .add_enabled(p.extra.layer != p.map, Button::new("Copy base mapping"))
                .clicked()
            {
                p.extra.layer = p.map;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, view));
    view == 1
}
/// Switches one button between Hold and Toggle.
fn latch(ui: &mut Ui, p: &mut Settings, i: usize, latched: bool) {
    let bit = 1 << i;
    let on = p.extra.toggles & bit != 0;
    let busy = role_conflict(p, i).filter(|_| !on);
    let (text, fill, color) = match (on, latched) {
        (_, true) => ("Latched", BLUE, WHITE),
        (true, _) => ("Toggle", SKY, BLUE),
        _ => ("Hold", BG, MUTE),
    };
    let b = Button::new(txt(text, 12., color))
        .fill(fill)
        .stroke(Stroke::new(1_f32, if on { BLUE } else { LINE }))
        .corner_radius(7)
        .min_size(vec2(64., 28.));
    let resp = ui.add_enabled(busy.is_none(), b);
    focus_ring(ui, &resp);
    resp.widget_info(|| {
        let info = format!("Toggle {}", BUTTONS[i]);
        WidgetInfo::selected(WidgetType::Checkbox, busy.is_none(), on, info)
    });
    if resp.clicked() {
        p.extra.toggles ^= bit;
    }
    let resp =
        resp.on_hover_text("Hold works normally. Toggle stays pressed until the next press.");
    if let Some(why) = busy {
        resp.on_disabled_hover_text(why);
    }
}
fn turbo(ui: &mut Ui, p: &mut Settings, s: &Snapshot) {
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
                        let free = turbo_conflict(p, p.turbo_button).is_none();
                        for hz in TURBO_RATES {
                            ui.add_enabled_ui(hz == 0 || free, |ui| {
                                ui.selectable_value(&mut p.turbo_hz, hz, rate(hz));
                            });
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
                            let conflict = turbo_conflict(p, button).filter(|_| p.turbo_hz != 0);
                            ui.add_enabled_ui(conflict.is_none(), |ui| {
                                let resp = ui.selectable_value(&mut p.turbo_button, button, button.label());
                                if let Some(why) = conflict {
                                    resp.on_disabled_hover_text(why);
                                }
                            });
                        }
                    });
            });
        });
        if let Some(why) = turbo_conflict(p, p.turbo_button) {
            note(ui, why);
        }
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
}
fn buttons(ui: &mut Ui, p: &mut Settings, s: &Snapshot) {
    let shifted = shift(ui, p, s);
    if p.extra.toggles != 0 {
        needs_update(ui, s);
    }
    note(
        ui,
        "Click Hold to make a button stay pressed until you tap it again.",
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
                    let label = ui.label(txt(name, 15., if down { BLUE } else { INK })).id;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if usize::from(p.extra.shift) == i {
                            note(ui, "Shift button");
                            return;
                        }
                        let base = p.map[i];
                        let map = if shifted {
                            &mut p.extra.layer[i]
                        } else {
                            &mut p.map[i]
                        };
                        let changed = shifted && *map != base;
                        outputs(ui, ("map", shifted, i), label, map, true);
                        if changed {
                            ui.label(txt("Changed", 12., BLUE));
                        } else if !shifted && latchable(i) {
                            latch(ui, p, i, s.live() && s.latched & (1 << i) != 0);
                        }
                    });
                });
            }
        });
    });
}
pub fn page(ui: &mut Ui, n: usize, p: &mut Settings, s: &Snapshot) {
    // Imported profiles can hold combinations the controls below prevent.
    if let Some(problem) = p.problem() {
        ui.label(txt(problem, 14., INK).strong());
    }
    match n {
        0 => sticks(ui, p, s),
        1 => triggers(ui, p, s),
        2 => motion(ui, p, s),
        3 => buttons(ui, p, s),
        4 => rumble(ui, p, s),
        _ => turbo(ui, p, s),
    }
}

/// Card padding, header and both captions around the drawing, in points.
const MONITOR_CHROME: f32 = 146.;
/// Additional chrome for the live diagnostics summary row.
const DIAG_BAR_CHROME: f32 = 44.;
/// Additional chrome when the diagnostics details drawer is expanded.
const DIAG_DETAILS_CHROME: f32 = 136.;
/// Minimum height at which the pad silhouette's 11 pt labels stay unclipped above details.
const MIN_PAD_WITH_DIAG: f32 = 138.;
/// Room for calibration, a full stick card and its note beneath a stacked monitor.
const SETTINGS_ROOM: f32 = 590.;
const GAP: f32 = 16.;

/// Shows physical input over the receiver's applied report, independent of the
/// draft profile.
/// The card takes the available width and at most `max_height`.
pub fn monitor(ui: &mut Ui, s: &Snapshot, max_height: f32, diag_open: &mut bool) -> bool {
    let hint = crate::guide::slot_hint(s);
    // Allow one text row and the usual row gap for the profile shortcut.
    let hint_h = if hint.is_some() { 30. } else { 0. };
    let live = s.live();
    let diag_h = if live {
        DIAG_BAR_CHROME + if *diag_open { DIAG_DETAILS_CHROME } else { 0. }
    } else {
        0.
    };
    let pad_budget = max_height - MONITOR_CHROME - hint_h - diag_h;
    let show_pad = !live || !*diag_open || pad_budget >= MIN_PAD_WITH_DIAG;
    let mut open = false;
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            title(ui, "Controller monitor");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (state, dot) = if live {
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
        if show_pad {
            let width = ui.available_width();
            let height = (width * pad::SIZE.y / pad::SIZE.x).min(pad_budget).max(0.);
            let (r, resp) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, pad::describe(s)));
            pad::draw(ui.painter(), r, s);
        }
        if !live {
            // Reserve the second row so the drawing keeps its size on connect.
            ui.vertical_centered(|ui| {
                ui.set_min_height(50.);
                ui.add(Label::new(txt(pad::caption(s), 14., MUTE)).truncate());
            });
            return;
        }
        // The captions double as the legend for the drawing's two marks.
        for (physical, name, text) in [
            (true, "You press", pad::physical(s)),
            (false, "Game gets", pad::caption(s)),
        ] {
            // Text rows, not controls, so they need no pointer-sized height.
            ui.spacing_mut().interact_size.y = 20.;
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18., 18.), Sense::hover());
                pad::key(ui.painter(), r.center(), physical);
                ui.label(txt(name, 14., INK).strong());
                ui.add(Label::new(txt(&text, 14., MUTE)).truncate())
                    .on_hover_text(&text);
            });
        }
        if let Some(hint) = hint {
            open = ui.link(txt(hint, 14., BLUE)).clicked();
        }
        diag::bar(ui, &s.diag, diag_open);
        if *diag_open {
            diag::details(ui, &s.diag);
        }
    });
    open
}

/// Settings scroll while the monitor stays in view: above them in a tall
/// window, beside them otherwise.
pub fn workspace(
    ui: &mut Ui,
    tab: usize,
    p: &mut Settings,
    s: &Snapshot,
    enabled: bool,
    diag_open: &mut bool,
) -> bool {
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
        let open = monitor(ui, s, area.height() - SETTINGS_ROOM - GAP, diag_open);
        ui.add_space(GAP - ui.spacing().item_spacing.y);
        settings(ui);
        open
    } else {
        let split = area.right() - area.width() * 0.53;
        let left = area.with_max_x(split - GAP);
        ui.scope_builder(UiBuilder::new().max_rect(left), &mut settings);
        ui.scope_builder(UiBuilder::new().max_rect(area.with_min_x(split)), |ui| {
            monitor(ui, s, area.height(), diag_open)
        })
        .inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lays out the workspace headlessly and returns its area and used bounds.
    fn lay_out(size: Vec2, tab: usize, s: &Snapshot, mut diag_open: bool) -> (Rect, Rect) {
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
                    workspace(ui, tab, &mut Settings::default(), s, true, &mut diag_open);
                    found = (area, ui.min_rect());
                });
            });
        }
        found
    }
    /// Drives one settings tab with real pointer events.
    struct Bench {
        ctx: Context,
        tab: usize,
        p: Settings,
        s: Snapshot,
    }
    impl Bench {
        fn new(tab: usize) -> Self {
            let ctx = Context::default();
            theme(&ctx);
            Self {
                ctx,
                tab,
                p: Settings::default(),
                s: Snapshot::default(),
            }
        }
        fn frame(&mut self, events: Vec<Event>) -> FullOutput {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(812., 460.))),
                events,
                ..Default::default()
            };
            self.ctx.clone().run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| page(ui, self.tab, &mut self.p, &self.s));
            })
        }
        fn find(&mut self, label: &str, nth: usize) -> Option<Pos2> {
            self.frame(vec![]);
            let out = self.frame(vec![]);
            let mut texts = out.shapes.iter().filter_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            });
            texts.nth(nth)
        }
        fn click_nth(&mut self, label: &str, nth: usize) {
            let pos = self
                .find(label, nth)
                .unwrap_or_else(|| panic!("{label} not visible"));
            for pressed in [true, false] {
                self.frame(vec![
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
        fn click(&mut self, label: &str) {
            self.click_nth(label, 0);
        }
        fn send(&mut self, count: u32, raw: [u8; 4]) {
            self.s.active = Some(self.p);
            self.s.data[1] = 1;
            self.s.data[5..9].copy_from_slice(&raw);
            self.s.data[25..29].copy_from_slice(&count.to_le_bytes());
            self.frame(vec![]);
        }
    }
    #[test]
    fn toggle_and_shift_cannot_share_a_button() {
        let mut b = Bench::new(3);
        b.p.map[1] = 3;
        b.click("Hold"); // Cross
        assert_eq!(b.p.extra.toggles, 1);
        b.click("Off");
        // The menu's Cross paints after the mapping row and its destination.
        b.click_nth("Cross", 2);
        assert_eq!(b.p.extra.shift, 16, "a toggle is not offered as Shift");
        b.p.extra.toggles = 0;
        if b.find("Circle", 2).is_none() {
            b.click("Off");
        }
        b.click_nth("Cross", 2);
        assert_eq!(b.p.extra.shift, 0);
        assert_eq!(b.p.extra.layer, b.p.map, "starts as a copy of the base");
        assert_eq!(b.p.problem(), None);
    }
    #[test]
    fn turbo_is_blocked_while_its_trigger_has_another_role() {
        for setup in [
            |p: &mut Settings| p.extra.toggles = R1,
            |p: &mut Settings| p.extra.shift = 5,
        ] {
            let mut b = Bench::new(5);
            setup(&mut b.p);
            b.click("Off");
            b.click("8 taps/s");
            assert_eq!(b.p.turbo_hz, 0);
            assert_eq!(b.p.problem(), None);
        }
    }
    #[test]
    fn trigger_options_respect_their_prerequisites() {
        let mut b = Bench::new(1);
        b.click("R · Quick reset");
        assert_eq!(b.p.extra.reset, [0, 0], "needs a threshold");
        b.click("2 · Full-press action");
        assert_eq!(b.p.extra.stage, [90, 0]);
        b.click("2 · Full-press action");
        b.p.hair[0] = 12;
        b.click("R · Quick reset");
        assert_eq!((b.p.extra.stage, b.p.extra.reset), ([0, 0], [10, 0]));
        assert_eq!(b.p.problem(), None);

        let mut b = Bench::new(1);
        b.p.turbo_hz = 8;
        b.p.turbo_button = TurboButton::R2;
        b.click_nth("2 · Full-press action", 1);
        assert_eq!(b.p.extra.stage, [0, 0], "R2 Turbo owns the trigger");
    }
    #[test]
    fn notifications_are_opt_in() {
        let mut b = Bench::new(4);
        assert!(!b.p.extra.notify);
        b.click("Rumble when I switch profiles or Turbo");
        assert!(b.p.extra.notify);
    }
    #[test]
    fn calibration_changes_the_draft_only_after_review() {
        let mut b = Bench::new(0);
        b.click("Calibrate");
        assert!(
            b.find("Calibration", 0).is_some(),
            "needs a live controller"
        );
        b.send(1, [128; 4]);
        b.click("Calibrate");
        let mut n = 1;
        for _ in 0..45 {
            n += 1;
            b.send(n, [130, 125, 128, 128]);
        }
        b.click("Finish");
        assert!(
            b.find("Finish", 0).is_some(),
            "cannot finish without a sweep"
        );
        for k in 0..96 {
            n += 1;
            let v = Vec2::angled(k as f32 / 96. * std::f32::consts::TAU) * 120.;
            let [x, y] = [v.x, v.y].map(|v| (128. + v) as u8);
            b.send(n, [x, y, x, y]);
        }
        b.click("Finish");
        assert_eq!(b.p, Settings::default());
        b.click("Use calibration");
        assert_eq!(b.p.extra.center, [130, 125, 128, 128]);
        assert_eq!(b.p.problem(), None);
        b.click("Clear");
        assert_eq!(b.p, Settings::default());
    }

    #[test]
    fn turbo_and_burst_only_change_the_draft() {
        let mut b = Bench::new(5);
        for label in ["Off", "8 taps/s", "R1", "R2", "5 taps", "Vary timing"] {
            b.click(label);
        }
        assert_eq!(
            b.p,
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
        live.turbo_caps = 7;
        live.latched = 0x0f3f;
        live.diag = diag::Diagnostics {
            health: diag::LinkHealth::Good,
            reason: "Steady wireless link",
            has_timing: true,
            has_d0: true,
            has_d1: true,
            rate_hz: Some(44.4),
            median_interval_ms: Some(22.5),
            jitter_ms: Some(1.3),
            max_interval_ms: Some(25.0),
            observed_intervals: 120,
            window_reports: 132,
            skipped_samples: 12,
            crc_total: Some(23),
            crc_recent: Some(3),
            crc_per_sec: Some(1.0),
            late_total: Some(0),
            late_recent: Some(0),
            temp_c: Some(41.2),
            stalled: false,
            recent_intervals_us: vec![22_500; 32],
        };
        // Workspace sizes for the minimum, default and tall windows, after
        // removing the sidebar, header and footer.
        for size in [vec2(712., 340.), vec2(812., 460.), vec2(712., 1120.)] {
            for tab in 0..6 {
                for s in [&live, &Snapshot::default()] {
                    for diag_open in [false, true] {
                        let (area, used) = lay_out(size, tab, s, diag_open);
                        assert!(
                            area.expand(1.).contains_rect(used),
                            "{size:?} tab {tab} diag_open={diag_open}: {used:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn diagnostics_drawer_toggles_from_monitor_bar() {
        let ctx = Context::default();
        theme(&ctx);
        let mut s = Snapshot {
            active: Some(Settings::default()),
            ..Snapshot::default()
        };
        s.data[1] = 1;
        s.diag = diag::Diagnostics {
            health: diag::LinkHealth::Fair,
            reason: "Elevated interval jitter",
            has_timing: true,
            has_d0: true,
            has_d1: true,
            rate_hz: Some(43.2),
            median_interval_ms: Some(22.5),
            jitter_ms: Some(7.5),
            max_interval_ms: Some(32.5),
            observed_intervals: 24,
            window_reports: 120,
            skipped_samples: 96,
            crc_total: Some(14),
            crc_recent: Some(6),
            crc_per_sec: Some(2.0),
            late_total: Some(0),
            late_recent: Some(0),
            temp_c: Some(42.0),
            stalled: false,
            recent_intervals_us: vec![22_500, 30_000, 22_500, 22_500],
        };
        let mut diag_open = false;
        let run = |events, open: &mut bool| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(812., 460.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().frame(Frame::new()).show(ctx, |ui| {
                        workspace(ui, 0, &mut Settings::default(), &s, true, open);
                    });
                },
            )
        };
        run(vec![], &mut diag_open);
        let out = run(vec![], &mut diag_open);
        let pos = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(t) if t.galley.text() == "Details" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("Details toggle should be visible");
        for pressed in [true, false] {
            run(
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
                &mut diag_open,
            );
        }
        assert!(diag_open, "Clicking Details expands diagnostics");
        let expanded = run(vec![], &mut diag_open);
        assert!(expanded.shapes.iter().any(|shape| matches!(
            &shape.shape,
            Shape::Text(t) if t.galley.text() == "Jitter (p95)"
        )));
    }
}
