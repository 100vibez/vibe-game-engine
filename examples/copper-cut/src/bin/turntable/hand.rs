//! What the hand does to the view and to what is shown, and the window that it does it in.

use copper_cut::scenery::Kits;
use vibe_engine::core::{ScrollUnit, WindowHandle, WindowReport};
use vibe_engine::ecs::{EventReader, ResMut, World};
use vibe_engine::prelude::*;

use super::eyes::{HOME, VIEWS};
use super::orbit::Orbit;
use super::solid::Solid;
use super::stage::{half_of_the_row, Body, Shown, Stage};

/// The keys, as the program writes them when it starts.
pub const KEYS: &str = "\
  drag with the left button     turn round the car
  wheel                         nearer to what is under the pointer, or farther
  drag with the right button    move the picture (or Shift and the left button, or the arrows)
  1 whole car   2 side   3 tail   4 front wheel   5 door joint   6 tail lamp
  T held   turn the sun round the car, with Shift the other way
  L        the light of the island, or long bright bars that show bumps in the body
  K        copper paint, or plain bright metal without any picture on it
  O        lamps on or off
  N        the next car, when more files than one are given, with Shift the one before
  B        all of them beside each other, and back";

/// How many degrees the sun goes round the car in a second.
const SUN_TURNS: f32 = 40.0;
/// The distance is multiplied by this for each line of the wheel away from the hand.
const NEARER: f32 = 0.87;
/// So many pixels of a touchpad are a line of a wheel.
const LINE: f32 = 40.0;
/// How fast an arrow moves the picture, as a part of its height in a second.
const ARROW: f32 = 0.5;
/// So many of the views have the whole car in them.
const WHOLE: usize = 3;
/// The keys of the views, in their order.
const DIGITS: [KeyCode; 6] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
];

/// What the hand does to the view in a frame.
#[derive(Debug, Clone, Copy, Default)]
struct Moves {
    /// A drag that turns, and one that moves the picture, in pixels.
    turn: Vec2,
    shift: Vec2,
    /// Lines of the wheel, away from the hand.
    wheel: f32,
    /// The ray under the pointer.
    under: Option<(Vec3, Vec3)>,
    /// The height of the picture in pixels, and how many times as wide it is.
    height: f32,
    aspect: f32,
}

/// Where the hand has the view, and where the picture is on its way there.
#[derive(Debug, Clone, Copy)]
struct Views {
    want: Orbit,
    now: Orbit,
    /// Where the hand had the one car, before all of them stood beside each other.
    alone: Orbit,
}

impl Views {
    const START: Self = Self {
        want: VIEWS[0].1,
        now: VIEWS[0].1,
        alone: VIEWS[0].1,
    };

    /// One frame of `seconds`.
    fn go(&mut self, moves: &Moves, solid: &Solid, seconds: f32) {
        let before = self.want;
        self.want.turn(moves.turn, moves.height);
        self.want.shift(moves.shift, moves.height);
        if moves.wheel != 0.0 {
            let at = moves.under.and_then(|(from, along)| {
                let far = solid.hit(from, along)?;
                Some(from + along * far)
            });
            self.want.zoom(NEARER.powf(moves.wheel), at, HOME);
        }
        if self.want != before {
            self.want.keep(solid);
        }
        self.now = self.now.eased(&self.want, seconds);
    }

    /// Goes to where a row of cars is in the picture, seen from the same side, or back from
    /// there to the view that one car had before.
    fn beside(&mut self, row: Option<f32>, aspect: f32, solid: &Solid) {
        let view = match row {
            Some(row) => {
                self.alone = self.want;
                let aim = HOME;
                Orbit { aim, ..self.want }.with_room_for(row, aspect)
            }
            None => self.alone,
        };
        self.to(view, solid);
    }

    /// Goes to a view of a key.
    fn to(&mut self, view: Orbit, solid: &Solid) {
        self.want = view.nearest_to(&self.now);
        self.want.keep(solid);
    }
}

/// What is shown after the keys that were pressed in a frame.
fn pressed(mut shown: Shown, keyboard: &Keyboard, cars: usize, seconds: f32) -> Shown {
    if keyboard.just_pressed(KeyCode::L) {
        shown = shown.in_the_other_light();
    }
    shown.plain ^= keyboard.just_pressed(KeyCode::K);
    shown.lamps ^= keyboard.just_pressed(KeyCode::O);
    if keyboard.just_pressed(KeyCode::N) {
        let step = if has_shift(keyboard) { cars - 1 } else { 1 };
        shown.car = (shown.car + step) % cars;
        shown.beside = false;
    }
    shown.beside ^= cars > 1 && keyboard.just_pressed(KeyCode::B);
    if keyboard.pressed(KeyCode::T) {
        let way = if has_shift(keyboard) { -1.0 } else { 1.0 };
        shown.turned = (shown.turned + way * SUN_TURNS * seconds).rem_euclid(360.0);
    }
    shown
}

fn has_shift(keyboard: &Keyboard) -> bool {
    keyboard.pressed(KeyCode::ShiftLeft) || keyboard.pressed(KeyCode::ShiftRight)
}

/// The lines that the wheel went in this frame.
#[derive(Debug, Default)]
struct Wheel(f32);
resource!(Wheel);

/// What is on the table. The cars are put there in the first frame.
struct Table {
    waits: Option<(Kits, Vec<Body>)>,
    stage: Option<Stage>,
    shown: Shown,
    views: Views,
    /// What the window says that it shows.
    title: String,
}

/// The table between two frames.
struct Kept(Option<Box<Table>>);
resource!(Kept);

/// Opens the window.
pub fn open(kits: Kits, bodies: Vec<Body>) -> Result<(), String> {
    let table = Table {
        waits: Some((kits, bodies)),
        stage: None,
        shown: Shown::START,
        views: Views::START,
        title: String::new(),
    };
    Game::new()
        .title("Turntable")
        .window_size(1600, 900)
        .scene_document(Stage::scene()?)
        .render_pipeline_config(Stage::config())
        .plugin(Turntable)
        .resource(Kept(Some(Box::new(table))))
        .run();
    Ok(())
}

/// The systems of the window.
struct Turntable;

impl Plugin for Turntable {
    fn build(&self, app: &mut App) {
        app.insert_resource(Wheel::default());
        app.add_system(read_wheel);
        app.add_system(go.after(read_wheel));
    }
}

/// Counts the lines of the wheel. A touchpad says pixels.
fn read_wheel(mut reports: EventReader<WindowReport>, mut wheel: ResMut<Wheel>) {
    wheel.0 = 0.0;
    for report in reports.read() {
        if let WindowReport::Scrolled { y, unit, .. } = *report {
            wheel.0 += match unit {
                ScrollUnit::Lines => y,
                ScrollUnit::Pixels => y / LINE,
            };
        }
    }
}

/// One frame of the turntable.
fn go(world: &mut World) {
    let Some(mut table) = world.resource_mut::<Kept>().0.take() else {
        return;
    };
    if let Some((kits, bodies)) = table.waits.take() {
        match Stage::build(world, &kits, bodies) {
            Ok(stage) => table.stage = Some(stage),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    }
    if let Some(stage) = &mut table.stage {
        let seconds = world.resource::<Time>().delta_secs();
        let moves = moves(world, seconds);
        let keyboard = world.resource::<Keyboard>();
        let digit = DIGITS.iter().position(|key| keyboard.just_pressed(*key));
        let was_beside = table.shown.beside;
        table.shown = pressed(table.shown, keyboard, stage.count(), seconds);
        let title = stage.title(&table.shown);
        if let Some(window) = world.get_resource::<WindowHandle>() {
            if table.title != title {
                println!("{title}");
                window.window().set_title(&title);
                table.title = title;
            }
        }
        stage.show(world, table.shown);
        let row = table.shown.beside.then(|| half_of_the_row(stage.count()));
        if let Some((_, view)) = digit.and_then(|digit| VIEWS.get(digit)) {
            let whole = row.filter(|_| digit < Some(WHOLE));
            let view = whole.map_or(*view, |row| view.with_room_for(row, moves.aspect));
            table.views.to(view, stage.solid());
        } else if was_beside != table.shown.beside {
            table.views.beside(row, moves.aspect, stage.solid());
        }
        table.views.go(&moves, stage.solid(), seconds);
        look_from(world, &table.views.now);
    }
    world.resource_mut::<Kept>().0 = Some(table);
}

/// Reads the mouse and the arrows.
fn moves(world: &World, seconds: f32) -> Moves {
    let view = world.get_resource::<CameraView>();
    let size = view.map_or(Vec2::new(1600.0, 900.0), |view| view.size().max(Vec2::ONE));
    let height = size.y;
    let (mouse, keyboard) = (world.resource::<Mouse>(), world.resource::<Keyboard>());
    let drag = Vec2::from(mouse.delta());
    let left = mouse.pressed(MouseButton::Left);
    let shifts = mouse.pressed(MouseButton::Right)
        || mouse.pressed(MouseButton::Middle)
        || (left && has_shift(keyboard));
    let arrow = |key: KeyCode| f32::from(u8::from(keyboard.pressed(key)));
    // An arrow moves what is looked at its way, and a drag moves the car.
    let arrows = Vec2::new(
        arrow(KeyCode::ArrowLeft) - arrow(KeyCode::ArrowRight),
        arrow(KeyCode::ArrowUp) - arrow(KeyCode::ArrowDown),
    );
    let drags = |does: bool| if does { drag } else { Vec2::ZERO };
    Moves {
        turn: drags(left && !shifts),
        shift: drags(shifts) + arrows * ARROW * height * seconds,
        wheel: world.resource::<Wheel>().0,
        under: view.map(|view| {
            let ray = view.ray(mouse.position());
            (ray.origin, ray.direction)
        }),
        height,
        aspect: size.x / size.y,
    }
}

/// Puts the camera where a view has it.
pub fn look_from(world: &mut World, view: &Orbit) {
    let mut cameras = world.query::<(&mut Transform, &mut Camera)>();
    for (mut place, mut camera) in cameras.iter_mut(world) {
        *place = view.place();
        *camera = view.lens();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car() -> Solid {
        Solid::cuboid(Vec3::new(-1.0, 0.1, -2.0), Vec3::new(1.0, 1.2, 2.4))
    }

    #[test]
    fn the_wheel_goes_from_the_whole_car_to_a_nut_under_the_pointer() {
        let (mut views, car) = (Views::START, car());
        let nut = Vec3::new(1.0, 0.45, 1.35);
        for _ in 0..40 {
            let from = views.now.eye();
            let moves = Moves {
                wheel: 1.0,
                under: Some((from, (nut - from).normalize())),
                height: 900.0,
                ..Moves::default()
            };
            views.go(&moves, &car, 1.0 / 60.0);
        }
        for _ in 0..60 {
            views.go(&Moves::default(), &car, 1.0 / 60.0);
        }
        let far = (views.now.eye() - nut).length();
        assert!(far < 0.35, "{far} m from the nut");
        assert!(views.now.eye().x > 1.0, "and outside of the car");
    }

    #[test]
    fn a_hand_that_does_nothing_leaves_the_view_where_it_is() {
        let (mut views, car) = (Views::START, car());
        for _ in 0..30 {
            views.go(&Moves::default(), &car, 1.0 / 60.0);
        }
        assert_eq!(views.want, VIEWS[0].1);
        assert!((views.now.eye() - VIEWS[0].1.eye()).length() < 1e-4);
    }

    #[test]
    fn the_row_gets_room_and_the_one_car_its_view_again() {
        let near = Orbit::new(Vec3::new(1.0, 0.4, 1.3), 75.0, 4.0, 0.6);
        let (mut views, car) = (Views::START, car());
        views.to(near, &car);
        let before = views.want;
        for aspect in [1.6, 16.0 / 9.0] {
            let row = half_of_the_row(4);
            views.beside(Some(row), aspect, &car);
            let pictures = Orbit::new(HOME, 75.0, 4.0, 1.0).with_room_for(row, aspect);
            assert!(
                (views.want.far - pictures.far).abs() < 1e-3,
                "as the frames"
            );
            assert_eq!(views.want.aim, HOME);
            views.beside(None, aspect, &car);
            assert!((views.want.eye() - before.eye()).length() < 1e-3);
            assert!((views.want.aim - before.aim).length() < 1e-3);
        }
    }

    #[test]
    fn each_key_changes_its_own_thing() {
        let with = |key: KeyCode, shown: Shown, cars: usize| {
            let mut keyboard = Keyboard::new();
            keyboard.process_key_event(key, true);
            pressed(shown, &keyboard, cars, 0.5)
        };
        let start = Shown::START;
        assert!(with(KeyCode::K, start, 1).plain);
        assert!(!with(KeyCode::O, start, 1).lamps);
        assert_eq!(with(KeyCode::T, start, 1).turned, 20.0);
        assert_eq!(with(KeyCode::N, start, 1), start, "there is one car");
        assert_eq!(with(KeyCode::B, start, 1), start, "and nothing beside it");
        let second = with(KeyCode::N, start, 3);
        assert_eq!(second.car, 1);
        let all = with(KeyCode::B, second, 3);
        assert!(all.beside);
        assert_eq!(with(KeyCode::B, all, 3), second, "back to the same car");
        let third = with(KeyCode::N, all, 3);
        assert_eq!((third.car, third.beside), (2, false));
        assert_eq!(with(KeyCode::N, third, 3), start);
    }
}
