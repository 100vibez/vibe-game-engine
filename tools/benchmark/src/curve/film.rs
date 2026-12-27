//! Makes the changes one after the other, each once the light rests, and films what follows.

use image::Rgba32FImage;
use vibe_engine::core::Name;
use vibe_engine::ecs::{Entity, World};
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{AmbientLight, DirectionalLight, PointLight};

use super::numbers::{Curve, Parts};
use super::scenes::{Place, DOOR, LAMP};
use super::traced::State;

/// The side of a part of the picture, in pixels.
const PART: u32 = 20;
/// Pictures after the light rests of which the final light is the mean: twice as many as the
/// temporal smoothing has places in a pixel.
pub const LAST: usize = 32;
/// Pictures after which the temporal smoothing has settled.
const SETTLED: u32 = 64;
/// The probes of a scene rest after fewer frames than these.
const AT_MOST: usize = 6_000;

/// What changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The first pictures of a program or an editor, which do not wait for the light.
    NewScene,
    LampOff,
    LampOn,
    /// The sun moves by 10 degrees in one frame.
    Sun,
    /// A door opens to a lit room.
    Door,
    /// The camera is set 60 m away.
    Camera,
    /// A level that was loaded is shown, once its light was measured as often as a game waits.
    Level,
}

impl Change {
    pub const ALL: [Self; 7] = [
        Self::NewScene,
        Self::LampOff,
        Self::LampOn,
        Self::Sun,
        Self::Door,
        Self::Camera,
        Self::Level,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::NewScene => "new-scene",
            Self::LampOff => "lamp-off",
            Self::LampOn => "lamp-on",
            Self::Sun => "sun",
            Self::Camera => "camera",
            Self::Door => "door",
            Self::Level => "level",
        }
    }

    /// Whether the scene has what changes.
    pub fn is_in(self, place: &Place) -> bool {
        match self {
            Self::Camera => place.far.is_some(),
            Self::Door => place.has_door,
            _ => true,
        }
    }

    /// Makes the change. The next picture is the first after it.
    fn make(self, place: &Place, renderer: &mut HeadlessRenderer) -> Result<(), String> {
        let world = renderer.world_mut();
        match self {
            Self::NewScene => {}
            Self::LampOff => switch(world, 0.0)?,
            Self::LampOn => switch(world, 1.0)?,
            Self::Sun => {
                let mut suns = world.query::<&mut DirectionalLight>();
                for mut sun in suns.iter_mut(world) {
                    sun.direction = moved_sun(sun.direction);
                }
            }
            Self::Camera => {
                let (eye, target) = place.far.ok_or("no far place")?;
                look(renderer, (eye, target));
            }
            Self::Door => {
                let door = named(world, DOOR)?;
                world.despawn(door);
            }
            Self::Level => {
                renderer.hand_over_scene();
                renderer.measure_light()?;
            }
        }
        Ok(())
    }

    /// How the scene stands after the change.
    fn follows(self, state: State) -> State {
        match self {
            Self::LampOff | Self::LampOn => State {
                lamp_off: self == Self::LampOff,
                ..state
            },
            Self::Sun => State {
                sun_moved: true,
                ..state
            },
            Self::Door => State {
                door_open: true,
                ..state
            },
            Self::Camera => State { far: true, ..state },
            Self::NewScene | Self::Level => state,
        }
    }
}

/// Where the light of the sun goes once it has moved.
pub fn moved_sun(direction: Vec3) -> Vec3 {
    Quat::from_rotation_y(10.0_f32.to_radians()) * direction
}

pub fn named(world: &mut World, name: &str) -> Result<Entity, String> {
    let mut names = world.query::<(Entity, &Name)>();
    let found = names.iter(world).find(|(_, own)| own.0 == name);
    let (entity, _) = found.ok_or_else(|| format!("the scene has no {name}"))?;
    Ok(entity)
}

/// Switches the lamp by its colour, so that it keeps its brightness.
pub fn switch(world: &mut World, on: f32) -> Result<(), String> {
    let lamp = named(world, LAMP)?;
    let mut light = world.get_mut::<PointLight>(lamp).ok_or("no lamp")?;
    light.color = Vec3::splat(on);
    Ok(())
}

fn look(renderer: &mut HeadlessRenderer, (eye, target): (Vec3, Vec3)) {
    let away = eye - target;
    let turn = Quat::from_rotation_y(away.x.atan2(away.z));
    let tilt = Quat::from_rotation_x(-away.y.atan2(away.x.hypot(away.z)));
    renderer.move_camera(eye, turn * tilt);
}

/// The mean light of each part of a picture, 1 for white.
pub fn parts(picture: &Rgba32FImage) -> Parts {
    let light: Vec<f32> = picture
        .pixels()
        .map(|pixel| pixel.0[..3].iter().sum::<f32>() / 3.0)
        .collect();
    parts_of(&light, picture.dimensions())
}

/// The mean light of each part of a picture whose pixels have this light.
pub fn parts_of(light: &[f32], (width, height): (u32, u32)) -> Parts {
    let (across, down) = (width / PART, height / PART);
    let mut parts = vec![0.0; (across * down) as usize];
    for (y, row) in (0..down * PART).zip(light.chunks(width as usize)) {
        for (x, light) in (0..across * PART).zip(row) {
            parts[(y / PART * across + x / PART) as usize] += light;
        }
    }
    let pixels = (PART * PART) as f32;
    parts.iter().map(|sum| sum / pixels).collect()
}

pub fn picture(renderer: &mut HeadlessRenderer) -> Result<Parts, String> {
    Ok(parts(&renderer.render_hdr(1)?))
}

/// The mean of the next pictures.
pub fn at_rest(renderer: &mut HeadlessRenderer) -> Result<Parts, String> {
    let mut sum = picture(renderer)?;
    for _ in 1..LAST {
        for (sum, now) in sum.iter_mut().zip(picture(renderer)?) {
            *sum += now;
        }
    }
    Ok(sum.iter().map(|sum| sum / LAST as f32).collect())
}

/// Takes away the even light that every scene has and sets the camera to its place.
pub fn prepare(place: &Place, renderer: &mut HeadlessRenderer) {
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    look(renderer, place.view);
}

/// Draws until the light rests, if there are probes, and the temporal smoothing has settled.
pub fn wait_for_rest(renderer: &mut HeadlessRenderer) -> Result<(), String> {
    renderer.run(1)?;
    let mut frames = 1;
    while renderer.probes_rest() == Some(false) {
        if frames >= AT_MOST {
            return Err(format!("no rest after {AT_MOST} frames"));
        }
        renderer.run(1)?;
        frames += 1;
    }
    renderer.run(SETTLED)
}

/// Films a scene through `changes`, in their order, and calls `found` with the curve of each and
/// the final light of the parts. `traced` gives the path-traced light of a state of the scene.
pub fn film(
    place: &Place,
    renderer: &mut HeadlessRenderer,
    changes: &[Change],
    traced: impl Fn(State) -> Result<Option<Parts>, String>,
    mut found: impl FnMut(Change, Curve, &Parts) -> Result<(), String>,
) -> Result<(), String> {
    prepare(place, renderer);
    let mut before = None;
    let mut state = State::default();
    for change in changes {
        state = change.follows(state);
        let traced = traced(state)?;
        change.make(place, renderer)?;
        let mut pictures = Vec::new();
        while renderer.probes_rest() != Some(true) || pictures.is_empty() {
            if pictures.len() >= AT_MOST {
                return Err(format!("{}: no rest after {AT_MOST} frames", change.name()));
            }
            pictures.push(picture(renderer)?);
        }
        let rests = pictures.len() as u32;
        for _ in 0..SETTLED {
            pictures.push(picture(renderer)?);
        }
        let last = at_rest(renderer)?;
        found(
            *change,
            Curve::new((before.as_ref(), &pictures, &last), traced.as_ref(), rests),
            &last,
        )?;
        before = Some(last);
    }
    Ok(())
}
