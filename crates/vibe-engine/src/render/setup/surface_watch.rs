//! What to do when the window gives no texture to draw into, and what to log about it.
//!
//! `wgpu` 30 answers [`wgpu::Surface::get_current_texture`] with a state. Its documentation
//! says: on `Timeout` and `Occluded`, skip the frame and try again; on `Outdated`, configure
//! the surface again; on `Lost`, create the surface again and configure it.
//!
//! A window that the compositor does not show gets no new texture. On Wayland (Hyprland, a
//! window on a workspace that is not shown) the wait for one ends after the time limit of
//! `wgpu` (one second) with `Timeout`, so a hidden window gives one `Timeout` per second.
//! `winit` 0.30 does not report `WindowEvent::Occluded` on Wayland, so the answer of the
//! surface is the only sign that the window is hidden.
//!
//! [`SurfaceWatch`] turns each answer into an [`Action`] and logs once when drawing stops
//! and once when it starts again, not once per frame.

use vibe_renderer::SurfaceError;

/// What the frame does after asking the surface for a texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    /// A texture was acquired: draw and present it.
    Draw,
    /// Leave the frame out. The wait for the texture already took its time.
    Skip,
    /// Leave the frame out and sleep a little, so the loop does not use a whole core.
    Rest,
    /// Configure the surface again, then leave the frame out.
    Reconfigure,
    /// Create the surface again, configure it, then leave the frame out.
    Recreate,
}

/// A line for the log, written only when the state of the surface changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Note {
    /// No texture since this frame, for this reason.
    Stopped(SurfaceError),
    /// A texture again, after this many frames without one. `after` is the reason noted
    /// when drawing stopped.
    Resumed {
        /// The reason noted when drawing stopped.
        after: SurfaceError,
        /// Frames that were left out.
        skipped: u32,
    },
}

impl Note {
    /// The level of the line: a hidden window is normal, a lost surface is not.
    pub(super) fn level(self) -> log::Level {
        let reason = match self {
            Note::Stopped(reason) | Note::Resumed { after: reason, .. } => reason,
        };
        match reason {
            SurfaceError::Timeout | SurfaceError::Occluded => log::Level::Info,
            SurfaceError::Outdated => log::Level::Debug,
            SurfaceError::Lost => log::Level::Warn,
            SurfaceError::Validation => log::Level::Error,
        }
    }

    /// Writes the line to the log.
    pub(super) fn log(self) {
        match self {
            Note::Stopped(reason) => log::log!(
                self.level(),
                "No surface texture ({reason}); frames are left out until there is one"
            ),
            Note::Resumed { skipped, .. } => log::log!(
                self.level(),
                "Surface texture available again after {skipped} frames were left out"
            ),
        }
    }
}

/// Remembers how long the surface has given no texture, and why.
#[derive(Debug, Default)]
pub(super) struct SurfaceWatch {
    /// Frames in a row without a texture.
    skipped: u32,
    /// The last reason that was logged in this run of frames without a texture.
    noted: Option<SurfaceError>,
}

impl SurfaceWatch {
    /// Takes the answer of the surface for this frame (`None` for a texture) and returns
    /// what to do, with the line to log if the state changed.
    pub(super) fn next(&mut self, failure: Option<SurfaceError>) -> (Action, Option<Note>) {
        let Some(reason) = failure else {
            return (Action::Draw, self.resume());
        };
        self.skipped = self.skipped.saturating_add(1);
        let note = if self.noted == Some(reason) {
            None
        } else {
            self.noted = Some(reason);
            Some(Note::Stopped(reason))
        };
        (action_for(reason), note)
    }

    /// Ends a run of frames without a texture.
    fn resume(&mut self) -> Option<Note> {
        let skipped = std::mem::take(&mut self.skipped);
        let after = self.noted.take()?;
        Some(Note::Resumed { after, skipped })
    }
}

/// What `wgpu` documents for each state of the surface.
fn action_for(reason: SurfaceError) -> Action {
    match reason {
        // The acquire waited up to its time limit already.
        SurfaceError::Timeout => Action::Skip,
        // The acquire returned at once; without a rest the loop would spin.
        SurfaceError::Occluded | SurfaceError::Validation => Action::Rest,
        SurfaceError::Outdated => Action::Reconfigure,
        SurfaceError::Lost => Action::Recreate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texture_is_drawn_without_a_line() {
        let mut watch = SurfaceWatch::default();
        assert_eq!(watch.next(None), (Action::Draw, None));
        assert_eq!(watch.next(None), (Action::Draw, None));
    }

    #[test]
    fn a_hidden_window_logs_once_when_it_stops_and_once_when_it_resumes() {
        let mut watch = SurfaceWatch::default();
        let timeout = Some(SurfaceError::Timeout);
        assert_eq!(
            watch.next(timeout),
            (Action::Skip, Some(Note::Stopped(SurfaceError::Timeout)))
        );
        for _ in 0..9 {
            assert_eq!(watch.next(timeout), (Action::Skip, None));
        }
        let resumed = Note::Resumed {
            after: SurfaceError::Timeout,
            skipped: 10,
        };
        assert_eq!(watch.next(None), (Action::Draw, Some(resumed)));
        assert_eq!(watch.next(None), (Action::Draw, None));
        assert_eq!(resumed.level(), log::Level::Info);
    }

    #[test]
    fn a_new_run_of_timeouts_is_logged_again() {
        let mut watch = SurfaceWatch::default();
        watch.next(Some(SurfaceError::Timeout));
        watch.next(None);
        let (_, note) = watch.next(Some(SurfaceError::Timeout));
        assert_eq!(note, Some(Note::Stopped(SurfaceError::Timeout)));
    }

    #[test]
    fn an_occluded_window_rests_instead_of_spinning() {
        let mut watch = SurfaceWatch::default();
        let (action, note) = watch.next(Some(SurfaceError::Occluded));
        assert_eq!(action, Action::Rest);
        assert_eq!(note.map(Note::level), Some(log::Level::Info));
        assert_eq!(
            watch.next(Some(SurfaceError::Occluded)),
            (Action::Rest, None)
        );
    }

    #[test]
    fn an_outdated_surface_is_configured_again() {
        let mut watch = SurfaceWatch::default();
        let (action, note) = watch.next(Some(SurfaceError::Outdated));
        assert_eq!(action, Action::Reconfigure);
        assert_eq!(note.map(Note::level), Some(log::Level::Debug));
    }

    #[test]
    fn a_lost_surface_is_created_again_and_warned_about_once() {
        let mut watch = SurfaceWatch::default();
        let (action, note) = watch.next(Some(SurfaceError::Lost));
        assert_eq!(action, Action::Recreate);
        assert_eq!(note.map(Note::level), Some(log::Level::Warn));
        assert_eq!(
            watch.next(Some(SurfaceError::Lost)),
            (Action::Recreate, None)
        );
    }

    #[test]
    fn a_change_of_reason_is_logged() {
        let mut watch = SurfaceWatch::default();
        watch.next(Some(SurfaceError::Timeout));
        let (_, note) = watch.next(Some(SurfaceError::Validation));
        assert_eq!(note, Some(Note::Stopped(SurfaceError::Validation)));
        assert_eq!(note.map(Note::level), Some(log::Level::Error));
        let (_, note) = watch.next(None);
        assert_eq!(
            note,
            Some(Note::Resumed {
                after: SurfaceError::Validation,
                skipped: 2
            })
        );
    }
}
