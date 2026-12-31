//! A drive that is played from the keys in a file, for a film of it and for a table:
//! `... --bin stills -- <folder> keys view-6 view-2` with `<folder>/keys.json`.
//!
//! The game itself runs, without a window, and the cameras of the views follow its car. What
//! the game writes on the screen is on the film too. `<folder>/keys.csv` has what the keys and
//! the car do in every tenth of a second.

use std::path::Path;

use copper_cut::chase::{Chase, Seen};
use copper_cut::flow::clock;
use copper_cut::flow::dip::Dip;
use copper_cut::keyed::Keyed;
use copper_cut::route::Route;
use copper_cut::scenery::CarPose;
use copper_cut::shown::STEERING_WHEEL;
use copper_cut::views::View;
use vibe_engine::core::Pose;
use vibe_engine::input::InputPlayer;
use vibe_engine::physics::PhysicsWorld;
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;

use super::film::{Frame, FRAME};

/// The car was put somewhere else when it moved farther than this in a frame, in metres.
const JUMP: f32 = 3.0;
/// The table has one line for so many frames.
const TOLD: usize = 6;
/// The keys that the table names.
const NAMED: [(KeyCode, &str); 7] = [
    (KeyCode::W, "W"),
    (KeyCode::S, "S"),
    (KeyCode::A, "A"),
    (KeyCode::D, "D"),
    (KeyCode::R, "R"),
    (KeyCode::Enter, "Enter"),
    (KeyCode::Escape, "Escape"),
];

/// Plays the keys of `folder` and keeps what a picture needs of each frame.
pub fn frames(
    route: &Route,
    views: &[View],
    folder: &Path,
    (width, height): (u32, u32),
) -> Result<Vec<Frame>, String> {
    let mut game = Keyed::at_the_title()?;
    game.app.insert_resource(ScreenSize { width, height });
    let file = folder.join("keys.json");
    game.app
        .world_mut()
        .resource_mut::<InputPlayer>()
        .play_file(&file)
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let mut cameras: Vec<Chase> = views.iter().map(|_| Chase::default()).collect();
    for (camera, &view) in cameras.iter_mut().zip(views) {
        camera.choose(view);
    }
    let (mut frames, mut table) = (Vec::<Frame>::new(), String::from(HEAD));
    while !game.app.world().resource::<InputPlayer>().has_ended() {
        game.frame();
        let before = frames.last().map(|frame| frame.body.position);
        let frame = seen(&mut game, route, &mut cameras, before);
        if frames.len() % TOLD == 0 {
            table += &line(&game, frames.len(), &frame.texts);
        }
        frames.push(frame);
    }
    super::film::keep(&folder.join("keys.csv"), &table)?;
    Ok(frames)
}

/// What the game shows after a frame, with the camera of each view.
fn seen(game: &mut Keyed, route: &Route, cameras: &mut [Chase], before: Option<Vec3>) -> Frame {
    let ((body, velocity), driven) = (game.body(), game.driven());
    let was_put = before.is_some_and(|before| before.distance(body.position) > JUMP);
    let on_the_road = Seen {
        entity: game.car,
        body: Pose::of(&body),
        velocity,
        station: Some(route.course.at(driven.station)),
        seat: None,
    };
    let world = game.app.world();
    let solid = world.resource::<PhysicsWorld>();
    let shots = cameras.iter_mut().map(|camera| {
        if was_put {
            camera.seed();
        }
        camera.shot(&on_the_road, (&route.course, solid), FRAME)
    });
    let shots = shots.collect();
    let world = game.app.world_mut();
    let mut texts = world.query::<&TextOnScreen>();
    let texts = texts.iter(world).filter(|text| !text.text.is_empty());
    Frame {
        station: driven.station,
        body,
        pose: CarPose {
            travel: driven.travel,
            steer: f32::midpoint(driven.steers[0], driven.steers[1]),
            rolled: driven.rolled,
            steering_wheel: driven.steer * STEERING_WHEEL,
            rpm: driven.rpm,
        },
        shots,
        texts: texts.cloned().collect(),
        dark: game.app.world().resource::<Dip>().stops(),
    }
}

/// The names of the columns of the table.
const HEAD: &str = "seconds,station,right_m,kmh,gear,keys,steering,throttle,brake,\
                    wheels_in_the_air,stage,clock,on_the_screen\n";

/// A line of the table: what the keys and the car do, and what a person reads meanwhile.
fn line(game: &Keyed, frame: usize, texts: &[TextOnScreen]) -> String {
    let texts: Vec<&str> = texts.iter().map(|text| text.text.as_str()).collect();
    let (driven, flow, controls) = (game.driven(), game.flow(), game.keys().controls);
    let keyboard = game.app.world().resource::<Keyboard>();
    let down = NAMED.iter().filter(|(key, _)| keyboard.pressed(*key));
    let down: Vec<&str> = down.map(|(_, name)| *name).collect();
    format!(
        "{:.2},{:.2},{:.2},{:.1},{},{},{:.3},{:.2},{:.2},{},{:?},{},{}\n",
        frame as f32 * FRAME,
        driven.station,
        driven.right,
        driven.speed * 3.6,
        driven.gear.shown(),
        down.join(" "),
        controls.steer,
        driven.throttle,
        driven.brake,
        driven.loads.iter().filter(|load| **load <= 0.0).count(),
        flow.stage,
        clock(flow.time, 2),
        texts.join(" / "),
    )
}
