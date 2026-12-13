//! The cursor held in the window while the mouse turns a camera (REQ-INPUT-011).

use crate::ecs::{EventReader, OptionalRes, Res, ResMut};
use crate::{KeyCode, WindowHandle, WindowReport};
use winit::window::{CursorGrabMode, Window};

/// Whether the window holds the cursor: hidden, and kept in the window, so that the mouse can
/// turn a camera as far as the player moves it. Godot calls this the captured mouse mode,
/// Unity a locked cursor.
///
/// The cursor is grabbed from the call of [`Self::grab`] until one of these:
///
/// - the game calls [`Self::release`];
/// - the window loses the focus;
/// - the release key goes down, if the game set one with [`Self::set_release_key`].
///
/// It is not taken again by itself: the game calls `grab` again, for example when the player
/// clicks into the window. A call while the window does not have the focus does nothing.
///
/// [`App`](crate::App) adds the resource, a system of the phase `Input` that reads the focus
/// and the keys from what the window reported, and a system of the phase `Collect` that tells
/// the window. Without a window, only the state changes. While the cursor is grabbed, the
/// motion of the mouse is in `Mouse::raw_delta` of `vibe-input`.
#[derive(Debug, Clone)]
pub struct CursorGrab {
    grabbed: bool,
    focused: bool,
    release_key: Option<KeyCode>,
}
crate::resource!(CursorGrab);

impl Default for CursorGrab {
    fn default() -> Self {
        Self {
            grabbed: false,
            focused: true,
            release_key: None,
        }
    }
}

impl CursorGrab {
    /// Asks for the cursor to be grabbed. Returns whether it is: not while the window does
    /// not have the focus.
    pub fn grab(&mut self) -> bool {
        self.grabbed = self.focused;
        self.grabbed
    }

    /// Gives the cursor back: shown, and free to leave the window.
    pub fn release(&mut self) {
        self.grabbed = false;
    }

    /// Whether the cursor is grabbed.
    #[must_use]
    pub fn is_grabbed(&self) -> bool {
        self.grabbed
    }

    /// Sets the key whose press gives the cursor back, or none. There is none by default; a
    /// game that shows a menu on Escape can set `KeyCode::Escape`.
    pub fn set_release_key(&mut self, key: Option<KeyCode>) {
        self.release_key = key;
    }

    /// The key whose press gives the cursor back, if there is one.
    #[must_use]
    pub fn release_key(&self) -> Option<KeyCode> {
        self.release_key
    }

    /// Follows one thing that the window reported: the focus, and the release key.
    pub(crate) fn note(&mut self, report: &WindowReport) {
        match *report {
            WindowReport::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    self.grabbed = false;
                }
            }
            WindowReport::Key { key, pressed: true } if Some(key) == self.release_key => {
                self.grabbed = false;
            }
            _ => {}
        }
    }
}

/// What the window was last told: whether its cursor is grabbed.
#[derive(Default)]
pub(crate) struct WindowCursor {
    grabbed: bool,
}
crate::resource!(WindowCursor);

/// The system of the phase `Input` that follows the focus and the release key.
pub(crate) fn follow_window(mut grab: ResMut<CursorGrab>, mut reports: EventReader<WindowReport>) {
    for report in reports.read() {
        grab.note(report);
    }
}

/// The system of the phase `Collect` that tells the window when the state changed.
pub(crate) fn tell_window(
    grab: Res<CursorGrab>,
    window: OptionalRes<WindowHandle>,
    mut told: ResMut<WindowCursor>,
) {
    let Some(window) = window.get() else {
        return;
    };
    if told.grabbed == grab.is_grabbed() {
        return;
    }
    told.grabbed = grab.is_grabbed();
    hold_cursor(window.window(), told.grabbed);
}

/// The two calls of a window that grab and show its cursor.
trait CursorWindow {
    fn grab_cursor(&self, mode: CursorGrabMode) -> Result<(), String>;
    fn show_cursor(&self, visible: bool);
}

impl CursorWindow for Window {
    fn grab_cursor(&self, mode: CursorGrabMode) -> Result<(), String> {
        self.set_cursor_grab(mode)
            .map_err(|error| error.to_string())
    }

    fn show_cursor(&self, visible: bool) {
        self.set_cursor_visible(visible);
    }
}

/// Grabs and hides the cursor of a window, or frees and shows it. Returns the mode that the
/// window took, or `None` when it refused.
///
/// `Locked` keeps the cursor in its place; `Confined` keeps it inside the window. macOS and
/// the web have only the first, Windows and X11 only the second, Wayland both. So `Locked` is
/// asked for first. A cursor that the window refuses to grab stays visible.
fn hold_cursor(window: &impl CursorWindow, grabbed: bool) -> Option<CursorGrabMode> {
    if !grabbed {
        let freed = window.grab_cursor(CursorGrabMode::None);
        window.show_cursor(true);
        if let Err(error) = &freed {
            log::warn!("The window did not free the cursor: {error}");
        }
        return freed.ok().map(|()| CursorGrabMode::None);
    }
    let modes = [CursorGrabMode::Locked, CursorGrabMode::Confined];
    let mut errors = Vec::new();
    for mode in modes {
        match window.grab_cursor(mode) {
            Ok(()) => {
                window.show_cursor(false);
                return Some(mode);
            }
            Err(error) => errors.push(error),
        }
    }
    log::warn!("The window did not grab the cursor: {}", errors.join("; "));
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    fn key(key: KeyCode, pressed: bool) -> WindowReport {
        WindowReport::Key { key, pressed }
    }

    #[test]
    fn req_input_011_the_cursor_is_grabbed_from_grab_to_release() {
        let mut cursor = CursorGrab::default();
        assert!(!cursor.is_grabbed());
        assert!(cursor.grab());
        assert!(cursor.is_grabbed());
        cursor.note(&WindowReport::PointerLeft);
        assert!(cursor.is_grabbed());
        cursor.release();
        assert!(!cursor.is_grabbed());
    }

    #[test]
    fn req_input_011_losing_the_focus_gives_the_cursor_back_until_the_game_asks_again() {
        let mut cursor = CursorGrab::default();
        cursor.grab();
        cursor.note(&WindowReport::Focused(false));
        assert!(!cursor.is_grabbed());

        // Without the focus, asking does nothing.
        assert!(!cursor.grab());
        assert!(!cursor.is_grabbed());

        // The focus alone does not take it again.
        cursor.note(&WindowReport::Focused(true));
        assert!(!cursor.is_grabbed());
        assert!(cursor.grab());
    }

    #[test]
    fn req_input_011_the_release_key_gives_the_cursor_back_when_the_game_set_one() {
        let mut cursor = CursorGrab::default();
        cursor.grab();
        cursor.note(&key(KeyCode::Escape, true));
        assert!(cursor.is_grabbed(), "no release key by default");

        cursor.set_release_key(Some(KeyCode::Escape));
        assert_eq!(cursor.release_key(), Some(KeyCode::Escape));
        cursor.note(&key(KeyCode::Escape, false));
        cursor.note(&key(KeyCode::Space, true));
        assert!(cursor.is_grabbed());
        cursor.note(&key(KeyCode::Escape, true));
        assert!(!cursor.is_grabbed());
    }

    /// A window that takes the grab modes of a list, and records what it was told.
    struct FakeWindow {
        takes: Vec<CursorGrabMode>,
        mode: Cell<Option<CursorGrabMode>>,
        visible: Cell<bool>,
        asked: RefCell<Vec<CursorGrabMode>>,
    }

    impl FakeWindow {
        fn taking(takes: &[CursorGrabMode]) -> Self {
            Self {
                takes: takes.to_vec(),
                mode: Cell::new(None),
                visible: Cell::new(true),
                asked: RefCell::new(Vec::new()),
            }
        }
    }

    impl CursorWindow for FakeWindow {
        fn grab_cursor(&self, mode: CursorGrabMode) -> Result<(), String> {
            self.asked.borrow_mut().push(mode);
            if !self.takes.contains(&mode) {
                return Err(format!("{mode:?} is not supported"));
            }
            self.mode.set(Some(mode));
            Ok(())
        }

        fn show_cursor(&self, visible: bool) {
            self.visible.set(visible);
        }
    }

    #[test]
    fn req_input_011_the_window_locks_or_confines_and_hides_the_cursor() {
        use CursorGrabMode::{Confined, Locked, None as Free};

        let mac = FakeWindow::taking(&[Free, Locked]);
        assert_eq!(hold_cursor(&mac, true), Some(Locked));
        assert!(!mac.visible.get());

        let windows = FakeWindow::taking(&[Free, Confined]);
        assert_eq!(hold_cursor(&windows, true), Some(Confined));
        assert_eq!(*windows.asked.borrow(), [Locked, Confined]);
        assert!(!windows.visible.get());

        assert_eq!(hold_cursor(&windows, false), Some(Free));
        assert_eq!(windows.mode.get(), Some(Free));
        assert!(windows.visible.get());

        let neither = FakeWindow::taking(&[Free]);
        assert_eq!(hold_cursor(&neither, true), None);
        assert!(
            neither.visible.get(),
            "a cursor that is not held stays visible"
        );
    }
}
