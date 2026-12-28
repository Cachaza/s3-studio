//! Draws the DualShock 3 with the receiver's applied report as fills and the
//! physical input as rings, so remaps, stages and latches are visible at once.
use crate::{
    device::Snapshot,
    model::{Settings, BUTTONS},
    views::*,
};
use eframe::egui::*;

/// Drawing bounds in pad units, including triggers and the outline stroke.
/// One unit is about a third of a millimetre on the physical controller.
pub const SIZE: Vec2 = vec2(492., 332.);
/// The drawing spans y -164..160, so its middle sits just above the origin.
const MIDDLE: f32 = -2.;
const CLUSTER: Vec2 = vec2(149., -38.);
const RECESS: f32 = 54.;
const STICK: Vec2 = vec2(68., 38.);
const HOUSING: f32 = 46.;
const WELL: f32 = 38.;
const CAP: f32 = 26.;
/// Keeps the cap inside the well at full deflection.
const TRAVEL: f32 = WELL - CAP - 1.;

const EDGE: Color32 = Color32::from_rgb(20, 27, 42);
const SHELL_TOP: Color32 = Color32::from_rgb(66, 80, 109);
const SHELL_LOW: Color32 = Color32::from_rgb(35, 46, 68);
const SHINE: Color32 = Color32::from_rgb(98, 114, 147);
const RIM: Color32 = Color32::from_rgb(77, 92, 122);
const CAP_FILL: Color32 = Color32::from_rgb(71, 85, 113);
const GLOW: Color32 = Color32::from_rgb(126, 185, 255);
const HELD: Color32 = Color32::from_rgb(255, 190, 92);
/// Offsets of the physical and applied reports in the status snapshot.
const PHYSICAL: usize = 5;
const APPLIED: usize = 14;

/// One pad report, neutral while the controller is disconnected.
struct Output {
    sticks: [Vec2; 2],
    triggers: [f32; 2],
    hat: u8,
    keys: u16,
}
impl Output {
    fn read(s: &Snapshot, at: usize) -> Self {
        if !s.live() {
            return Self {
                sticks: [Vec2::ZERO; 2],
                triggers: [0.; 2],
                hat: 8,
                keys: 0,
            };
        }
        let b = &s.data[at..at + 9];
        let stick = |i: usize| {
            let v = vec2(f32::from(b[i]) - 128., f32::from(b[i + 1]) - 128.) / 127.;
            v / v.length().max(1.)
        };
        Self {
            sticks: [stick(0), stick(2)],
            triggers: [f32::from(b[4]) / 255., f32::from(b[5]) / 255.],
            hat: b[6],
            keys: u16::from_le_bytes([b[7], b[8]]),
        }
    }
    fn key(&self, i: usize) -> bool {
        self.keys & (1 << i) != 0
    }
    /// Directions run clockwise from up. Diagonals press both neighbours.
    fn dpad(&self, i: usize) -> bool {
        self.hat < 8 && (self.hat + 9 - 2 * i as u8) % 8 <= 2
    }
    fn pressed(&self) -> Vec<String> {
        let mut names: Vec<_> = (0..4)
            .filter(|&i| self.dpad(i))
            .map(|i| BUTTONS[12 + i].to_owned())
            .collect();
        names.extend((0..12).filter_map(|i| {
            let pull = if matches!(i, 6 | 7) {
                self.triggers[i - 6]
            } else {
                0.
            };
            if pull > 0. {
                Some(format!("{} {:.0}%", BUTTONS[i], pull * 100.))
            } else {
                self.key(i).then(|| BUTTONS[i].into())
            }
        }));
        if self.key(12) {
            names.push("PS".into());
        }
        names
    }
}

fn curve(out: &mut Vec<Vec2>, [b, c, d]: [Vec2; 3]) {
    let a = out[out.len() - 1];
    for n in 1..=16 {
        let t = n as f32 / 16.;
        let u = 1. - t;
        out.push(a * u * u * u + b * 3. * u * u * t + c * 3. * u * t * t + d * t * t * t);
    }
}
/// Upper and lower edges of the right half, both ordered from the centre out.
/// Each is monotonic in x, which lets `shell` fill it with vertical strips.
fn edges() -> [Vec<Vec2>; 2] {
    let mut top = vec![vec2(0., -92.), vec2(78., -92.)];
    curve(
        &mut top,
        [vec2(96., -92.), vec2(108., -106.), vec2(150., -106.)],
    );
    curve(
        &mut top,
        [vec2(196., -106.), vec2(214., -76.), vec2(222., -36.)],
    );
    curve(
        &mut top,
        [vec2(232., 14.), vec2(240., 74.), vec2(240., 112.)],
    );
    let mut low = vec![vec2(240., 112.)];
    curve(
        &mut low,
        [vec2(240., 144.), vec2(222., 160.), vec2(202., 158.)],
    );
    curve(
        &mut low,
        [vec2(180., 156.), vec2(169., 140.), vec2(160., 116.)],
    );
    curve(
        &mut low,
        [vec2(148., 84.), vec2(130., 56.), vec2(100., 56.)],
    );
    low.push(vec2(0., 56.));
    low.reverse();
    [top, low]
}
fn height(edge: &[Vec2], x: f32) -> f32 {
    let i = edge.partition_point(|p| p.x < x).clamp(1, edge.len() - 1);
    let (a, b) = (edge[i - 1], edge[i]);
    let t = ((x - a.x) / (b.x - a.x).max(1e-4)).clamp(0., 1.);
    a.y + (b.y - a.y) * t
}

struct Pen<'a> {
    p: &'a Painter,
    c: Pos2,
    k: f32,
    live: bool,
}
impl Pen<'_> {
    fn at(&self, v: Vec2) -> Pos2 {
        self.c + v * self.k
    }
    /// Opaque fading avoids the overlaps that transparent layers would reveal.
    fn tone(&self, c: Color32) -> Color32 {
        if self.live {
            c
        } else {
            c.lerp_to_gamma(WHITE, 0.5)
        }
    }
    fn stroke(&self, w: f32, c: Color32) -> Stroke {
        Stroke::new((w * self.k).max(1.), self.tone(c))
    }
    fn disc(&self, v: Vec2, r: f32, c: Color32) {
        self.p.circle_filled(self.at(v), r * self.k, self.tone(c));
    }
    fn ring(&self, v: Vec2, r: f32, w: f32, c: Color32) {
        self.p
            .circle_stroke(self.at(v), r * self.k, self.stroke(w, c));
    }
    fn poly(&self, pts: &[Vec2], fill: Color32, w: f32, line: Color32) {
        self.p.add(Shape::convex_polygon(
            pts.iter().map(|&v| self.at(v)).collect(),
            self.tone(fill),
            self.stroke(w, line),
        ));
    }
    fn rect(&self, v: Vec2, size: Vec2) -> Rect {
        Rect::from_center_size(self.at(v), size * self.k)
    }
    /// Text never drops below 11 points, the smallest size legible here.
    fn text(&self, v: Vec2, s: &str, c: Color32) {
        self.p.text(
            self.at(v),
            Align2::CENTER_CENTER,
            s,
            FontId::proportional((13. * self.k).clamp(11., 17.)),
            self.tone(c),
        );
    }

    fn shoulder(&self, i: usize, out: &Output, raw: &Output, active: Option<Settings>) {
        let x = CLUSTER.x * side(i);
        let round = |top: f32, low: f32| {
            let [top, low] = [top, low].map(|r| (r * self.k) as u8);
            CornerRadius {
                nw: top,
                ne: top,
                sw: low,
                se: low,
            }
        };
        let v = out.triggers[i];
        let down = out.key(6 + i);
        let r = self.rect(vec2(x, -148.), vec2(96., 28.));
        self.p.rect_filled(r, round(13., 5.), self.tone(INK));
        // Clipping a full-size fill keeps the rounded corners at low travel.
        let mut travel = r;
        travel.set_width(r.width() * v);
        self.p
            .with_clip_rect(travel.intersect(self.p.clip_rect()))
            .rect_filled(r, round(13., 5.), self.tone(BLUE));
        self.p.rect_stroke(
            r,
            round(13., 5.),
            self.stroke(if down { 2. } else { 1. }, if down { GLOW } else { RIM }),
            StrokeKind::Inside,
        );
        // Thresholds the receiver is using: short for press, longer for stage two.
        if let Some(p) = active {
            for (v, tall) in [(p.hair[i], 0.16), (p.extra.stage[i], 0.27)] {
                if v != 0 {
                    let x = r.left() + r.width() * f32::from(v) / 100.;
                    self.p.line_segment(
                        [pos2(x, r.bottom()), pos2(x, r.bottom() - r.height() * tall)],
                        self.stroke(1.5, FADE),
                    );
                }
            }
        }
        if raw.triggers[i] > 0. {
            let x = r.left() + r.width() * raw.triggers[i];
            self.p
                .line_segment([r.left_top(), pos2(x, r.top())], self.stroke(3., HELD));
        }
        let name = BUTTONS[6 + i];
        let label = if self.live {
            format!("{name}  {:.0}%", v * 100.)
        } else {
            name.into()
        };
        self.text(vec2(x, -148.), &label, WHITE);

        // The shell covers the lower edge, as the real bumper sits behind it.
        let down = out.key(4 + i);
        let r = self.rect(vec2(x, -114.), vec2(92., 34.));
        self.p.rect(
            r,
            round(11., 0.),
            self.tone(if down { BLUE } else { INK }),
            self.stroke(if down { 2. } else { 1. }, if down { GLOW } else { RIM }),
            StrokeKind::Inside,
        );
        if raw.key(4 + i) {
            self.p.rect_stroke(
                r,
                round(11., 0.),
                self.stroke(3., HELD),
                StrokeKind::Outside,
            );
        }
        self.text(vec2(x, -118.), BUTTONS[4 + i], WHITE);
    }

    fn shell(&self) {
        let [top, low] = edges();
        let shade = |y: f32| self.tone(SHELL_TOP.lerp_to_gamma(SHELL_LOW, (y + 106.) / 264.));
        for i in 0..2 {
            self.disc(flip(STICK, i), HOUSING + 2., EDGE);
        }
        let mut xs: Vec<f32> = top.iter().chain(&low).map(|p| p.x).collect();
        xs.sort_by(f32::total_cmp);
        xs.dedup();
        for i in 0..2 {
            let mut mesh = Mesh::default();
            for &x in &xs {
                for edge in [&top, &low] {
                    let y = height(edge, x);
                    mesh.colored_vertex(self.at(vec2(x * side(i), y)), shade(y));
                }
            }
            for n in 0..xs.len() as u32 - 1 {
                let a = n * 2;
                mesh.add_triangle(a, a + 1, a + 2);
                mesh.add_triangle(a + 1, a + 3, a + 2);
            }
            self.p.add(mesh);
        }
        let half: Vec<Vec2> = top
            .iter()
            .chain(low.iter().rev().skip(1))
            .copied()
            .collect();
        // Both halves meet on the centre line at the top and the bottom.
        let outline = half
            .iter()
            .copied()
            .chain(half[1..half.len() - 1].iter().rev().map(|&v| flip(v, 0)))
            .map(|v| self.at(v))
            .collect();
        self.p
            .add(Shape::closed_line(outline, self.stroke(2.5, EDGE)));
        let lit: Vec<Vec2> = top.iter().copied().filter(|v| v.x < 205.).collect();
        let shine = lit[1..]
            .iter()
            .rev()
            .map(|&v| flip(v, 0))
            .chain(lit.iter().copied())
            .map(|v| self.at(v + vec2(0., 3.)))
            .collect();
        self.p.add(Shape::line(shine, self.stroke(1.5, SHINE)));
        for i in 0..2 {
            let c = flip(STICK, i);
            self.p
                .circle_filled(self.at(c), HOUSING * self.k, shade(c.y));
            self.ring(c, HOUSING - 2., 1.2, RIM);
            let c = flip(CLUSTER, i);
            self.disc(c, RECESS, SHELL_LOW);
            self.ring(c, RECESS, 1.2, RIM);
        }
    }

    fn stick(&self, i: usize, out: &Output, raw: &Output) {
        let base = flip(STICK, i);
        let down = out.key(10 + i);
        self.disc(base, WELL, EDGE);
        let c = base + out.sticks[i] * TRAVEL;
        self.disc(c, CAP, if down { BLUE } else { CAP_FILL });
        self.ring(c, CAP, 1.5, if down { GLOW } else { FADE });
        self.ring(c, CAP - 7., 1.2, if down { GLOW } else { SHINE });
        // Same blue-dot language as the stick scopes in the settings.
        self.disc(c, 4., if self.live { GLOW } else { SHINE });
        if self.live {
            self.ring(base + raw.sticks[i] * TRAVEL, 9., 2., HELD);
        }
        if raw.key(10 + i) {
            self.ring(base, WELL + 2., 3., HELD);
        }
    }

    fn dpad(&self, out: &Output, raw: &Output) {
        let c = flip(CLUSTER, 0);
        for (i, d) in COMPASS.into_iter().enumerate() {
            let n = d.rot90();
            let down = out.dpad(i);
            self.poly(
                &[
                    c + d * 9.,
                    c + d * 21. + n * 12.,
                    c + d * 45. + n * 12.,
                    c + d * 45. - n * 12.,
                    c + d * 21. - n * 12.,
                ],
                if down { BLUE } else { INK },
                if raw.dpad(i) { 3. } else { 1.5 },
                if raw.dpad(i) {
                    HELD
                } else if down {
                    GLOW
                } else {
                    RIM
                },
            );
            let mark = if down { WHITE } else { FADE };
            self.poly(
                &[c + d * 38., c + d * 30. + n * 5., c + d * 30. - n * 5.],
                mark,
                1.,
                mark,
            );
        }
    }

    fn face(&self, out: &Output, raw: &Output) {
        for (d, idx, colour) in [
            (COMPASS[0], 3, MINT),
            (COMPASS[1], 1, Color32::from_rgb(255, 132, 129)),
            (COMPASS[2], 0, GLOW),
            (COMPASS[3], 2, Color32::from_rgb(246, 164, 218)),
        ] {
            let c = CLUSTER + d * 33.;
            let down = out.key(idx);
            self.disc(c, 16.5, if down { BLUE } else { INK });
            self.ring(
                c,
                16.5,
                if down { 2.5 } else { 1.2 },
                if down { GLOW } else { RIM },
            );
            if raw.key(idx) {
                self.ring(c, 20., 3., HELD);
            }
            let s = self.stroke(2.2, if down { WHITE } else { colour });
            match idx {
                0 => {
                    for y in [-6.5, 6.5] {
                        let v = vec2(6.5, y);
                        self.p.line_segment([self.at(c - v), self.at(c + v)], s);
                    }
                }
                1 => {
                    self.p.circle_stroke(self.at(c), 8. * self.k, s);
                }
                2 => {
                    self.p
                        .rect_stroke(self.rect(c, vec2(14., 14.)), 0, s, StrokeKind::Middle);
                }
                _ => {
                    let points = [vec2(0., -9.), vec2(8.5, 6.), vec2(-8.5, 6.)]
                        .map(|v| self.at(c + v))
                        .to_vec();
                    self.p.add(Shape::closed_line(points, s));
                }
            }
        }
    }

    fn centre(&self, out: &Output, raw: &Output, waiting: bool) {
        for i in 0..2 {
            let c = vec2(45. * side(i), -50.);
            let down = out.key(8 + i);
            self.text(
                c - vec2(0., 20.),
                BUTTONS[8 + i],
                if down { GLOW } else { WHITE },
            );
            let fill = if down { BLUE } else { INK };
            let line = if down { GLOW } else { RIM };
            let shape: &[Vec2] = if i == 0 {
                &[
                    vec2(-11., -5.),
                    vec2(11., -5.),
                    vec2(11., 5.),
                    vec2(-11., 5.),
                ]
            } else {
                &[vec2(-9., -7.), vec2(11., 0.), vec2(-9., 7.)]
            };
            let points: Vec<Vec2> = shape.iter().map(|&v| c + v).collect();
            self.poly(&points, fill, 1.2, line);
            if raw.key(8 + i) {
                self.ring(c, 16., 3., HELD);
            }
        }
        // While waiting, PS is the one control the user needs, so it stays lit.
        let lit = Pen {
            live: self.live || waiting,
            ..*self
        };
        let c = vec2(0., -16.);
        let down = out.key(12) || waiting;
        lit.disc(c, 16., if down { BLUE } else { INK });
        lit.ring(
            c,
            16.,
            if down { 2.5 } else { 1.2 },
            if down { GLOW } else { RIM },
        );
        if raw.key(12) {
            self.ring(c, 20., 3., HELD);
        }
        lit.text(c, "PS", WHITE);
    }

    /// A pin on each button the receiver is holding down after a toggle.
    fn latches(&self, latched: u16) {
        for i in (0..12).filter(|i| latched & (1 << i) != 0) {
            let Some(v) = pin(i) else { continue };
            self.disc(v, 7., EDGE);
            self.disc(v, 5.5, MINT);
            self.disc(v, 2., EDGE);
        }
    }

    /// Stored profile slots and the Shift layer, in the space between the grips.
    fn state(&self, s: &Snapshot) {
        let Some(active) = s.active.filter(|_| s.turbo_caps & 4 != 0) else {
            return;
        };
        self.text(vec2(-51., 106.), "Slot", MUTE);
        for i in 0..3_u8 {
            let c = vec2(-9. + 34. * f32::from(i), 106.);
            let (fill, line, ink) = if i == s.slot {
                (BLUE, BLUE, WHITE)
            } else if s.occupied & (1 << i) != 0 {
                (SKY, BLUE, BLUE)
            } else {
                (WHITE, LINE, MUTE)
            };
            self.disc(c, 13., fill);
            self.ring(c, 13., 1.2, line);
            self.text(c, &(i + 1).to_string(), ink);
        }
        if active.extra.shift >= 16 {
            return;
        }
        let on = self.live && s.shifted;
        self.p.rect(
            self.rect(vec2(0., 142.), vec2(112., 28.)),
            (14. * self.k) as u8,
            self.tone(if on { BLUE } else { BG }),
            self.stroke(1.2, if on { GLOW } else { LINE }),
            StrokeKind::Inside,
        );
        let (label, ink) = if on {
            ("Shift on", WHITE)
        } else {
            ("Shift off", MUTE)
        };
        self.text(vec2(0., 142.), label, ink);
    }
}

const COMPASS: [Vec2; 4] = [vec2(0., -1.), vec2(1., 0.), vec2(0., 1.), vec2(-1., 0.)];
fn side(i: usize) -> f32 {
    if i == 0 {
        -1.
    } else {
        1.
    }
}
fn flip(v: Vec2, i: usize) -> Vec2 {
    vec2(v.x * side(i), v.y)
}

/// Where the latch pin sits for a source button. Triggers never latch.
fn pin(i: usize) -> Option<Vec2> {
    Some(match i {
        0 => CLUSTER + COMPASS[2] * 33. + vec2(13., 13.),
        1 => CLUSTER + COMPASS[1] * 33. + vec2(13., 13.),
        2 => CLUSTER + COMPASS[3] * 33. + vec2(-13., 13.),
        3 => CLUSTER + COMPASS[0] * 33. + vec2(13., -13.),
        4 | 5 => vec2((CLUSTER.x + 34.) * side(i - 4), -118.),
        8 | 9 => vec2(45. * side(i - 8), -34.),
        10 | 11 => flip(STICK, i - 10) + vec2(27., 27.),
        _ => return None,
    })
}

/// Legend swatch: a ring for physical input, a filled dot for game output.
pub fn key(p: &Painter, c: Pos2, physical: bool) {
    p.circle_filled(c, 8., INK);
    if physical {
        p.circle_stroke(c, 5., (2.5, HELD));
    } else {
        p.circle(c, 5., BLUE, (1.5, GLOW));
    }
}

/// Fits the controller inside `r`, centred.
pub fn draw(p: &Painter, r: Rect, s: &Snapshot) {
    let k = (r.width() / SIZE.x).min(r.height() / SIZE.y);
    let pen = Pen {
        p,
        c: r.center() - vec2(0., MIDDLE * k),
        k,
        live: s.live(),
    };
    let out = Output::read(s, APPLIED);
    let raw = Output::read(s, PHYSICAL);
    for i in 0..2 {
        pen.shoulder(i, &out, &raw, s.active);
    }
    pen.shell();
    pen.dpad(&out, &raw);
    pen.face(&out, &raw);
    for i in 0..2 {
        pen.stick(i, &out, &raw);
    }
    pen.centre(&out, &raw, s.active.is_some() && !s.live());
    if s.live() {
        pen.latches(s.latched);
    }
    pen.state(s);
}

/// Text equivalent of the highlighted controls.
pub fn caption(s: &Snapshot) -> String {
    if s.active.is_none() {
        return "Connect the receiver, then press PS.".into();
    }
    if !s.live() {
        return "Press PS on the controller to connect.".into();
    }
    let names = Output::read(s, APPLIED).pressed();
    if names.is_empty() {
        "No buttons pressed".into()
    } else {
        names.join("  ·  ")
    }
}

/// Text equivalent of the physical marks, including latched buttons.
pub fn physical(s: &Snapshot) -> String {
    let mut names = Output::read(s, PHYSICAL).pressed();
    names.extend(
        (0..12)
            .filter(|i| s.latched & (1 << i) != 0)
            .map(|i| format!("{} latched", BUTTONS[i])),
    );
    if names.is_empty() {
        "Nothing".into()
    } else {
        names.join("  ·  ")
    }
}

/// Everything the drawing shows, for assistive technology.
pub fn describe(s: &Snapshot) -> String {
    if !s.live() {
        return format!("Controller. {}", caption(s));
    }
    let mut text = format!(
        "Controller. You press: {}. Game gets: {}.",
        physical(s),
        caption(s)
    );
    if let Some(p) = s.active.filter(|_| s.turbo_caps & 4 != 0) {
        text += &format!(" Slot {}.", s.slot + 1);
        if p.extra.shift < 16 {
            text += if s.shifted {
                " Shift on."
            } else {
                " Shift off."
            };
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(report: [u8; 9]) -> Snapshot {
        let mut s = Snapshot {
            active: Some(Settings::default()),
            ..Snapshot::default()
        };
        s.data[1] = 1;
        s.data[14..23].copy_from_slice(&report);
        s
    }
    #[test]
    fn silhouette_holds_its_controls() {
        let [top, low] = edges();
        for edge in [&top, &low] {
            assert!(edge.windows(2).all(|w| w[0].x <= w[1].x));
        }
        for n in 0..64 {
            let v = CLUSTER + Vec2::angled(n as f32 / 64. * std::f32::consts::TAU) * RECESS;
            assert!(height(&top, v.x) < v.y && v.y < height(&low, v.x), "{v:?}");
        }
        assert!((CLUSTER - STICK).length() > RECESS + HOUSING);
    }
    #[test]
    fn caption_names_applied_output() {
        assert_eq!(
            caption(&live([128, 128, 128, 128, 0, 0, 8, 0, 0])),
            "No buttons pressed"
        );
        // Up-right, Cross, L1 and PS.
        assert_eq!(
            caption(&live([128, 128, 128, 128, 0, 0, 1, 0x11, 0x10])),
            "Up  ·  Right  ·  Cross  ·  L1  ·  PS"
        );
        // Up-left wraps around the hat's zero.
        assert_eq!(
            caption(&live([128, 128, 128, 128, 0, 0, 7, 0, 0])),
            "Up  ·  Left"
        );
    }
    #[test]
    fn physical_and_applied_reports_stay_separate() {
        // Cross and a light R2 squeeze, sent as Circle and a full press.
        let mut s = live([128, 128, 128, 128, 0, 255, 8, 0x82, 0]);
        s.data[5..14].copy_from_slice(&[128, 128, 128, 128, 0, 51, 8, 0x81, 0]);
        s.latched = 1 << 10;
        assert_eq!(physical(&s), "Cross  ·  R2 20%  ·  L3 latched");
        assert_eq!(caption(&s), "Circle  ·  R2 100%");
        assert!(!describe(&s).contains("Slot"));
        s.turbo_caps = 4;
        s.slot = 1;
        s.shifted = true;
        s.active.as_mut().unwrap().extra.shift = 4;
        assert!(describe(&s).ends_with("Slot 2. Shift on."));
    }
    #[test]
    fn every_latchable_button_has_a_pin_inside_the_drawing() {
        for i in 0..12 {
            assert_eq!(pin(i).is_some(), !matches!(i, 6 | 7));
        }
        let bounds = Rect::from_center_size(pos2(0., MIDDLE), SIZE);
        assert!((0..12)
            .filter_map(pin)
            .all(|v| bounds.contains(v.to_pos2())));
    }
    #[test]
    fn disconnected_ignores_stale_input() {
        let mut s = live([255, 255, 0, 0, 255, 255, 0, 255, 255]);
        assert!(Output::read(&s, APPLIED)
            .sticks
            .iter()
            .all(|v| v.length() < 1.001));
        s.data[1] = 0;
        let out = Output::read(&s, APPLIED);
        assert!(out.pressed().is_empty() && out.triggers == [0.; 2]);
        assert_eq!(caption(&s), "Press PS on the controller to connect.");
    }
}
