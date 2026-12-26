//! Helpers for the End (REQ-DEMO-017): the run at the summit of the Tower, and the menu of
//! the End, which is a menu of its scene and not one of the menus of the modes.

use vibe_demo::credits::Credits;
use vibe_demo::{game_at, project_folder, Destination};
use vibe_engine::assets::project::Project;
use vibe_engine::core::{Clock, FixedTime, MouseButton, WindowReport};
use vibe_engine::ecs::{Entity, With, Without};
use vibe_engine::prelude::*;
use vibe_engine::ui::{MenuLayout, MenuTexts, ScreenArea};

use super::menu::{button, SIZE};
use super::{Act, Run};

/// Where a player stands on the floor.
const STANDING: f32 = 0.92;

/// The demo in the Tower, with the player on the summit in front of the last switch, after
/// its first frames.
#[must_use]
pub fn at_the_summit() -> Run {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let mut scene = super::tower();
    let player = scene.entities.iter_mut().find(|e| e.name == "Player");
    let player = player.expect("the Tower has a player");
    player.transform.position = Vec3::new(0., 14.48 + STANDING, -17.);
    let level = Destination {
        name: scene.name.clone(),
        source: SceneSource::Document(scene),
        title: false,
    };
    let mut app = game_at(project, level).into_app();
    let step = app.world().resource::<FixedTime>().step();
    app.insert_resource(Clock::with_frames_of(step));
    let mut run = Run { app, loads: true };
    run.frames(10);
    run
}

/// Uses the last switch, as the player does, and waits for the End when the run waits for
/// loads.
pub fn use_the_switch(run: &mut Run) {
    run.act(Act::Tap(KeyCode::E));
}

/// The menu of the End and its state, if the End is handed over.
pub fn the_end(run: &mut Run) -> Option<(Entity, Menu, MenuState)> {
    let world = run.app.world_mut();
    let mut menus = world
        .query_filtered::<(Entity, &Menu, Option<&MenuState>), (With<Credits>, Without<Staged>)>();
    let found = menus.iter(world).next();
    found.map(|(entity, menu, state)| (entity, menu.clone(), state.copied().unwrap_or_default()))
}

/// The menu of the End and its state.
pub fn end_menu(run: &mut Run) -> (Entity, Menu, MenuState) {
    the_end(run).expect("the End is shown")
}

/// The page of the credits that the End shows.
pub fn shown_page(run: &mut Run) -> String {
    let (_, menu, _) = end_menu(run);
    vibe_demo::credits::shown(&menu)
        .expect("the End has a label for the credits")
        .to_owned()
}

/// The name of the focused button of the End.
pub fn end_focused(run: &mut Run) -> String {
    let (_, menu, state) = end_menu(run);
    let item = state.focused().expect("a focused button");
    menu.items[item].button_name().expect("a button").to_owned()
}

/// The cursor over the middle of a button of the End.
pub fn over_end(run: &mut Run, name: &str) -> WindowReport {
    let (_, menu, _) = end_menu(run);
    let area = ScreenArea {
        size: [SIZE.width, SIZE.height],
        scale: 1.0,
    };
    let item = menu.button_index(name).expect("the button");
    let mut texts = run.app.world_mut().resource_mut::<MenuTexts>();
    let rect = MenuLayout::of(&menu, area, &mut texts).items[item];
    WindowReport::PointerMoved {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    }
}

/// Moves the cursor onto a button of the End and clicks it.
pub fn click_end(run: &mut Run, name: &str) {
    let at = over_end(run, name);
    run.frame(&[at]);
    run.frame(&[button(MouseButton::Left, true)]);
    run.frame(&[button(MouseButton::Left, false)]);
}
