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
//! | `Update` | The End is entered and its credits turned; new players and pickups get what the demo keeps of them; the player reads the actions, turns its view and sets its walk; a fixed view, if there is one, holds the eye in the world and the player still; a player in an exit changes the scene; the Tower restarts after a fall or changes to End after the final switch (leave_tower) |
//! | `FixedStep`, before physics | Lamps light, the player uses a lever or picks up, drops and throws; carrying; doors and platforms move |
//! | `Update`, last | The checkpoints of the run are noted ([`replay::Trace`]) |
//! | `FixedStep`, after physics | The plates find whether something is on them |

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use vibe_engine::assets::project::{project_beside_program, Project};
use vibe_engine::physics::{sync_removed_bodies, sync_velocities_from_rapier};
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentType, FieldKind};

pub mod bindings;
pub mod carry;
pub mod change;
pub mod components;
pub mod credits;
mod exit;
mod loads;
pub mod menus;
pub mod mode;
mod platform;
mod scroll;
pub use platform::{MovingPlatform, PlatformDeparted};
pub mod player;
mod power;
mod puzzle;
pub mod replay;
pub mod title;
pub mod view;

pub use change::{Destination, SceneChanges};
pub use components::{
    Door, LastSwitch, LevelExit, Lever, Pickup, Player, PlayerState, PoweredDoor, PoweredLight,
    PressurePlate,
};
pub use exit::EndRequested;
pub use mode::Mode;
pub use power::{LampLit, LeverUsed};
pub use title::{TitleTravel, TITLE_VIEW};
pub use view::FixedView;

/// The project folder of the demo in this repository, where the crate was built.
pub const PROJECT_FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../project");

/// The folder of the project where `scripts/fetch_demo_content.py` puts the CC0 content that
/// the levels are made of: materials, models and the sky. Git keeps only their identities, the
/// `.vmeta` files.
pub const FETCHED_CONTENT: &str = "Content/Fetched";

/// What a player is told when the project has no fetched content: the levels are then drawn
/// without their materials, models and sky, and the log says why and how to fetch it.
/// `None` when the content is there, and for a build, which reads it from its pack.
#[must_use]
pub fn missing_content(project: &Project) -> Option<String> {
    let folder = project.root().join(FETCHED_CONTENT);
    if project.packs().is_some() || has_content(&folder) {
        return None;
    }
    Some(format!(
        "The content of the demo is not in {}: the levels are drawn without their materials, \
         models and sky. Fetch it with `python3 scripts/fetch_demo_content.py`.",
        folder.display()
    ))
}

/// Whether a folder has a file that is not the metadata of another.
fn has_content(folder: &Path) -> bool {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).any(|path| {
        let is_metadata = path.extension().is_some_and(|ending| ending == "vmeta");
        !is_metadata && (path.is_file() || has_content(&path))
    })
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
/// bindings of the project (`Config/Bindings.json`) over the defaults. It draws with the
/// render settings of the project (`Config/Rendering.json`, ADR-0045), which the editor's
/// viewport draws with too. It warns in the log when the fetched content is missing
/// ([`missing_content`]), and holds the view that `VIBE_DEMO_VIEW` names ([`FixedView`]).
#[must_use]
pub fn game(project: Project) -> Game {
    if let Some(missing) = missing_content(&project) {
        log::warn!("{missing}");
    }
    let actions = bindings::bindings_of(&project);
    let game = match FixedView::from_environment() {
        Some(view) => Game::new().resource(view),
        None => Game::new(),
    };
    let changes = SceneChanges::starting_in(change::direct_start());
    game.project(project)
        .window_theme(WindowTheme::Dark)
        .resource(actions)
        .resource(changes)
        .register_component::<Player>("Player")
        .register_component::<Pickup>("Pickup")
        .register_component::<PressurePlate>("PressurePlate")
        .register_component::<Door>("Door")
        .register_component::<LevelExit>("LevelExit")
        .register_component::<Lever>("Lever")
        .register_component::<PoweredDoor>("PoweredDoor")
        .register_component::<PoweredLight>("PoweredLight")
        .describe_component(ComponentType::of::<Lever>("Lever"))
        .describe_component(
            ComponentType::new("LevelExit", serde_json::json!({ "scene": "" }))
                .field("scene", FieldKind::asset(&["vscene"])),
        )
        .describe_component(powered("PoweredDoor"))
        .describe_component(lamp_type())
        .register_component::<LastSwitch>("LastSwitch")
        .describe_component(ComponentType::of::<LastSwitch>("LastSwitch"))
        .register_component::<credits::Credits>("Credits")
        .describe_component(ComponentType::of::<credits::Credits>("Credits"))
        .register_component::<MovingPlatform>("MovingPlatform")
        .describe_component(
            ComponentType::of::<MovingPlatform>("MovingPlatform").field("stops", FieldKind::Entity),
        )
        .plugin(DemoPlugin)
}

/// The game on a project, started directly in `level` instead of the start scene of the
/// project: the level that Restart level enters again. Tests start levels so; a player does
/// with `VIBE_START_SCENE` ([`change::direct_start`]).
#[must_use]
pub fn game_at(project: Project, level: Destination) -> Game {
    let game = game(project).resource(SceneChanges::starting_in(Some(level.clone())));
    match level.source {
        SceneSource::File(path) => game.scene(path),
        SceneSource::Document(document) => game.scene_document(document),
        SceneSource::Embedded(json) => game.scene_embedded(json),
    }
}

/// The editor starts with an empty entity field until the author picks a lever.
fn powered(name: &str) -> ComponentType {
    let mut kind = ComponentType::new(name, Default::default()).field("lever", FieldKind::Entity);
    kind.default["lever"] = Default::default();
    kind
}

fn lamp_type() -> ComponentType {
    let mut lamp = powered("PoweredLight");
    lamp.default["delay"] = 0.25.into();
    lamp.field("delay", FieldKind::Number).unit("delay", "s")
}

/// The startup systems of the demo: the cursor, the menus, and the first mode with the title
/// made from the start scene.
fn add_startup_systems(app: &mut App) {
    app.add_startup_system(player::free_cursor_with_escape);
    app.add_startup_system(menus::spawn_menus);
    // The start scene is in the world before the startup systems run.
    app.add_startup_system(
        (
            mode::start_in_scene,
            mode::hold_still,
            title::leave_out_gameplay,
            title::keep_title_view,
        )
            .chain(),
    );
}

/// The systems of the demo in the fixed steps: the lamps, carrying, doors, platforms and
/// plates.
fn add_fixed_step_systems(app: &mut App) {
    app.add_system_in(
        Phase::FixedStep,
        (
            power::light_lamps,
            carry::use_things,
            carry::carry,
            puzzle::move_doors,
            platform::travel,
        )
            .chain()
            .before(sync_removed_bodies),
    );
    app.add_system_in(
        Phase::FixedStep,
        puzzle::press_plates.after(sync_velocities_from_rapier),
    );
}

/// The systems of the demo. [`game`] adds it.
pub struct DemoPlugin;

/// The resources of the demo; a game may give its own credits, trace and changes first.
fn insert_resources(app: &mut App) {
    app.insert_resource(Mode::default());
    app.insert_resource(loads::DeclaredLoad::default());
    app.insert_resource(scroll::ScrollGuard::default());
    if !app.world().contains_resource::<credits::CreditPages>() {
        app.insert_resource(credits::CreditPages::default());
    }
    if !app.world().contains_resource::<replay::Trace>() {
        app.insert_resource(replay::Trace::default());
    }
    if !app.world().contains_resource::<SceneChanges>() {
        app.insert_resource(SceneChanges::default());
    }
}

impl Plugin for DemoPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<LeverUsed>();
        app.add_event::<LampLit>();
        app.add_startup_system(power::start_dark);
        // Game loads the requested scene immediately before MenuControls.
        app.add_system_in(Phase::Input, power::start_dark.in_group(MenuControls));
        app.add_system_in(Phase::Input, scroll::read_scrolls.in_group(MenuControls));

        app.add_event::<PlatformDeparted>();
        app.add_event::<EndRequested>();
        insert_resources(app);
        add_startup_systems(app);
        app.add_system(
            (
                change::follow_changes,
                credits::enter_ending,
                menus::act_on_buttons,
                credits::turn_pages,
                menus::open_pause,
                player::set_up_players,
                player::set_up_pickups,
                player::steer_players,
                view::hold_fixed_view,
                player::grab_cursor,
                exit::leave_by_exits,
                exit::leave_tower,
                menus::show_menus,
                mode::hold_still,
                title::leave_out_gameplay,
                title::keep_title_view,
                title::travel_title_views,
                loads::declare_loads,
            )
                .chain(),
        );
        app.add_system(
            (
                replay::trace_levels,
                replay::trace_scenes,
                replay::trace_pages,
            )
                .chain()
                .after(loads::declare_loads),
        );
        add_fixed_step_systems(app);
    }

    fn name(&self) -> &'static str {
        "DemoPlugin"
    }
}
