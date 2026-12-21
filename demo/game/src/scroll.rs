//! Scrolling down pauses a level, scrolling in a menu moves its focus one item for each notch
//! of a wheel or line of a touchpad, and the scrolling that goes on after the mode changed
//! does neither (REQ-DEMO-004, criterion 2; ADR-0167).
//!
//! A touchpad keeps scrolling by itself for a while after the fingers leave it (momentum).
//! The window reports that as more of the gesture, with no mark of its own, and it flows
//! without a gap. So after a change of mode, such as Resume or the pause that a scroll
//! opened, every scroll is ignored until none has come for [`QUIET`]: the stream is then
//! over. After the gap a wheel counts at once, and a touchpad from the start of its next
//! gesture. A gesture begun during the momentum is ignored until it stops.

use std::time::Duration;

use vibe_engine::core::{ScrollUnit, TouchPhase, WindowReport};
use vibe_engine::ecs::{EventReader, EventWriter};
use vibe_engine::prelude::*;
use vibe_engine::ui::MenuCommand;

use crate::mode::Mode;

/// How long no scroll must come before the scrolling after a change of mode is over.
pub const QUIET: Duration = Duration::from_millis(120);

/// The pixels of a touchpad that move the focus of a menu one item, as a notch of a wheel,
/// one line, does.
pub const LINE_PIXELS: f32 = 20.0;

/// What the guard knows of the scrolls. A resource.
#[derive(Default)]
pub(crate) struct ScrollGuard {
    /// The mode in the last frame, to see a change.
    was: Mode,
    /// Scrolls are ignored, from a change of mode until a gap of `QUIET`.
    ignoring: bool,
    /// After the gap, a touchpad counts from its next `Started`.
    wants_start: bool,
    /// When the last scroll came.
    last: Duration,
    /// The lines of the scrolls of this frame that count, down negative.
    counted: Vec<f32>,
    /// The lines scrolled in a menu that have not moved its focus yet, down negative.
    lines: f32,
}
vibe_engine::resource!(ScrollGuard);

impl ScrollGuard {
    /// Whether the player scrolled down in this frame in a way that pauses.
    pub(crate) fn scrolled_down(&self) -> bool {
        self.counted.iter().any(|lines| *lines < 0.0)
    }

    /// Notes the scrolls of this frame, at `now`, and keeps the lines of those that count.
    fn count(&mut self, now: Duration, mode: Mode, scrolls: &[Scroll]) {
        // The first mode of the game is not a change: nothing scrolled before it.
        if self.was != mode && self.was != Mode::Starting {
            self.ignoring = true;
            self.lines = 0.0;
        }
        self.was = mode;
        self.counted.clear();
        for scroll in scrolls {
            self.end_if_quiet(now);
            self.last = now;
            if self.counts(scroll) {
                self.counted.push(scroll.lines());
            }
        }
        self.end_if_quiet(now);
    }

    /// The step of the focus of a menu for the lines that counted: one item a frame, for
    /// each whole line, down to the next item. The rest waits for the next frames.
    fn menu_step(&mut self) -> Option<MenuCommand> {
        self.lines += self.counted.iter().sum::<f32>();
        if self.lines <= -1.0 {
            self.lines += 1.0;
            return Some(MenuCommand::Next);
        }
        if self.lines >= 1.0 {
            self.lines -= 1.0;
            return Some(MenuCommand::Previous);
        }
        None
    }

    fn end_if_quiet(&mut self, now: Duration) {
        if self.ignoring && now.saturating_sub(self.last) >= QUIET {
            self.ignoring = false;
            self.wants_start = true;
        }
    }

    fn counts(&mut self, scroll: &Scroll) -> bool {
        if self.ignoring {
            return false;
        }
        if scroll.unit == ScrollUnit::Lines || scroll.phase == TouchPhase::Started {
            self.wants_start = false;
        }
        !self.wants_start
    }
}

/// One scroll of the window.
struct Scroll {
    y: f32,
    unit: ScrollUnit,
    phase: TouchPhase,
}

impl Scroll {
    /// How far it scrolled, in lines: notches of a wheel.
    fn lines(&self) -> f32 {
        match self.unit {
            ScrollUnit::Lines => self.y,
            ScrollUnit::Pixels => self.y / LINE_PIXELS,
        }
    }
}

/// Notes the scrolls of the frame, and moves the focus of the menu in front with those that
/// count when no level plays. In the group `MenuControls`, so that the menu moves in the
/// same frame; the pause reads the guard later ([`ScrollGuard::scrolled_down`]).
pub(crate) fn read_scrolls(
    (time, mode): (Res<Time>, Res<Mode>),
    mut reports: EventReader<WindowReport>,
    mut guard: ResMut<ScrollGuard>,
    mut menus: EventWriter<MenuCommand>,
) {
    let scrolls: Vec<Scroll> = reports
        .read()
        .filter_map(|report| match *report {
            WindowReport::Scrolled { y, unit, phase, .. } => Some(Scroll { y, unit, phase }),
            _ => None,
        })
        .collect();
    guard.count(time.elapsed(), *mode, &scrolls);
    if mode.plays() {
        return;
    }
    if let Some(step) = guard.menu_step() {
        menus.send(step);
    }
}
