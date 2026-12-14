//! The demo game: a small game made in the editor and run by the engine
//! (`devlog/roadmap/demo-game.md`).
//!
//! The game is the project in `demo/project`, which the editor opens. This crate starts the
//! engine on it: the engine reads the project file and runs its start scene (ADR-0023).
//!
//! The levels are built from the components of this crate ([`components`]), which the
//! scenes name: the [`Player`] walks, looks, jumps and carries a [`Pickup`] onto a
//! [`PressurePlate`], which opens a [`Door`]; a [`LevelExit`] changes to the next scene.
//!
//! When the systems run:
//!
//! | Phase | Systems |
//! |---|---|
//! | `Update` | New players and pickups get what the demo keeps of them; the player reads the actions, turns its view and sets its walk; a player in an exit changes the scene |
//! | `FixedStep`, before physics | Picking up, dropping and throwing; carrying; the doors move |
//! | `FixedStep`, after physics | The plates find whether something is on them |

use std::ffi::OsString;
use std::path::PathBuf;

use vibe_engine::assets::project::{project_beside_program, Project};
use vibe_engine::physics::{sync_removed_bodies, sync_velocities_from_rapier};
use vibe_engine::prelude::*;
use vibe_engine::renderer::{
    Bloom, BloomSettings, ContactShadowSettings, ContactShadows, IndirectLight, LampShadows,
    Occlusion, QualityTier, Reflections, Smoothing, SunShadows,
};

pub mod bindings;
pub mod carry;
pub mod components;
mod exit;
pub mod player;
mod puzzle;

pub use components::{Door, LevelExit, Pickup, Player, PlayerState, PressurePlate};

/// The project folder of the demo in this repository, where the crate was built.
pub const PROJECT_FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../project");

/// The folder of the project where `scripts/fetch_demo_content.py` puts the CC0 content that
/// the levels are made of: materials, models and the sky. It is not kept in git.
pub const FETCHED_CONTENT: &str = "Content/Fetched";

/// What a player is told when the project has no fetched content: the levels are then drawn
/// without their materials, models and sky, and the log says why and how to fetch it.
/// `None` when the content is there, and for a build, which reads it from its pack.
#[must_use]
pub fn missing_content(project: &Project) -> Option<String> {
    let folder = project.root().join(FETCHED_CONTENT);
    if project.packs().is_some() || folder.is_dir() {
        return None;
    }
    Some(format!(
        "The content of the demo is not in {}: the levels are drawn without their materials, \
         models and sky. Fetch it with `python3 scripts/fetch_demo_content.py`.",
        folder.display()
    ))
}

/// The folder of the project to run: the first argument when there is one, or else the
/// folder of the program when it has a project file, as a build has (ADR-0034), or else
/// [`PROJECT_FOLDER`].
pub fn project_folder(mut arguments: impl Iterator<Item = OsString>) -> PathBuf {
    arguments
        .next()
        .map(PathBuf::from)
        .or_else(project_beside_program)
        .unwrap_or_else(|| PathBuf::from(PROJECT_FOLDER))
}

/// The game on a project, as the demo runs it: its components, its systems and the
/// bindings of the project (`Config/Bindings.json`) over the defaults. It warns in the log
/// when the fetched content is missing ([`missing_content`]).
#[must_use]
pub fn game(project: Project) -> Game {
    if let Some(missing) = missing_content(&project) {
        log::warn!("{missing}");
    }
    let actions = bindings::bindings_of(&project);
    Game::new()
        .project(project)
        .render_pipeline_config(render_config())
        .resource(actions)
        .register_component::<Player>("Player")
        .register_component::<Pickup>("Pickup")
        .register_component::<PressurePlate>("PressurePlate")
        .register_component::<Door>("Door")
        .register_component::<LevelExit>("LevelExit")
        .plugin(DemoPlugin)
}

/// How the demo draws its levels: as a game with the default quality draws, with shadows of
/// the high tier, light that bounces in probes, ambient occlusion, short shadows where
/// things touch, reflections, a glow around bright parts and temporal smoothing. The sun of
/// the scenes casts shadows, so the renderer has to draw them.
#[must_use]
pub fn render_config() -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        indirect_light: IndirectLight::Probes,
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        contact_shadows: ContactShadows::ScreenSpace(ContactShadowSettings::default()),
        reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
        bloom: Bloom::Glow(BloomSettings::default()),
        smoothing: Smoothing::Temporal,
        ..Default::default()
    }
}

/// The systems of the demo. [`game`] adds it.
pub struct DemoPlugin;

impl Plugin for DemoPlugin {
    fn build(&self, app: &mut App) {
        app.add_startup_system(player::free_cursor_with_escape);
        app.add_system(
            (
                player::set_up_players,
                player::set_up_pickups,
                player::steer_players,
                player::grab_cursor,
                exit::leave_by_exits,
            )
                .chain(),
        );
        app.add_system_in(
            Phase::FixedStep,
            (carry::use_things, carry::carry, puzzle::move_doors)
                .chain()
                .before(sync_removed_bodies),
        );
        app.add_system_in(
            Phase::FixedStep,
            puzzle::press_plates.after(sync_velocities_from_rapier),
        );
    }

    fn name(&self) -> &'static str {
        "DemoPlugin"
    }
}
