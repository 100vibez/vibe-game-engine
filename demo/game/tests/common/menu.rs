//! Helpers for the menus of the demo (REQ-DEMO-004) and the changes of scene that they ask
//! for (REQ-DEMO-005): a screen for the mouse, the menu events heard, and the buttons.

use vibe_demo::menus::ShownIn;
use vibe_demo::{Mode, TitleTravel};
use vibe_engine::core::{EndRequest, MouseButton, WindowReport};
use vibe_engine::ecs::{Entity, EventReader, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;
use vibe_engine::ui::{MenuLayout, MenuTexts, ScreenArea};

use super::{Act, Run};

pub const SIZE: ScreenSize = ScreenSize {
    width: 1280,
    height: 720,
};

/// The menu events of the run, as the sound of #910 will hear them.
#[derive(Default)]
pub struct Heard {
    pub moved: usize,
    pub pressed: Vec<String>,
}
vibe_engine::resource!(Heard);

pub fn hear(
    mut moved: EventReader<MenuFocusMoved>,
    mut pressed: EventReader<MenuPressed>,
    mut heard: ResMut<Heard>,
) {
    heard.moved += moved.read().count();
    heard
        .pressed
        .extend(pressed.read().map(|press| press.button.clone()));
}

/// A run with a screen for the mouse, that hears the menu events.
pub fn with_screen(mut run: Run) -> Run {
    run.app.insert_resource(SIZE);
    run.app.insert_resource(Heard::default());
    run.app.add_system(hear);
    // The first report of the pointer has no motion before it, so it cannot hover.
    run.frame(&[WindowReport::PointerMoved { x: 1.0, y: 1.0 }]);
    run
}

/// What is shown: `title` while the camera of the title is there, or else the name of the
/// scene of the level.
pub fn shows(run: &mut Run) -> String {
    let world = run.app.world_mut();
    if world.query::<&TitleTravel>().iter(world).next().is_some() {
        return "title".to_owned();
    }
    run.scene()
}

pub fn mode(run: &Run) -> Mode {
    *run.app.world().resource::<Mode>()
}

pub fn ended(run: &Run) -> bool {
    run.app.world().resource::<EndRequest>().is_asked()
}

pub fn heard(run: &Run) -> (usize, Vec<String>) {
    let heard = run.app.world().resource::<Heard>();
    (heard.moved, heard.pressed.clone())
}

/// The menu shown in a mode, and its state.
pub fn menu_of(run: &mut Run, shown: Mode) -> (Entity, Menu, MenuState) {
    let world = run.app.world_mut();
    let mut menus = world.query::<(Entity, &ShownIn, &Menu, &MenuState)>();
    let found = menus
        .iter(world)
        .find(|(_, at, menu, _)| at.0 == shown && menu.buttons().next().is_some());
    let (entity, _, menu, state) = found.expect("the menu of the mode");
    (entity, menu.clone(), *state)
}

/// The name of the focused button of the menu of a mode.
pub fn focused(run: &mut Run, shown: Mode) -> String {
    let (_, menu, state) = menu_of(run, shown);
    let item = state.focused().expect("a focused button");
    menu.items[item].button_name().expect("a button").to_owned()
}

pub fn key(run: &mut Run, key: KeyCode) {
    run.play(&[Act::Tap(key)]);
}

pub fn shift_tab(run: &mut Run) {
    let shift = WindowReport::Key {
        key: KeyCode::ShiftLeft,
        pressed: true,
    };
    run.frame(&[shift]);
    run.play(&[Act::Tap(KeyCode::Tab)]);
    let up = WindowReport::Key {
        key: KeyCode::ShiftLeft,
        pressed: false,
    };
    run.frame(&[up]);
}

/// The cursor over the middle of a button of the menu of a mode.
pub fn over(run: &mut Run, shown: Mode, button: &str) -> WindowReport {
    let (_, menu, _) = menu_of(run, shown);
    let area = ScreenArea {
        size: [SIZE.width, SIZE.height],
        scale: 1.0,
    };
    let item = menu.button_index(button).expect("the button");
    let mut texts = run.app.world_mut().resource_mut::<MenuTexts>();
    let rect = MenuLayout::of(&menu, area, &mut texts).items[item];
    WindowReport::PointerMoved {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    }
}

pub fn button(button: MouseButton, pressed: bool) -> WindowReport {
    WindowReport::MouseButton { button, pressed }
}

/// Moves the cursor onto a button of the menu of a mode and clicks it.
pub fn click(run: &mut Run, shown: Mode, name: &str) {
    let at = over(run, shown, name);
    run.frame(&[at]);
    run.frame(&[button(MouseButton::Left, true)]);
    run.frame(&[button(MouseButton::Left, false)]);
}

/// Runs frames until no change of scene is pending. The scene is read on a thread, so the
/// frames wait for it.
pub fn settle(run: &mut Run) {
    let start = std::time::Instant::now();
    while mode(run) == Mode::Loading {
        assert!(
            start.elapsed().as_secs() < 10,
            "the change is still loading"
        );
        run.frames(1);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    run.frames(1);
}
