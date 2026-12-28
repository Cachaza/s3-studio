//! A click-through Turbo readout. The HID worker only schedules transitions.
//! All AppKit objects stay on the main thread.
use crate::{device::Snapshot, model::TurboButton};
use dispatch2::DispatchQueue;
use objc2::{rc::Retained, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;
use std::time::{Duration, Instant};

// Match the receiver's deliberate PS hold. Give the on-screen readout
// an extra second over the LED preview to allow time to look up.
const HOLD: Duration = Duration::from_millis(500);
const DISPLAY: Duration = Duration::from_millis(2500);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Rate {
    button: TurboButton,
    hz: u8,
    active: bool,
}

#[derive(Default)]
pub struct Indicator {
    last: Option<Rate>,
    held: Option<Instant>,
    adjusting: bool,
    ps_down: bool,
    until: Option<Instant>,
}

impl Indicator {
    fn sample(&mut self, s: &Snapshot, now: Instant) -> Option<Rate> {
        let Some((hz, active)) = s.turbo_state().filter(|_| s.data[31] & 8 != 0) else {
            self.last = None;
            self.held = None;
            self.until = None;
            self.adjusting = false;
            self.ps_down = false;
            return None;
        };
        let button = s.active?.turbo_button;
        let rate = Rate { button, hz, active };
        let trigger = match button {
            TurboButton::R1 => s.data[12] & 32 != 0,
            TurboButton::R2 => s.data[12] & 128 != 0 || s.data[10] != 0,
        };
        let ps = s.data[13] & 16 != 0;
        let chord = ps && matches!(s.data[11], 0 | 4);
        let mut show = self.last != Some(rate) || (chord && !self.adjusting);
        if !ps || self.last.is_none() || chord || trigger {
            // Ignore wake and existing shortcuts until PS is released.
            self.held = None;
        } else if !self.ps_down {
            self.held = Some(now);
        } else if self
            .held
            .is_some_and(|start| now.duration_since(start) >= HOLD)
        {
            show = true;
            self.held = None;
        }
        self.ps_down = ps;
        self.adjusting = chord;
        self.last = Some(rate);
        if show {
            self.until = Some(now + DISPLAY);
        }
        if self.until.is_some_and(|end| now >= end) {
            self.until = None;
        }
        self.until.map(|_| rate)
    }

    pub fn update(&mut self, s: &Snapshot, now: Instant) {
        let before = self.until.and(self.last);
        let after = self.sample(s, now);
        if before != after {
            present(after);
        }
    }
}

impl Drop for Indicator {
    fn drop(&mut self) {
        if self.until.is_some() {
            present(None);
        }
    }
}

thread_local! {
    static PANEL: RefCell<Option<Retained<NSPanel>>> = const { RefCell::new(None) };
}

fn present(rate: Option<Rate>) {
    DispatchQueue::main().exec_async(move || {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        PANEL.with_borrow_mut(|current| {
            if let Some(old) = current.take() {
                old.orderOut(None);
            }
            if let Some(rate) = rate {
                *current = panel(mtm, rate);
            }
        });
    });
}

fn panel(mtm: MainThreadMarker, rate: Rate) -> Option<Retained<NSPanel>> {
    // A captured game pointer normally sits in the middle of its screen.
    let cursor = NSEvent::mouseLocation();
    let screen = NSScreen::screens(mtm)
        .iter()
        .find(|s| {
            let r = s.frame();
            (r.origin.x..r.origin.x + r.size.width).contains(&cursor.x)
                && (r.origin.y..r.origin.y + r.size.height).contains(&cursor.y)
        })
        .or_else(|| NSScreen::mainScreen(mtm))?;
    let visible = screen.visibleFrame();
    let state = if rate.active { "Turbo" } else { "Paused" };
    let text = NSString::from_str(&format!(
        "{}   ·   {state}     {} Hz",
        rate.button.label(),
        rate.hz
    ));
    let label = NSTextField::labelWithString(&text, mtm);
    // The original 18 pt badge at the right edge was missed on a 5120x1440
    // display. Center it above the game, sizing to height rather than width.
    let em = (visible.size.height / 50.).clamp(22., 30.).round();
    label.setFont(Some(&NSFont::boldSystemFontOfSize(em)));
    label.setTextColor(Some(&NSColor::whiteColor()));
    label.sizeToFit();
    // Use the label's intrinsic size with one em horizontal padding.
    let pad = em;
    let size = NSSize::new(
        label.frame().size.width + 2. * pad,
        label.frame().size.height + pad,
    );
    let origin = NSPoint::new(
        (visible.origin.x + (visible.size.width - size.width) / 2.).round(),
        (visible.origin.y + visible.size.height - size.height - 2. * pad).round(),
    );
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        NSRect::new(origin, size),
        NSWindowStyleMask::NonactivatingPanel | NSWindowStyleMask::Borderless,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: the retained panel is owned by PANEL until ordered out.
    unsafe {
        panel.setReleasedWhenClosed(false);
    }
    panel.setHidesOnDeactivate(false);
    panel.setCanHide(false);
    panel.setIgnoresMouseEvents(true);
    // A fullscreen game under CrossOver was measured at level 26, one
    // above macOS status windows. Use the next level, below popup menus.
    panel.setLevel(NSStatusWindowLevel + 2);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(true);
    let bg = NSBox::initWithFrame(NSBox::alloc(mtm), NSRect::new(NSPoint::new(0., 0.), size));
    bg.setBoxType(NSBoxType::Custom);
    bg.setTitlePosition(NSTitlePosition::NoTitle);
    bg.setContentViewMargins(NSSize::new(0., 0.));
    bg.setBorderWidth(0.);
    bg.setCornerRadius(pad * 0.65);
    bg.setFillColor(&NSColor::colorWithSRGBRed_green_blue_alpha(
        0.06, 0.12, 0.21, 0.95,
    ));
    label.setFrameOrigin(NSPoint::new(pad, pad / 2.));
    bg.contentView()?.addSubview(&label);
    panel.setContentView(Some(&bg));
    panel.orderFrontRegardless();
    Some(panel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Settings;
    fn connected() -> Snapshot {
        let mut s = Snapshot {
            active: Some(Settings {
                turbo_hz: 8,
                ..Default::default()
            }),
            ..Default::default()
        };
        s.data[1] = 1;
        s.data[11] = 8;
        s.data[31] = 0x8f;
        s
    }
    #[test]
    fn exact_rate_pause_resume_and_disconnect() {
        let t = Instant::now();
        let mut indicator = Indicator::default();
        let mut s = connected();
        let active = Rate {
            button: TurboButton::R1,
            hz: 8,
            active: true,
        };
        assert_eq!(indicator.sample(&s, t), Some(active));
        assert_eq!(indicator.sample(&s, t + DISPLAY), None);
        s.data[31] = 0x7f;
        assert_eq!(
            indicator.sample(&s, t + DISPLAY),
            Some(Rate {
                button: TurboButton::R1,
                hz: 7,
                active: true
            })
        );
        s.data[31] = 0x7b;
        assert_eq!(
            indicator.sample(&s, t + DISPLAY + HOLD),
            Some(Rate {
                button: TurboButton::R1,
                hz: 7,
                active: false
            })
        );
        assert_eq!(indicator.sample(&s, t + 2 * DISPLAY).unwrap().hz, 7);
        s.data[31] = 0x8f;
        assert_eq!(indicator.sample(&s, t + 2 * DISPLAY), Some(active));
        s.data[1] = 0;
        assert_eq!(indicator.sample(&s, t + 2 * DISPLAY), None);
    }
    #[test]
    fn overlay_follows_live_selection_at_the_same_rate() {
        let t = Instant::now();
        let mut indicator = Indicator::default();
        let mut s = connected();
        assert_eq!(indicator.sample(&s, t).unwrap().button, TurboButton::R1);
        s.active.as_mut().unwrap().turbo_button = TurboButton::R2;
        assert_eq!(
            indicator.sample(&s, t + DISPLAY).unwrap().button,
            TurboButton::R2
        );
        s.data[13] = 16;
        s.data[10] = 80;
        assert!(indicator.sample(&s, t + 2 * DISPLAY).is_none());
        assert!(indicator.sample(&s, t + 2 * DISPLAY + HOLD).is_none());
    }
    #[test]
    fn wake_short_tap_hold_and_limit() {
        let t = Instant::now();
        let mut indicator = Indicator::default();
        let mut s = connected();
        s.data[13] = 16;
        indicator.sample(&s, t);
        assert!(indicator.sample(&s, t + DISPLAY).is_none());
        s.data[13] = 0;
        indicator.sample(&s, t + DISPLAY);
        s.data[13] = 16;
        let t = t + 2 * DISPLAY;
        assert!(indicator.sample(&s, t).is_none());
        s.data[13] = 0;
        assert!(indicator.sample(&s, t + HOLD / 2).is_none());
        s.data[13] = 16;
        assert!(indicator.sample(&s, t + HOLD).is_none());
        assert_eq!(indicator.sample(&s, t + 2 * HOLD).unwrap().hz, 8);
        let t = t + 2 * HOLD + DISPLAY;
        assert!(indicator.sample(&s, t).is_none());
        s.data[31] = 0xaf;
        s.data[11] = 0;
        assert_eq!(indicator.sample(&s, t).unwrap().hz, 10);
        assert!(indicator.sample(&s, t + DISPLAY).is_none());
        s.data[11] = 8;
        indicator.sample(&s, t + DISPLAY);
        s.data[11] = 0;
        assert_eq!(indicator.sample(&s, t + DISPLAY).unwrap().hz, 10);
        s.data[31] = 7; // legacy receiver has no session-rate field
        assert!(indicator.sample(&s, t + DISPLAY).is_none());
    }
}
