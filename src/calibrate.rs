//! Guided stick calibration. Reads fresh physical samples and edits only the draft.
use super::*;

/// About one second of the controller's 22.5 ms reports.
const REST: usize = 45;
/// Stabilization already absorbs 3 steps either side of centre. A wider spread
/// than that means a thumb is still on the stick.
const STILL: u8 = 6;
/// Estimate, about a third of half travel. Worn sticks rest well inside it.
const OFFSET: u8 = 40;
/// Estimate, about 60% of half travel. Every direction must get this far out.
const REACH: u8 = 80;
/// The third-furthest sample counts, so two radio glitches cannot set a limit.
const CONFIRM: usize = 3;
const SECTORS: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    Rest,
    Range,
    Review,
}
#[derive(Clone, Default)]
struct Calibration {
    phase: Phase,
    seen: Option<u32>,
    rest: Vec<[u8; 4]>,
    center: [u8; 4],
    low: [[u8; CONFIRM]; 4],
    high: [[u8; CONFIRM]; 4],
    visits: [[u8; SECTORS]; 2],
    note: &'static str,
}
impl Calibration {
    fn start(s: &Snapshot) -> Self {
        Self {
            phase: Phase::Rest,
            // The report already on screen may predate the instruction.
            seen: Some(count(s)),
            ..Self::default()
        }
    }
    /// Uses each wireless report once, however often the window repaints.
    fn feed(&mut self, s: &Snapshot) {
        if !matches!(self.phase, Phase::Rest | Phase::Range) {
            return;
        }
        if !s.live() {
            *self = Self {
                note: "Connection lost. Press PS, then start again.",
                ..Self::default()
            };
            return;
        }
        if self.seen.replace(count(s)) == Some(count(s)) {
            return;
        }
        let raw: [u8; 4] = std::array::from_fn(|i| s.data[5 + i]);
        if self.phase == Phase::Rest {
            self.settle(raw);
        } else {
            self.sweep(raw);
        }
    }
    fn settle(&mut self, raw: [u8; 4]) {
        if raw.iter().any(|v| v.abs_diff(128) > OFFSET) {
            self.rest.clear();
            self.note = "A stick is off center. Let go of both sticks.";
            return;
        }
        self.rest.push(raw);
        let axis = |i: usize| self.rest.iter().map(move |r| r[i]);
        if (0..4).any(|i| axis(i).max().unwrap() - axis(i).min().unwrap() > STILL) {
            self.rest = vec![raw];
            self.note = "Movement detected. Let go of both sticks.";
        }
        if self.rest.len() == REST {
            self.center = std::array::from_fn(|i| {
                let mut v: Vec<u8> = self.rest.iter().map(|r| r[i]).collect();
                v.sort_unstable();
                v[REST / 2]
            });
            self.low = self.center.map(|v| [v; CONFIRM]);
            self.high = self.low;
            self.note = "";
            self.phase = Phase::Range;
        }
    }
    fn sweep(&mut self, raw: [u8; 4]) {
        for (i, &v) in raw.iter().enumerate() {
            let (low, high) = (&mut self.low[i], &mut self.high[i]);
            low[CONFIRM - 1] = low[CONFIRM - 1].min(v);
            low.sort_unstable();
            high[0] = high[0].max(v);
            high.sort_unstable();
        }
        for i in 0..2 {
            let d = vec2(
                f32::from(raw[i * 2]) - f32::from(self.center[i * 2]),
                f32::from(raw[i * 2 + 1]) - f32::from(self.center[i * 2 + 1]),
            );
            if d.length() >= f32::from(REACH) {
                let turn = d.angle() / std::f32::consts::TAU * SECTORS as f32;
                let n = &mut self.visits[i][turn.round().rem_euclid(SECTORS as f32) as usize];
                *n = n.saturating_add(1);
            }
        }
    }
    fn limits(&self) -> ([u8; 4], [u8; 4]) {
        (self.low.map(|v| v[CONFIRM - 1]), self.high.map(|v| v[0]))
    }
    fn covered(&self, stick: usize, sector: usize) -> bool {
        usize::from(self.visits[stick][sector]) >= CONFIRM
    }
    fn complete(&self) -> bool {
        let (low, high) = self.limits();
        (0..2).all(|i| (0..SECTORS).all(|n| self.covered(i, n)))
            && (0..4).all(|i| {
                self.center[i].abs_diff(low[i]) >= REACH
                    && high[i].abs_diff(self.center[i]) >= REACH
            })
    }
    fn save(&self, p: &mut Settings) {
        p.extra.center = self.center;
        (p.extra.low, p.extra.high) = self.limits();
    }
}
fn count(s: &Snapshot) -> u32 {
    u32::from_le_bytes([s.data[25], s.data[26], s.data[27], s.data[28]])
}

/// One stick with an arc for each direction still to reach.
fn ring(ui: &mut Ui, c: &Calibration, i: usize, s: &Snapshot, size: f32) {
    let done = (0..SECTORS).filter(|&n| c.covered(i, n)).count();
    let name = ["Left stick", "Right stick"][i];
    let (r, resp) = ui.allocate_exact_size(vec2(size, 112.), Sense::hover());
    resp.widget_info(|| {
        let info = format!("{name}: {done} of {SECTORS} directions reached");
        WidgetInfo::labeled(WidgetType::ProgressIndicator, true, info)
    });
    let p = ui.painter();
    let (at, radius) = (r.center_top() + vec2(0., 45.), 38.);
    p.circle_filled(at, radius - 5., BG);
    for n in 0..SECTORS {
        let step = std::f32::consts::TAU / SECTORS as f32;
        let arc = (0..=8)
            .map(|k| {
                let a = (n as f32 - 0.42 + 0.84 * k as f32 / 8.) * step;
                at + Vec2::angled(a) * radius
            })
            .collect();
        let (w, color) = if c.covered(i, n) {
            (6., BLUE)
        } else {
            (3_f32, FADE)
        };
        p.add(Shape::line(arc, Stroke::new(w, color)));
    }
    let raw = vec2(
        f32::from(s.data[5 + i * 2]) - 128.,
        f32::from(s.data[6 + i * 2]) - 128.,
    ) / 128.;
    let raw = raw / raw.length().max(1.);
    p.circle_filled(at + raw * (radius - 12.), 6., INK);
    p.text(
        r.center_bottom(),
        Align2::CENTER_BOTTOM,
        format!("{name}  {done}/{SECTORS}"),
        FontId::proportional(13.),
        MUTE,
    );
}

pub fn cancel_calibration(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Calibration>(Id::new("stick calibration")));
}

pub fn show(ui: &mut Ui, p: &mut Settings, s: &Snapshot) {
    let id = Id::new("stick calibration");
    let mut c: Calibration = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    c.feed(s);
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        match c.phase {
            Phase::Idle => idle(ui, &mut c, p, s),
            Phase::Rest => {
                title(ui, "Calibration 1 of 2 · Center");
                ui.label("Let go of both sticks and leave the controller still.");
                ui.add(
                    ProgressBar::new(c.rest.len() as f32 / REST as f32)
                        .desired_height(10.)
                        .fill(BLUE),
                );
            }
            Phase::Range => {
                title(ui, "Calibration 2 of 2 · Range");
                ui.label(
                    "Roll both sticks slowly around their outer edge until every arc is blue.",
                );
                ui.horizontal(|ui| {
                    let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
                    for i in 0..2 {
                        ring(ui, &c, i, s, half);
                    }
                });
                if c.complete() {
                    note(ui, "Every direction reached. Finish when you are ready.");
                }
            }
            Phase::Review => {
                title(ui, "Review calibration");
                let (low, high) = c.limits();
                Grid::new("calibration review")
                    .num_columns(3)
                    .show(ui, |ui| {
                        for name in ["Axis", "Center", "Range"] {
                            note(ui, name);
                        }
                        ui.end_row();
                        for (i, axis) in ["Left X", "Left Y", "Right X", "Right Y"]
                            .into_iter()
                            .enumerate()
                        {
                            ui.label(axis);
                            ui.label(c.center[i].to_string());
                            ui.label(format!("{} to {}", low[i], high[i]));
                            ui.end_row();
                        }
                    });
                note(
                    ui,
                    "This changes the selected profile. Apply it to use it on the receiver.",
                );
            }
        }
        if !c.note.is_empty() {
            ui.label(txt(c.note, 14., INK).strong());
        }
        if c.phase == Phase::Idle {
            return;
        }
        ui.horizontal(|ui| {
            if c.phase == Phase::Range
                && ui
                    .add_enabled(c.complete(), Button::new("Finish"))
                    .on_disabled_hover_text("Reach every direction with both sticks first.")
                    .clicked()
            {
                c.phase = Phase::Review;
            }
            if c.phase == Phase::Review && ui.button("Use calibration").clicked() {
                c.save(p);
                c = Calibration::default();
                return;
            }
            if ui
                .add_enabled(s.live(), Button::new("Start over"))
                .clicked()
            {
                c = Calibration::start(s);
            }
            if ui.button("Cancel").clicked() {
                c = Calibration::default();
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(id, c));
}
fn idle(ui: &mut Ui, c: &mut Calibration, p: &mut Settings, s: &Snapshot) {
    let plain = Extra::default();
    let custom =
        (p.extra.center, p.extra.low, p.extra.high) != (plain.center, plain.low, plain.high);
    ui.horizontal(|ui| {
        title(ui, "Calibration");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(s.live(), Button::new("Calibrate"))
                .on_disabled_hover_text("Connect with PS to calibrate.")
                .clicked()
            {
                *c = Calibration::start(s);
            }
            if custom && ui.button("Clear").clicked() {
                p.extra.center = plain.center;
                p.extra.low = plain.low;
                p.extra.high = plain.high;
            }
        });
    });
    note(
        ui,
        if custom {
            "This profile uses your measured center and range."
        } else {
            "For a stick that drifts or stops short of full travel."
        },
    );
    if custom {
        needs_update(ui, s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pad(Snapshot, u32);
    impl Pad {
        fn new() -> Self {
            let mut s = Snapshot {
                active: Some(Settings::default()),
                ..Default::default()
            };
            s.data[1] = 1;
            Self(s, 0)
        }
        fn send(&mut self, c: &mut Calibration, raw: [u8; 4]) {
            self.1 += 1;
            self.0.data[5..9].copy_from_slice(&raw);
            self.0.data[25..29].copy_from_slice(&self.1.to_le_bytes());
            c.feed(&self.0);
        }
        fn rest(&mut self) -> Calibration {
            let mut c = Calibration::start(&self.0);
            for n in 0..REST {
                self.send(&mut c, [131 + (n % 2) as u8, 126, 128, 120]);
            }
            assert_eq!(c.phase, Phase::Range);
            c
        }
        fn roll(&mut self, c: &mut Calibration, radius: f32) {
            for n in 0..96 {
                let v = Vec2::angled(n as f32 / 96. * std::f32::consts::TAU) * radius;
                let [x, y] = [v.x, v.y].map(|v| (128. + v) as u8);
                self.send(c, [x, y, x, y]);
            }
        }
    }
    #[test]
    fn repaints_do_not_count_as_samples() {
        let mut pad = Pad::new();
        let mut c = Calibration::start(&pad.0);
        for _ in 0..200 {
            c.feed(&pad.0);
        }
        assert!(c.rest.is_empty());
        pad.send(&mut c, [128; 4]);
        c.feed(&pad.0);
        assert_eq!(c.rest.len(), 1);
    }
    #[test]
    fn rest_rejects_movement_and_held_sticks() {
        let mut pad = Pad::new();
        let mut c = Calibration::start(&pad.0);
        for n in 0..REST as u8 * 3 {
            pad.send(&mut c, [118 + n % 20, 128, 128, 128]);
        }
        assert_eq!(c.phase, Phase::Rest);
        for _ in 0..REST * 2 {
            pad.send(&mut c, [128, 128, 200, 128]);
        }
        assert!(c.phase == Phase::Rest && c.rest.is_empty());
        assert!(!c.note.is_empty());
    }
    #[test]
    fn range_needs_a_full_sweep_of_both_sticks() {
        let mut pad = Pad::new();
        let mut c = pad.rest();
        assert!(!c.complete());
        pad.roll(&mut c, 50.);
        assert!(!c.complete(), "short travel");
        for v in [0, 255] {
            for _ in 0..9 {
                pad.send(&mut c, [v; 4]);
            }
        }
        assert!(!c.complete(), "two corners only");
        pad.roll(&mut c, 120.);
        assert!(c.complete());
        let mut p = Settings::default();
        c.save(&mut p);
        assert_eq!(p.extra.center, [131, 126, 128, 120]);
        assert_eq!(p.problem(), None);
    }
    #[test]
    fn isolated_spikes_do_not_set_the_limits() {
        let mut pad = Pad::new();
        let mut c = pad.rest();
        pad.roll(&mut c, 100.);
        let before = c.limits();
        pad.send(&mut c, [0; 4]);
        pad.send(&mut c, [255; 4]);
        let after = c.limits();
        for i in 0..4 {
            assert!(before.0[i] - after.0[i] <= 1 && after.1[i] - before.1[i] <= 1);
        }
    }
    #[test]
    fn disconnect_discards_partial_samples() {
        let mut pad = Pad::new();
        let mut c = pad.rest();
        pad.0.data[1] = 0;
        c.feed(&pad.0);
        assert!(c.phase == Phase::Idle && c.rest.is_empty() && !c.note.is_empty());
    }
}
