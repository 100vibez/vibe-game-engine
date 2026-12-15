//! A game that asks to end (REQ-CORE-024).

/// Whether a system asked the app to end.
///
/// A system calls [`Self::ask`], for example when the player presses Quit. The frame in
/// which it asks runs to its end: every system of every phase, among them those that run
/// after the one that asked, and the picture. Then the loop ends instead of starting the next
/// frame:
///
/// - [`App::run`](crate::App::run) closes the window and returns;
/// - [`App::run_without_window`](crate::App::run_without_window) returns;
/// - a game in the editor's Viewport ends, and the editor leaves Play as Stop does.
///
/// A system that has work to do before the end, such as saving, reads [`Self::is_asked`] in
/// the same frame and runs after the system that asks. What the world holds is dropped when
/// `run` returns, so a sound that plays stops there.
///
/// [`App`](crate::App) adds the resource. Nothing takes the request back.
///
/// ```
/// use vibe_core::ecs::*;
/// use vibe_core::{App, EndRequest, Time};
///
/// fn end_after_three_frames(time: Res<Time>, mut end: ResMut<EndRequest>) {
///     if time.frame_count() == 3 {
///         end.ask();
///     }
/// }
///
/// let mut app = App::new();
/// app.add_system(end_after_three_frames);
/// app.run_without_window();
/// assert_eq!(app.world().resource::<Time>().frame_count(), 3);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EndRequest {
    asked: bool,
}
crate::resource!(EndRequest);

impl EndRequest {
    /// Asks the app to end after the frame that runs.
    pub fn ask(&mut self) {
        self.asked = true;
    }

    /// Whether a system asked the app to end.
    #[must_use]
    pub fn is_asked(&self) -> bool {
        self.asked
    }
}
