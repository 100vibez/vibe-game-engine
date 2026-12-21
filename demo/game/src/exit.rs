//! The exits of a level: the player who enters one goes on to the next scene.

use std::path::PathBuf;

use vibe_engine::assets::project::Project;
use vibe_engine::ecs::EventReader;
use vibe_engine::physics::CollisionStarted;
use vibe_engine::prelude::*;

use crate::components::{LevelExit, Player};

/// Changes to the scene of the exit that a player entered in this frame. The scene is named
/// by its path in the first content folder of the project, or by its path as it is when the
/// game runs no project.
pub(crate) fn leave_by_exits(
    mut started: EventReader<CollisionStarted>,
    exits: Query<&LevelExit>,
    players: Query<(), With<Player>>,
    project: OptionalRes<Project>,
    mut scenes: ResMut<Scenes>,
) {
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
    let file = project
        .get()
        .and_then(|project| project.scene_file(&exit.scene));
    let file = file.unwrap_or_else(|| PathBuf::from(&exit.scene));
    log::info!("The player leaves for {}", file.display());
    scenes.change_to(SceneSource::File(file));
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
/// This also works before the demo's menu and Restart action are available.
pub(crate) fn leave_tower(
    players: Query<&Transform, With<Player>>,
    crates: Query<&Transform, With<crate::Pickup>>,
    mut switches: Query<&mut crate::LastSwitch>,
    project: OptionalRes<Project>,
    mut scenes: ResMut<Scenes>,
    mut reports: vibe_engine::ecs::EventWriter<EndRequested>,
) {
    if switches.is_empty() {
        return;
    }
    const LOST_HEIGHT: f32 = -8.;
    let lost = players
        .iter()
        .chain(crates.iter())
        .any(|at| at.position.y < LOST_HEIGHT);
    if lost {
        let key = "Scenes/Tower.vscene";
        let file = project
            .get()
            .and_then(|p| p.scene_file(key))
            .unwrap_or_else(|| PathBuf::from(key));
        log::info!("Restarting the Tower after a fall");
        scenes.change_to(SceneSource::File(file));
        return;
    }
    for mut switch in switches.iter_mut() {
        if !switch.pressed || switch.sent {
            continue;
        }
        switch.sent = true;
        let key = "Scenes/End.vscene";
        let file = project
            .get()
            .and_then(|p| p.scene_file(key))
            .unwrap_or_else(|| PathBuf::from(key));
        let request = scenes.change_to_in_background(SceneSource::File(file.clone()));
        reports.send(EndRequested { file, request });
    }
}
