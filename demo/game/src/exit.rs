//! The exits of a level: the player who enters one goes on to the next scene.

use std::path::PathBuf;

use vibe_engine::assets::project::Project;
use vibe_engine::assets::AssetRoot;
use vibe_engine::ecs::EventReader;
use vibe_engine::physics::CollisionStarted;
use vibe_engine::prelude::*;

use crate::change::{Destination, SceneChanges};
use crate::components::{LevelExit, Player};

/// Changes to the scene of the exit that a player entered in this frame. The scene is an
/// asset, named by its identity or by its path under the asset root.
pub(crate) fn leave_by_exits(
    mut mode: ResMut<crate::mode::Mode>,
    mut changes: ResMut<SceneChanges>,
    mut started: EventReader<CollisionStarted>,
    exits: Query<&LevelExit>,
    players: Query<(), With<Player>>,
    root: Res<AssetRoot>,
    mut scenes: ResMut<Scenes>,
) {
    if !mode.plays() {
        return;
    }
    let entered: Vec<&LevelExit> = started
        .read()
        .filter_map(|event| {
            let pairs = [
                (event.entity_a, event.entity_b),
                (event.entity_b, event.entity_a),
            ];
            pairs.into_iter().find_map(|(exit, player)| {
                let exit = exits.get(exit)?;
                players.get(player).map(|()| exit)
            })
        })
        .collect();
    let Some(exit) = entered.first() else {
        return;
    };
    let next = Destination::of_asset(&root, &exit.scene);
    // Where the scene is now, which its identity does not say.
    if let Ok(path) = root.path_of(&exit.scene) {
        let file = path.to_path_buf(root.folder());
        log::info!("The player leaves for {}", file.display());
    }
    changes.request(next, &mut scenes, &mut mode);
}

/// The change the last switch asked for, once, in the Update after Use.
#[derive(Debug, Clone)]
pub struct EndRequested {
    /// File as resolved by the project.
    pub file: PathBuf,
    /// Handle of the actual change of scene.
    pub request: SceneRequest,
}
event!(EndRequested);

/// Below the lowest floor, a fallen player or crate restarts the Tower.
/// Reload the whole puzzle so that lost crates and the platform return together.
/// It is a change of scene as the exits make, with the loading view.
pub(crate) fn leave_tower(
    mut mode: ResMut<crate::mode::Mode>,
    mut changes: ResMut<SceneChanges>,
    players: Query<&Transform, With<Player>>,
    crates: Query<&Transform, With<crate::Pickup>>,
    mut switches: Query<&mut crate::LastSwitch>,
    project: OptionalRes<Project>,
    mut scenes: ResMut<Scenes>,
    mut reports: vibe_engine::ecs::EventWriter<EndRequested>,
) {
    if !mode.plays() {
        return;
    }
    if switches.is_empty() {
        return;
    }
    const LOST_HEIGHT: f32 = -8.;
    let lost = players
        .iter()
        .chain(crates.iter())
        .any(|at| at.position.y < LOST_HEIGHT);
    if lost {
        log::info!("Restarting the Tower after a fall");
        let tower = Destination::of_key(project.get(), "Scenes/Tower.vscene");
        changes.request(tower, &mut scenes, &mut mode);
        return;
    }
    for mut switch in switches.iter_mut() {
        if !switch.pressed || switch.sent {
            continue;
        }
        switch.sent = true;
        let end = Destination::of_key(project.get(), "Scenes/End.vscene");
        let SceneSource::File(file) = end.source.clone() else {
            continue;
        };
        if let Some(request) = changes.request(end, &mut scenes, &mut mode) {
            reports.send(EndRequested { file, request });
        }
    }
}
