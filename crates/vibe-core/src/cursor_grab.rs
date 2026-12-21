//! The cursor held in the window while the mouse turns a camera (REQ-INPUT-011).

use crate::ecs::{EventReader, OptionalRes, Res, ResMut};
use crate::{KeyCode, WindowHandle, WindowReport};
use winit::window::{CursorGrabMode, Window};

/// Whether the window holds the cursor: hidden, and kept in the window, so that the mouse can
/// turn a camera as far as the player moves it.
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
/// While the grab is suspended ([`Self::set_suspended`]), the cursor is shown and free, but
/// what the game asked for is kept: the cursor is grabbed again when the suspension ends,
/// unless one of the three above gave it back in between. The menus of `vibe-engine` suspend
/// it while a menu takes the input.
///
/// [`App`](crate::App) adds the resource, a system of the phase `Input` that reads the focus
/// and the keys from what the window reported, and a system of the phase `Collect` that tells
/// the window. Without a window, only the state changes. While the cursor is grabbed, and
/// only then, the window hands the motion of the mouse over, into `Mouse::raw_delta` of
/// `vibe-input` (REQ-INPUT-018).
#[derive(Debug, Clone)]
pub struct CursorGrab {
    /// The game asked for the grab, and nothing gave the cursor back since.
    asked: bool,
    /// The grab is suspended: the cursor is free whatever the game asked for.
    suspended: bool,
    focused: bool,
    release_key: Option<KeyCode>,
}
crate::resource!(CursorGrab);

impl Default for CursorGrab {
    fn default() -> Self {
        Self {
            asked: false,
            suspended: false,
            focused: true,
            release_key: None,
        }
    }
}

impl CursorGrab {
    /// Asks for the cursor to be grabbed. Returns whether it is: not while the window does
    /// not have the focus, and not while the grab is suspended, after which it is.
    pub fn grab(&mut self) -> bool {
        self.asked = self.focused;
        self.is_grabbed()
    }

    /// Gives the cursor back: shown, and free to leave the window.
    pub fn release(&mut self) {
        self.asked = false;
    }

    /// Whether the cursor is grabbed: the game asked for it, nothing gave it back since, and
    /// the grab is not suspended.
    #[must_use]
    pub fn is_grabbed(&self) -> bool {
        self.asked && !self.suspended
    }

    /// Suspends the grab, or ends the suspension. While it is suspended, the cursor is shown
    /// and free, and what the game asked for is kept for when it ends. The focus and the
    /// release key still give the cursor back meanwhile.
    pub fn set_suspended(&mut self, suspended: bool) {
        self.suspended = suspended;
    }

    /// Whether the grab is suspended.
    #[must_use]
    pub fn is_suspended(&self) -> bool {
        self.suspended
    }

    /// Sets the key whose press gives the cursor back, or none. There is none by default. A
    /// menu frees the cursor by itself, and the cursor is held again after it; the release
    /// key gives the cursor back until the game asks again.
    pub fn set_release_key(&mut self, key: Option<KeyCode>) {
        self.release_key = key;
    }

    /// The key whose press gives the cursor back, if there is one.
    #[must_use]
    pub fn release_key(&self) -> Option<KeyCode> {
        self.release_key
    }

    /// Follows one thing that the window reported: the focus, and the release key.
    /// Also used by the input plugin for reports confined to the loading view.
    #[doc(hidden)]
    pub fn note(&mut self, report: &WindowReport) {
        match *report {
            WindowReport::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    self.asked = false;
                }
            }
            WindowReport::Key { key, pressed: true } if Some(key) == self.release_key => {
                self.asked = false;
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

    #[test]
    fn req_ui_004_a_suspended_grab_frees_the_cursor_and_comes_back_after() {
        let mut cursor = CursorGrab::default();
        cursor.grab();
        cursor.set_suspended(true);
        assert!(cursor.is_suspended());
        assert!(!cursor.is_grabbed());
        cursor.set_suspended(false);
        assert!(cursor.is_grabbed(), "what the game asked for is kept");

        // Asking while suspended holds the cursor when the suspension ends.
        cursor.release();
        cursor.set_suspended(true);
        assert!(!cursor.grab());
        cursor.set_suspended(false);
        assert!(cursor.is_grabbed());
    }

    #[test]
    fn req_ui_004_the_focus_and_the_release_key_win_over_a_suspension() {
        let mut cursor = CursorGrab::default();
        cursor.set_release_key(Some(KeyCode::Escape));
        for given_back in [WindowReport::Focused(false), key(KeyCode::Escape, true)] {
            cursor.note(&WindowReport::Focused(true));
            cursor.grab();
            cursor.set_suspended(true);
            cursor.note(&given_back);
            cursor.set_suspended(false);
            assert!(!cursor.is_grabbed(), "{given_back:?} gave it back");
        }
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
