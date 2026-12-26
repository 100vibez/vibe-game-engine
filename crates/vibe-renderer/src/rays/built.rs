//! Whether the top structure of a ray scene exists on the GPU (REQ-RND-107).
//!
//! A frame records the build of the structure into the commands of the graph, and the queue
//! can refuse those commands. A scene that called its structure built when the build was
//! recorded would then trace against a structure that was never built, in every later frame.
//! So the scene keeps the token of the recording, and the structure counts as built once the
//! queue took that recording.

use std::sync::Arc;

use crate::graph::GraphSubmission;

/// The state of the top structure of a scene.
#[derive(Clone)]
pub(super) enum Built {
    /// No build of it is recorded.
    No,
    /// Its build is in commands that the caller submits and checks itself.
    Yes,
    /// Its build is in a recording of the graph.
    In(Arc<GraphSubmission>),
}

impl Built {
    /// The state after a build was recorded, in `recording` if the graph records.
    pub fn recorded(recording: Option<&Arc<GraphSubmission>>) -> Self {
        recording.map_or(Self::Yes, |recording| Self::In(Arc::clone(recording)))
    }

    /// Whether commands of `recording` can use the structure without a build of their own:
    /// the queue took its build, or the build is earlier in the same recording.
    pub fn holds_for(&self, recording: Option<&Arc<GraphSubmission>>) -> bool {
        match self {
            Self::No => false,
            Self::Yes => true,
            Self::In(built) => {
                built.accepted() || recording.is_some_and(|now| Arc::ptr_eq(now, built))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recording() -> Arc<GraphSubmission> {
        Arc::default()
    }

    // REQ-RND-107, criterion 4
    #[test]
    fn req_rnd_107_a_structure_counts_as_built_once_the_queue_took_its_recording() {
        let (first, second) = (recording(), recording());
        assert!(!Built::No.holds_for(None));
        assert!(!Built::No.holds_for(Some(&first)));
        assert!(Built::Yes.holds_for(None));
        assert!(Built::Yes.holds_for(Some(&first)));
        assert!(matches!(Built::recorded(None), Built::Yes));

        // While the recording is open, its own later commands can use the structure.
        let built = Built::recorded(Some(&first));
        assert!(built.holds_for(Some(&first)));
        // A recording that was never submitted built nothing for another one.
        assert!(!built.holds_for(Some(&second)));
        assert!(!built.holds_for(None));

        first.finish(Some(true));
        assert!(built.holds_for(Some(&second)));
        assert!(built.holds_for(None));
    }

    // REQ-RND-107, criterion 4
    #[test]
    fn req_rnd_107_a_structure_of_a_refused_recording_does_not_count_as_built() {
        let (first, second) = (recording(), recording());
        let built = Built::recorded(Some(&first));
        first.finish(Some(false));
        assert!(!built.holds_for(Some(&second)));
        assert!(!built.holds_for(None));
    }
}
