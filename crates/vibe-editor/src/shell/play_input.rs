//! Where the input goes while Play shows the game in the Viewport (REQ-EDITOR-251,
//! REQ-EDITOR-252): to the game while it has the input, as the engine's input reports, and to
//! the editor otherwise.
//!
//! The game has the input when Play starts. The release keys (Shift+F1 by default), a click
//! outside the game picture and the editor's window losing the focus give it back to the editor;
//! the release keys again, or a click on the pill of the Viewport, give it to the game. While
//! the editor has the input, a click into the Viewport is the editor's: it selects what the
//! game draws there, or grabs the gizmo (REQ-EDITOR-273). While the game has the input, the
//! keys, the text and the pointer in the Viewport go to the game, and no key reaches the
//! editor's shortcuts or a field; the pointer still moves over the rest of the editor, so that
//! a click there is seen.

mod keys;

use vibe_core::{KeyCode, MouseButton, ScrollUnit, TouchPhase, WindowReport};

use crate::session::EditorSession;

/// What the routing of the input does to the session.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    /// Gives the input to the game (`true`) or back to the editor.
    Give(bool),
    SwitchCamera,
    /// Sends a report to the game.
    Send(WindowReport),
}

/// The place of the picture, for the pointer's place in the game.
#[derive(Debug, Clone, Copy)]
struct Area {
    /// The picture, in points.
    rect: egui::Rect,
    /// The displayed size can differ from the requested size on either axis.
    frame: Option<[u32; 2]>,
    /// Pixels to a point.
    scale: f32,
}

impl Area {
    fn contains(self, point: egui::Pos2) -> bool {
        self.rect.is_positive() && self.rect.contains(point)
    }

    /// The place of `pos` in the game: in pixels from the top left corner of the picture.
    fn pixel(self, pos: egui::Pos2) -> Option<egui::Vec2> {
        if !self.contains(pos) {
            return None;
        }
        let scale = match self.frame {
            Some([w, h]) => egui::vec2(w as f32, h as f32) / self.rect.size(),
            None => egui::Vec2::splat(self.scale),
        };
        Some((pos - self.rect.min) * scale)
    }
}

/// What the routing keeps from one frame to the next.
#[derive(Default)]
pub(super) struct PlayInput {
    /// Whether the game has the input, as the routing of this frame sees it.
    has_input: bool,
    camera_keys: Option<egui::KeyboardShortcut>,
    /// The modifiers that the game was told are down.
    modifiers: egui::Modifiers,
    /// The keys and buttons that the game was told are down, so that they come up in the
    /// game when the editor takes the input.
    keys: Vec<KeyCode>,
    buttons: Vec<MouseButton>,
    /// Last position in displayed pixels, absent outside the picture.
    pointer: Option<egui::Vec2>,
    /// Return focus to the picture on a keyboard handoff, never on a click elsewhere.
    focus_picture: bool,
    /// Whether the window was told to hold the pointer.
    pointer_held: bool,
    /// Whether the window has the focus at the end of the events of this frame. A window
    /// that lost the focus and got it back within one frame, as a new window does, did not
    /// lose it for the user.
    focused_at_end: bool,
}

impl PlayInput {
    /// Routes the input of this frame, before the editor reads it, while a game plays in the
    /// Viewport `viewport`; tells the window to hide and hold the pointer while the game holds
    /// it.
    pub(super) fn route(
        &mut self,
        ctx: &egui::Context,
        session: &mut EditorSession,
        viewport: egui::Rect,
    ) -> bool {
        self.focus_picture = false;
        if session.game_in_viewport() {
            let area = Area {
                rect: viewport,
                frame: session.game_frame_size(),
                scale: ctx.pixels_per_point(),
            };
            let release = session.preferences.play.release_shortcut();
            self.has_input = session.game_has_input();
            self.camera_keys = Some(session.preferences.play.camera_shortcut());
            let steps = ctx.input_mut(|input| self.take(input, area, release));
            for step in steps {
                match step {
                    Step::Give(to_game) => session.set_game_input(to_game),
                    Step::SwitchCamera => session.switch_play_camera(),
                    Step::Send(report) => session.send_game_input(report),
                }
            }
        } else {
            *self = Self {
                pointer_held: self.pointer_held,
                ..Self::default()
            };
        }
        self.hold_pointer(ctx, session.game_holds_pointer());
        self.focus_picture
    }

    /// Takes from `input` what goes to the game, and gives what it does.
    fn take(
        &mut self,
        input: &mut egui::InputState,
        area: Area,
        release: egui::KeyboardShortcut,
    ) -> Vec<Step> {
        let mut steps = Vec::new();
        let events = std::mem::take(&mut input.events);
        let last_focus = events.iter().rev().find_map(|event| match event {
            egui::Event::WindowFocused(focused) => Some(*focused),
            _ => None,
        });
        self.focused_at_end = last_focus.unwrap_or(true);
        // A resize or a newly displayed frame can change the pixel under a still pointer.
        let moved = events
            .iter()
            .any(|e| matches!(e, egui::Event::PointerMoved(_)));
        let pointer = input
            .pointer
            .hover_pos()
            .filter(|pos| !moved && area.pixel(*pos) != self.pointer);
        if let Some(pos) = pointer {
            self.pointer_moved(pos, area, &mut steps);
        }
        let mut kept = Vec::with_capacity(events.len());
        for event in events {
            if self.event(&event, area, release, &mut steps) {
                kept.push(event);
            }
        }
        if self.has_input {
            self.follow_modifiers(input.modifiers, &mut steps);
        }
        input.raw.events.clone_from(&kept);
        input.events = kept;
        steps
    }

    /// Routes one event. Returns whether the editor gets it too.
    fn event(
        &mut self,
        event: &egui::Event,
        area: Area,
        release: egui::KeyboardShortcut,
        steps: &mut Vec<Step>,
    ) -> bool {
        match event {
            egui::Event::Key { .. } => self.key_event(event, release, steps),
            egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) => {
                !self.has_input
            }
            egui::Event::PointerMoved(pos) => {
                self.pointer_moved(*pos, area, steps);
                true
            }
            egui::Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => {
                self.button(*pos, *button, *pressed, area, steps);
                true
            }
            egui::Event::MouseWheel {
                unit, delta, phase, ..
            } => {
                self.wheel(*unit, *delta, scroll_phase(*phase), area, steps);
                true
            }
            egui::Event::MouseMoved(delta) => {
                if self.has_input {
                    let (x, y) = (delta.x, delta.y);
                    steps.push(Step::Send(WindowReport::RawMotion { x, y }));
                }
                true
            }
            egui::Event::WindowFocused(false) => {
                if !self.focused_at_end {
                    self.focus_picture = false;
                    self.give(false, steps);
                }
                true
            }
            egui::Event::PointerGone => {
                if self.has_input && self.pointer.is_some() {
                    steps.push(Step::Send(WindowReport::PointerLeft));
                }
                self.pointer = None;
                true
            }
            _ => true,
        }
    }

    /// Routes a key: the release keys give the input to the editor or to the game, the other
    /// keys go to the game while it has the input. Returns whether the editor gets the key.
    fn key_event(
        &mut self,
        event: &egui::Event,
        release: egui::KeyboardShortcut,
        steps: &mut Vec<Step>,
    ) -> bool {
        let egui::Event::Key {
            key,
            physical_key,
            pressed,
            repeat,
            modifiers,
        } = event
        else {
            return true;
        };
        let releases =
            *pressed && *key == release.logical_key && modifiers.matches_exact(release.modifiers);
        let switches = self.camera_keys.is_some_and(|keys| {
            *key == keys.logical_key && modifiers.matches_exact(keys.modifiers)
        });
        if !self.has_input && switches {
            if *pressed && !repeat {
                steps.push(Step::SwitchCamera);
            }
            return false;
        }
        if !self.has_input {
            if releases && !repeat {
                // The modifiers of the keys are down already: the game is not told them.
                self.modifiers = *modifiers;
                self.give(true, steps);
            }
            return !releases;
        }
        if releases && !repeat {
            self.give(false, steps);
            self.focus_picture = true;
        } else if !repeat {
            let key = keys::key_code(physical_key.unwrap_or(*key));
            self.key(key, *pressed, steps);
        }
        false
    }

    /// The wheel turned: sent to the game while it has the input and the pointer is in the
    /// Viewport, in lines, or in pixels for a wheel that measures in points, with the phase
    /// of the gesture (ADR-0167).
    fn wheel(
        &mut self,
        unit: egui::MouseWheelUnit,
        delta: egui::Vec2,
        phase: TouchPhase,
        area: Area,
        steps: &mut Vec<Step>,
    ) {
        if !(self.has_input && self.pointer.is_some()) {
            return;
        }
        let (delta, unit) = match unit {
            egui::MouseWheelUnit::Point => (delta * area.scale, ScrollUnit::Pixels),
            egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => (delta, ScrollUnit::Lines),
        };
        let (x, y) = (delta.x, delta.y);
        steps.push(Step::Send(WindowReport::Scrolled { x, y, unit, phase }));
    }

    /// A key that went down or up in the game.
    fn key(&mut self, key: Option<KeyCode>, pressed: bool, steps: &mut Vec<Step>) {
        let Some(key) = key else {
            return;
        };
        let held = self.keys.contains(&key);
        if pressed && !held {
            self.keys.push(key);
        } else if !pressed && held {
            self.keys.retain(|down| *down != key);
        }
        if pressed != held {
            steps.push(Step::Send(WindowReport::Key { key, pressed }));
        }
    }

    /// The modifiers that went down or up while the game had the input. egui tells them apart
    /// from the keys.
    fn follow_modifiers(&mut self, now: egui::Modifiers, steps: &mut Vec<Step>) {
        let before = keys::modifier_keys(self.modifiers);
        let after = keys::modifier_keys(now);
        for key in before.iter().filter(|key| !after.contains(key)) {
            self.key(Some(*key), false, steps);
        }
        for key in after.iter().filter(|key| !before.contains(key)) {
            self.key(Some(*key), true, steps);
        }
        self.modifiers = now;
    }

    /// The pointer moved to `pos`: into the Viewport, in it, or out of it.
    fn pointer_moved(&mut self, pos: egui::Pos2, area: Area, steps: &mut Vec<Step>) {
        let pixel = area.pixel(pos);
        if self.has_input {
            if pixel.is_some() && self.pointer.is_none() {
                steps.push(Step::Send(WindowReport::PointerEntered));
            }
            if let Some(egui::Vec2 { x, y }) = pixel {
                steps.push(Step::Send(WindowReport::PointerMoved { x, y }));
            } else if self.pointer.is_some() {
                steps.push(Step::Send(WindowReport::PointerLeft));
            }
        }
        self.pointer = pixel;
    }

    /// A button went down or up at `pos`. A press outside the Viewport gives the input back
    /// to the editor; while the editor has the input, a press in the Viewport is the editor's.
    fn button(
        &mut self,
        pos: egui::Pos2,
        button: egui::PointerButton,
        pressed: bool,
        area: Area,
        steps: &mut Vec<Step>,
    ) {
        let inside = area.contains(pos);
        let button = game_button(button);
        if pressed && !inside {
            self.focus_picture = false;
            self.give(false, steps);
            return;
        }
        if !self.has_input {
            return;
        }
        let held = self.buttons.contains(&button);
        if pressed && !held {
            self.buttons.push(button);
        } else if !pressed && held {
            self.buttons.retain(|down| *down != button);
        } else {
            return;
        }
        steps.push(Step::Send(WindowReport::MouseButton { button, pressed }));
    }

    /// Gives the input to the game, or back to the editor. The keys and buttons that the game
    /// was told are down come up in the game first.
    fn give(&mut self, to_game: bool, steps: &mut Vec<Step>) {
        if self.has_input == to_game {
            return;
        }
        if !to_game {
            for key in std::mem::take(&mut self.keys) {
                steps.push(Step::Send(WindowReport::Key {
                    key,
                    pressed: false,
                }));
            }
            for button in std::mem::take(&mut self.buttons) {
                steps.push(Step::Send(WindowReport::MouseButton {
                    button,
                    pressed: false,
                }));
            }
            self.modifiers = egui::Modifiers::NONE;
        }
        self.has_input = to_game;
        steps.push(Step::Give(to_game));
    }

    /// Hides the pointer and holds it in the window while `hold`, as the game asked.
    fn hold_pointer(&mut self, ctx: &egui::Context, hold: bool) {
        if hold {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        if hold == self.pointer_held {
            return;
        }
        self.pointer_held = hold;
        let grab = if hold {
            egui::CursorGrab::Locked
        } else {
            egui::CursorGrab::None
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(grab));
    }
}

/// The engine's button for a button of egui.
fn game_button(button: egui::PointerButton) -> MouseButton {
    match button {
        egui::PointerButton::Primary => MouseButton::Left,
        egui::PointerButton::Secondary => MouseButton::Right,
        egui::PointerButton::Middle => MouseButton::Middle,
        egui::PointerButton::Extra1 => MouseButton::Other(3),
        egui::PointerButton::Extra2 => MouseButton::Other(4),
    }
}

/// The phase of a scroll, from that of the interface library.
fn scroll_phase(phase: egui::TouchPhase) -> TouchPhase {
    match phase {
        egui::TouchPhase::Start => TouchPhase::Started,
        egui::TouchPhase::Move => TouchPhase::Moved,
        egui::TouchPhase::End => TouchPhase::Ended,
        egui::TouchPhase::Cancel => TouchPhase::Cancelled,
    }
}

#[cfg(test)]
mod tests;
