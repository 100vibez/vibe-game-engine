//! Each change of scene is a load of a recording of input (REQ-INPUT-020).
//!
//! A change is read on a thread, so the number of frames that it takes is not the same from
//! one run to the next. While the engine's `InputRecorder` records or its `InputPlayer` plays,
//! the change is declared as a load: the frames that wait for it are no steps of the
//! recording, and a recording plays the same however long the scene takes to load.

use vibe_engine::input::{InputLoads, InputPlayer, InputRecorder, InputVisit};
use vibe_engine::prelude::*;

use crate::change::SceneChanges;

/// The change that was declared as a load, with its visit. A resource.
#[derive(Default)]
pub(crate) struct DeclaredLoad(Option<(SceneRequest, InputVisit)>);
vibe_engine::resource!(DeclaredLoad);

/// Declares the pending change as a load, and finishes the load once the change is loaded,
/// failed or dropped. Last in the frame's `Update`, so a change asked for in this frame is
/// declared before the next step.
pub(crate) fn declare_loads(
    changes: Res<SceneChanges>,
    scenes: Res<Scenes>,
    mut declared: ResMut<DeclaredLoad>,
    mut recorder: Option<ResMut<InputRecorder>>,
    mut player: Option<ResMut<InputPlayer>>,
) {
    let pending = changes.pending_request();
    let loads = loads_of(&mut recorder, &mut player);
    if let Some((request, visit)) = declared.0.take() {
        if Some(request) == pending {
            declared.0 = Some((request, visit));
            return;
        }
        if let Some(loads) = loads {
            finish(loads, &scenes, request, &visit);
        }
    }
    let (Some(request), Some(destination)) = (pending, changes.pending()) else {
        return;
    };
    let Some(loads) = loads_of(&mut recorder, &mut player) else {
        return;
    };
    declared.0 = Some((request, loads.request(&destination.name)));
}

/// The loads of the recording or playing that is under way, if any.
fn loads_of<'a>(
    recorder: &'a mut Option<ResMut<InputRecorder>>,
    player: &'a mut Option<ResMut<InputPlayer>>,
) -> Option<&'a mut InputLoads> {
    if let Some(player) = player.as_mut().filter(|player| player.is_playing()) {
        return Some(player.loads());
    }
    let recorder = recorder
        .as_mut()
        .filter(|recorder| recorder.is_recording())?;
    Some(recorder.loads())
}

/// Ends the load of `request`: ready when the change is loaded, failed otherwise.
fn finish(loads: &mut InputLoads, scenes: &Scenes, request: SceneRequest, visit: &InputVisit) {
    match scenes.state(request) {
        SceneState::Loaded(_) => loads.ready(visit),
        SceneState::Failed(error) => loads.fail(visit, &error.to_string()),
        _ => loads.fail(visit, "the change was dropped"),
    }
}
