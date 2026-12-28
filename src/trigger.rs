//! Trigger stages and reset: draft controls and a live preview of the draft.
use super::*;

/// Starting points for a new stage or reset, both estimates to adjust by feel.
const FULL: u8 = 90;
const BACK: u8 = 10;

/// Mirrors the receiver's press and reset rules for the preview. `turn` is the
/// peak while pressed and the trough after a reset, in physical units.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Trace {
    down: bool,
    armed: bool,
    turn: u8,
}
impl Trace {
    fn step(&mut self, v: u8, hair: u8, reset: u8) {
        let past = |from: u8, to: u8| u32::from(to - from) * 100 >= 255 * u32::from(reset);
        if v == 0 || u32::from(v) * 100 < 255 * u32::from(hair) {
            *self = Self::default();
        } else if !self.armed {
            *self = Self {
                down: true,
                armed: true,
                turn: v,
            };
        } else if reset == 0 {
            self.down = true;
            self.turn = v;
        } else if self.down {
            self.turn = self.turn.max(v);
            if past(v, self.turn) {
                self.down = false;
                self.turn = v;
            }
        } else {
            self.turn = self.turn.min(v);
            if past(self.turn, v) {
                self.down = true;
                self.turn = v;
            }
        }
    }
    fn label(self, v: u8, stage: u8) -> &'static str {
        if stage != 0 && u32::from(v) * 100 >= 255 * u32::from(stage) {
            "Full press"
        } else if self.down {
            "Pressed"
        } else if self.armed {
            "Reset. Squeeze to press again"
        } else {
            "Released"
        }
    }
}

fn travel(ui: &mut Ui, name: &str, v: Option<u8>, marks: &[(&str, f32)]) {
    let value = v.map_or("—".into(), |v| format!("{:.0}%", f32::from(v) / 2.55));
    ui.horizontal(|ui| {
        ui.label(name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| note(ui, &value));
    });
    let tall = if marks.is_empty() { 10. } else { 26. };
    let (area, resp) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    resp.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::ProgressIndicator,
            true,
            format!("{name} {value}"),
        )
    });
    let r = Rect::from_min_size(area.min, vec2(area.width(), 10.));
    let p = ui.painter();
    p.rect_filled(r, 5, LINE);
    let mut fill = r;
    fill.set_width(r.width() * f32::from(v.unwrap_or(0)) / 255.);
    p.rect_filled(fill, 5, BLUE);
    let mut edge = f32::MIN;
    for &(label, at) in marks {
        let x = r.left() + r.width() * at.clamp(0., 1.);
        p.line_segment([pos2(x, r.top() - 2.), pos2(x, r.bottom() + 3.)], (2., INK));
        // Neighbouring marks keep their lines. Labels move aside to stay legible.
        let text = x.clamp(r.left() + 5., r.right() - 5.).max(edge + 12.);
        edge = text;
        p.text(
            pos2(text, area.bottom()),
            Align2::CENTER_BOTTOM,
            label,
            FontId::proportional(12.),
            INK,
        );
    }
}

/// `fits` explains why the option cannot be switched on, if it cannot.
fn option(ui: &mut Ui, name: &str, value: &mut u8, start: u8, blocked: Option<&str>) {
    let mut on = *value != 0;
    let resp = ui.add_enabled(on || blocked.is_none(), Checkbox::new(&mut on, name));
    if resp.changed() {
        *value = if on { start } else { 0 };
    }
    if let (0, Some(why)) = (*value, blocked) {
        note(ui, why);
    }
}

pub fn show(ui: &mut Ui, p: &mut Settings, s: &Snapshot, i: usize) {
    let id = Id::new(("trigger trace", i));
    let raw = s.data[9 + i];
    let mut trace: Trace = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    trace.step(if s.live() { raw } else { 0 }, p.hair[i], p.extra.reset[i]);
    ui.data_mut(|d| d.insert_temp(id, trace));

    let mut marks = vec![];
    if p.hair[i] != 0 {
        marks.push(("1", f32::from(p.hair[i]) / 100.));
    }
    if p.extra.reset[i] != 0 && trace.armed {
        let shift = f32::from(p.extra.reset[i]) / 100.;
        let turn = f32::from(trace.turn) / 255.;
        let at = if trace.down {
            turn - shift
        } else {
            turn + shift
        };
        // Below the threshold the trigger releases anyway.
        marks.push(("R", at.max(f32::from(p.hair[i]) / 100.)));
    }
    if p.extra.stage[i] != 0 {
        marks.push(("2", f32::from(p.extra.stage[i]) / 100.));
    }
    marks.sort_by(|a, b| a.1.total_cmp(&b.1));
    travel(ui, "Physical travel", s.live().then_some(raw), &marks);
    travel(
        ui,
        "Applied output",
        s.live().then_some(s.data[18 + i]),
        &[],
    );
    if s.live() {
        let state = trace.label(raw, p.extra.stage[i]);
        ui.label(txt(
            format!("Preview: {state}"),
            14.,
            if trace.down { BLUE } else { MUTE },
        ));
    }
    ui.add_space(6.);

    let floor = u8::from(p.extra.reset[i] != 0);
    let ceiling = match p.extra.stage[i] {
        0 => 100,
        n => n - 1,
    };
    percent_in(
        ui,
        "1 · Hair-trigger threshold",
        &mut p.hair[i],
        floor..=ceiling,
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
    ui.separator();
    if p.extra.stage[i] != 0 || p.extra.reset[i] != 0 {
        needs_update(ui, s);
    }

    let turbo = (i == 1 && p.turbo_hz != 0 && p.turbo_button == TurboButton::R2)
        .then_some("Turn off R2 Turbo to use this.");
    let hair = p.hair[i];
    let full = turbo.or((hair == 100).then_some("Lower the threshold to make room."));
    option(
        ui,
        "2 · Full-press action",
        &mut p.extra.stage[i],
        FULL.max(hair.saturating_add(1)).min(100),
        full,
    );
    if p.extra.stage[i] == 0 {
        // A leftover action would make an unused option need new firmware.
        p.extra.action[i] = 0;
    } else {
        percent_in(
            ui,
            "Starts at",
            &mut p.extra.stage[i],
            hair.saturating_add(1).min(100)..=100,
            "Squeezing this far adds a second button.",
        );
        destination(
            ui,
            ("stage", i),
            "Also sends",
            &mut p.extra.action[i],
            false,
        );
    }
    ui.separator();

    let need = turbo.or((hair == 0).then_some("Set a hair-trigger threshold first."));
    option(ui, "R · Quick reset", &mut p.extra.reset[i], BACK, need);
    if p.extra.reset[i] != 0 {
        percent_in(
            ui,
            "Reset distance",
            &mut p.extra.reset[i],
            1..=100,
            "Share of full travel to back off before the trigger releases.",
        );
        note(
            ui,
            "Ease off by this much to release. Squeeze by the same amount to press again.",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_follows_the_peak_and_trough() {
        let mut t = Trace::default();
        let mut run = |v| {
            t.step(v, 20, 10);
            t.down
        };
        // 20% is 51, a 10% reset is 25.5 units.
        for (v, down) in [
            (50, false),
            (51, true),
            (200, true),
            (175, true),
            (174, false),
            (150, false),
            (175, false),
            (176, true),
            (150, false),
            (50, false),
            (51, true),
        ] {
            assert_eq!(run(v), down, "{v}");
        }
    }
    #[test]
    fn without_reset_the_threshold_decides() {
        let mut t = Trace::default();
        for (v, down) in [(255, true), (60, true), (40, false), (60, true), (0, false)] {
            t.step(v, 20, 0);
            assert_eq!(t.down, down, "{v}");
        }
        t.step(230, 20, 0);
        assert_eq!(t.label(230, 90), "Full press");
    }
}
