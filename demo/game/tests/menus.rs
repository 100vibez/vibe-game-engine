//! The title and pause menus of the demo, by keyboard alone and by mouse alone, the cursor
//! around them, and a pause that holds the level still (REQ-DEMO-004).

mod common;

use common::{Act, Run};
use vibe_demo::menus::{ShownIn, MAIN_MENU, QUIT, RESTART, RESUME, START};
use vibe_demo::Mode;
use vibe_engine::core::{EndRequest, MouseButton, WindowReport};
use vibe_engine::ecs::{Entity, EventReader, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;
use vibe_engine::ui::{MenuLayout, ScreenArea};

const SIZE: ScreenSize = ScreenSize {
    width: 1280,
    height: 720,
};

/// The menu events of the run, as the sound of #910 will hear them.
#[derive(Default)]
struct Heard {
    moved: usize,
    pressed: Vec<String>,
}
vibe_engine::resource!(Heard);

fn hear(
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
fn with_screen(mut run: Run) -> Run {
    run.app.insert_resource(SIZE);
    run.app.insert_resource(Heard::default());
    run.app.add_system(hear);
    // The first report of the pointer has no motion before it, so it cannot hover.
    run.frame(&[WindowReport::PointerMoved { x: 1.0, y: 1.0 }]);
    run
}

fn mode(run: &Run) -> Mode {
    *run.app.world().resource::<Mode>()
}

fn ended(run: &Run) -> bool {
    run.app.world().resource::<EndRequest>().is_asked()
}

fn heard(run: &Run) -> (usize, Vec<String>) {
    let heard = run.app.world().resource::<Heard>();
    (heard.moved, heard.pressed.clone())
}

/// The menu shown in a mode, and its state.
fn menu_of(run: &mut Run, shown: Mode) -> (Entity, Menu, MenuState) {
    let world = run.app.world_mut();
    let mut menus = world.query::<(Entity, &ShownIn, &Menu, &MenuState)>();
    let found = menus
        .iter(world)
        .find(|(_, at, menu, _)| at.0 == shown && menu.buttons().next().is_some());
    let (entity, _, menu, state) = found.expect("the menu of the mode");
    (entity, menu.clone(), *state)
}

/// The name of the focused button of the menu of a mode.
fn focused(run: &mut Run, shown: Mode) -> String {
    let (_, menu, state) = menu_of(run, shown);
    let item = state.focused().expect("a focused button");
    menu.items[item].button_name().expect("a button").to_owned()
}

fn key(run: &mut Run, key: KeyCode) {
    run.play(&[Act::Tap(key)]);
}

fn shift_tab(run: &mut Run) {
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
fn over(run: &mut Run, shown: Mode, button: &str) -> WindowReport {
    let (_, menu, _) = menu_of(run, shown);
    let area = ScreenArea {
        size: [SIZE.width, SIZE.height],
        scale: 1.0,
    };
    let item = menu.button_index(button).expect("the button");
    let rect = MenuLayout::of(&menu, area).items[item];
    WindowReport::PointerMoved {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    }
}

fn button(button: MouseButton, pressed: bool) -> WindowReport {
    WindowReport::MouseButton { button, pressed }
}

/// Moves the cursor onto a button of the menu of a mode and clicks it.
fn click(run: &mut Run, shown: Mode, name: &str) {
    let at = over(run, shown, name);
    run.frame(&[at]);
    run.frame(&[button(MouseButton::Left, true)]);
    run.frame(&[button(MouseButton::Left, false)]);
}

/// Runs frames until no change of scene is pending. The scene is read on a thread, so the
/// frames wait for it.
fn settle(run: &mut Run) {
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

/// REQ-DEMO-004, criteria 1 to 3, by keyboard alone: focus, wrapping, one action a press,
/// Escape on each menu, and every button.
/// On the title: Start has the focus, Escape does nothing, the arrows and Tab wrap.
fn title_by_keyboard(run: &mut Run) {
    assert_eq!(mode(run), Mode::Title);
    assert_eq!(focused(run, Mode::Title), START);
    key(run, KeyCode::Escape);
    assert_eq!(mode(run), Mode::Title, "Escape on the title does nothing");
    key(run, KeyCode::ArrowDown);
    assert_eq!(focused(run, Mode::Title), QUIT);
    key(run, KeyCode::ArrowDown);
    assert_eq!(focused(run, Mode::Title), START, "Down wraps");
    key(run, KeyCode::ArrowUp);
    assert_eq!(focused(run, Mode::Title), QUIT, "Up wraps");
    key(run, KeyCode::Tab);
    assert_eq!(focused(run, Mode::Title), START);
    shift_tab(run);
    assert_eq!(focused(run, Mode::Title), QUIT);
    key(run, KeyCode::Tab);
    assert_eq!(heard(run), (6, vec![]), "one focus event a move");
}

#[test]
fn req_demo_004_controls_by_keyboard() {
    let mut run = with_screen(Run::title());
    title_by_keyboard(&mut run);
    key(&mut run, KeyCode::Enter);
    settle(&mut run);
    assert_eq!(
        (mode(&run), run.scene()),
        (Mode::Playing, "Courtyard".into())
    );
    assert_eq!(heard(&run).1, [START], "one press");

    key(&mut run, KeyCode::Escape);
    assert_eq!(mode(&run), Mode::Paused);
    assert_eq!(focused(&mut run, Mode::Paused), RESUME);
    key(&mut run, KeyCode::Escape);
    assert_eq!(mode(&run), Mode::Playing, "Escape resumes");

    key(&mut run, KeyCode::Escape);
    key(&mut run, KeyCode::ArrowDown);
    assert_eq!(focused(&mut run, Mode::Paused), RESTART);
    key(&mut run, KeyCode::Space);
    settle(&mut run);
    assert_eq!(
        (mode(&run), run.scene()),
        (Mode::Playing, "Courtyard".into())
    );

    key(&mut run, KeyCode::Escape);
    assert_eq!(
        focused(&mut run, Mode::Paused),
        RESUME,
        "Resume has the focus again"
    );
    key(&mut run, KeyCode::ArrowUp);
    key(&mut run, KeyCode::ArrowUp);
    assert_eq!(focused(&mut run, Mode::Paused), MAIN_MENU);
    key(&mut run, KeyCode::Enter);
    settle(&mut run);
    assert_eq!((mode(&run), run.scene()), (Mode::Title, "Menu".into()));
    assert!(!ended(&run));

    key(&mut run, KeyCode::ArrowDown);
    key(&mut run, KeyCode::Enter);
    assert!(ended(&run), "Quit on the title ends the game");
    let pressed = heard(&run).1;
    assert_eq!(pressed, [START, RESUME, RESTART, MAIN_MENU, QUIT]);
}

/// Quit from the pause menu by keyboard ends the game.
#[test]
fn req_demo_004_quit_from_pause_by_keyboard() {
    let mut run = with_screen(Run::start());
    key(&mut run, KeyCode::Escape);
    key(&mut run, KeyCode::ArrowUp);
    assert_eq!(focused(&mut run, Mode::Paused), QUIT);
    key(&mut run, KeyCode::Enter);
    assert!(ended(&run));
}

/// REQ-DEMO-004, criteria 2 and 3, by mouse alone: hover, one click one action, a cancelled
/// click, the middle button opening the pause, both Quit paths.
#[test]
fn req_demo_004_controls_by_mouse() {
    let mut run = with_screen(Run::title());
    let at = over(&mut run, Mode::Title, QUIT);
    run.frame(&[at]);
    assert_eq!(focused(&mut run, Mode::Title), QUIT, "hover focuses");
    run.frame(&[button(MouseButton::Left, true)]);
    let away = over(&mut run, Mode::Title, START);
    run.frame(&[WindowReport::PointerMoved { x: 2.0, y: 2.0 }]);
    run.frame(&[button(MouseButton::Left, false)]);
    assert!(!ended(&run), "a release elsewhere cancels");
    run.frame(&[away]);

    click(&mut run, Mode::Title, START);
    settle(&mut run);
    assert_eq!(mode(&run), Mode::Playing);

    run.frame(&[button(MouseButton::Middle, true)]);
    run.frame(&[button(MouseButton::Middle, false)]);
    assert_eq!(mode(&run), Mode::Paused, "the middle button pauses");
    click(&mut run, Mode::Paused, RESUME);
    assert_eq!(mode(&run), Mode::Playing);

    run.frame(&[WindowReport::Scrolled { x: 0.0, y: -1.0 }]);
    assert_eq!(mode(&run), Mode::Paused, "scrolling down pauses");
    click(&mut run, Mode::Paused, MAIN_MENU);
    settle(&mut run);
    assert_eq!(mode(&run), Mode::Title);
    click(&mut run, Mode::Title, QUIT);
    assert!(ended(&run));
    assert_eq!(heard(&run).1, [START, RESUME, MAIN_MENU, QUIT]);
}

/// Quit from the pause menu by mouse ends the game.
#[test]
fn req_demo_004_quit_from_pause_by_mouse() {
    let mut run = with_screen(Run::start());
    run.frame(&[button(MouseButton::Middle, true)]);
    click(&mut run, Mode::Paused, QUIT);
    assert!(ended(&run));
}

fn grabbed(run: &Run) -> bool {
    run.app.world().resource::<CursorGrab>().is_grabbed()
}

fn grab(run: &mut Run) {
    run.frame(&[button(MouseButton::Left, true)]);
    run.frame(&[button(MouseButton::Left, false)]);
    assert!(grabbed(run), "a click in play grabs the cursor");
}

/// REQ-DEMO-004, criterion 4: menus free the cursor; Resume grabs it again only when the
/// grab was suspended, not after Escape or the loss of the focus; the focus alone never
/// grabs it.
#[test]
fn req_demo_004_cursor_around_the_menus() {
    let mut run = with_screen(Run::start());
    grab(&mut run);
    run.frame(&[button(MouseButton::Middle, true)]);
    run.frame(&[button(MouseButton::Middle, false)]);
    assert!(!grabbed(&run), "the pause menu frees the cursor");
    key(&mut run, KeyCode::Enter);
    assert_eq!(mode(&run), Mode::Playing);
    run.frames(1);
    assert!(grabbed(&run), "Resume restores a suspended grab");

    key(&mut run, KeyCode::Escape);
    key(&mut run, KeyCode::Enter);
    run.frames(1);
    assert!(!grabbed(&run), "Escape released the grab");

    grab(&mut run);
    run.frame(&[button(MouseButton::Middle, true)]);
    run.frame(&[WindowReport::Focused(false)]);
    run.frame(&[WindowReport::Focused(true)]);
    key(&mut run, KeyCode::Enter);
    run.frames(2);
    assert!(!grabbed(&run), "the loss of the focus released the grab");
}

/// A click held on a button when the window loses the focus is not a press.
#[test]
fn req_demo_004_focus_loss_is_not_a_click() {
    let mut run = with_screen(Run::start());
    run.frame(&[button(MouseButton::Middle, true)]);
    let at = over(&mut run, Mode::Paused, QUIT);
    run.frame(&[at]);
    run.frame(&[button(MouseButton::Left, true)]);
    run.frame(&[WindowReport::Focused(false)]);
    run.frames(2);
    assert!(!ended(&run));
    assert_eq!(mode(&run), Mode::Paused);
}

/// REQ-DEMO-004, criterion 4: the key that resumes does not reach the level: Space on Resume
/// does not jump in the first step of play.
#[test]
fn req_demo_004_no_menu_input_leaks_into_play() {
    let mut run = with_screen(Run::start());
    run.frames(30);
    let ground = run.position("Player").y;
    key(&mut run, KeyCode::Escape);
    let space = WindowReport::Key {
        key: KeyCode::Space,
        pressed: true,
    };
    run.frame(&[space]);
    assert_eq!(mode(&run), Mode::Playing);
    run.frames(10);
    assert!((run.position("Player").y - ground).abs() < 1e-3, "no jump");
}

/// What a pause must keep: the poses and velocity of the box, the player, the gate, the
/// plate and the held object.
#[derive(Debug, Clone, PartialEq)]
struct Kept {
    player: Vec3,
    look: (f32, f32),
    box_at: Vec3,
    box_speed: Vec3,
    gate: f32,
    pressed: bool,
    carried: bool,
}

fn kept(run: &mut Run) -> Kept {
    let state = run.player();
    let box_entity = run.entity("Box");
    let speed = run.app.world().get::<Velocity>(box_entity).cloned();
    Kept {
        player: run.position("Player"),
        look: (state.yaw, state.pitch),
        box_at: run.position("Box"),
        box_speed: speed.map_or(Vec3::ZERO, |speed| speed.linear),
        gate: run.gate_open(),
        pressed: run.plate_pressed(),
        carried: run.carries_the_box(),
    }
}

/// Input of play while the pause menu is shown, 120 frames: walking, turning, using and
/// throwing. Space and Enter are not among them: they press the focused button.
fn play_under_the_menu(run: &mut Run) {
    run.play(&[Act::Hold(KeyCode::W, 56)]);
    for _ in 0..60 {
        run.play(&[Act::Mouse(40.0, 10.0)]);
    }
    run.play(&[Act::Tap(KeyCode::E)]);
    run.frame(&[button(MouseButton::Right, true)]);
    run.frame(&[button(MouseButton::Right, false)]);
}

/// The Courtyard with the box falling onto the plate, so the gate is about to open.
fn falling_box() -> Run {
    let mut run = with_screen(Run::start());
    let plate = run.position("Plate");
    run.put("Box", plate + Vec3::new(0.0, 2.0, 0.0));
    run
}

/// Pauses, plays under the menu, and checks that nothing of the level moved; then resumes.
fn pause_and_resume(run: &mut Run) {
    key(run, KeyCode::Escape);
    assert_eq!(mode(run), Mode::Paused);
    let before = kept(run);
    play_under_the_menu(run);
    assert_eq!(kept(run), before, "the level is still under the pause menu");
    key(run, KeyCode::Escape);
    assert_eq!(mode(run), Mode::Playing);
}

/// REQ-DEMO-004, criteria 2, 4 and 5: a pause with a falling box and then with the gate
/// moving keeps everything still under 120 frames of input, and the run goes on after it
/// as a run that never paused; Restart level then resets the level.
#[test]
fn req_demo_004_pause() {
    let mut paused = falling_box();
    let mut control = falling_box();
    // The box falls: pause it in the air.
    paused.frames(15);
    control.frames(15);
    assert!(
        kept(&mut paused).box_speed.length() > 0.5,
        "the box is falling"
    );
    pause_and_resume(&mut paused);
    // The frames of the key that resumed are played: the control plays them too.
    control.frames(2);
    // The box is on the plate and the gate opens: pause it half open.
    paused.frames(45);
    control.frames(45);
    let door = kept(&mut paused).gate;
    assert!(door > 0.05 && door < 0.95, "the gate is moving: {door}");
    pause_and_resume(&mut paused);
    control.frames(2);
    for step in 0..30 {
        paused.frames(1);
        control.frames(1);
        let (a, b) = (kept(&mut paused), kept(&mut control));
        assert!(
            a.box_at.distance(b.box_at) < 1e-4,
            "step {step}: {a:?} {b:?}"
        );
        assert!((a.gate - b.gate).abs() < 1e-4, "step {step}: {a:?} {b:?}");
        assert!(
            a.player.distance(b.player) < 1e-4,
            "step {step}: {a:?} {b:?}"
        );
        assert_eq!(a.pressed, b.pressed);
    }

    key(&mut paused, KeyCode::Escape);
    key(&mut paused, KeyCode::ArrowDown);
    key(&mut paused, KeyCode::Enter);
    settle(&mut paused);
    let mut fresh_run = with_screen(Run::start());
    let fresh = kept(&mut fresh_run);
    assert_eq!(mode(&paused), Mode::Playing);
    let restarted = kept(&mut paused);
    assert!(
        restarted.box_at.distance(fresh.box_at) < 0.05,
        "{restarted:?} {fresh:?}"
    );
    assert_eq!((restarted.gate, restarted.pressed), (0.0, false));
}
