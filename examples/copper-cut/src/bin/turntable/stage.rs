//! What stands on the turntable, and the two lights: the car or two of them, the plain
//! ground, the sun and sky of the island, and the bars.

use std::path::{Path, PathBuf};

use copper_cut::look;
use copper_cut::scenery::{self, CarPose, FromKit, Kits};
use vibe_engine::assets::{GltfLoader, Model};
use vibe_engine::ecs::{Entity, With, World};
use vibe_engine::prelude::*;
use vibe_engine::renderer::{
    AerialPerspective, BodyShade, CameraExposure, LitAir, LocalExposure, MeshLevels, QualityTier,
    Reflections, SceneGrade, SceneToneCurve, Skybox, SunShadows,
};

use super::skin::{self, Parts};
use super::solid::Solid;

/// The look of the island: the exposure of the camera (EV at ISO 100), the light of the sun
/// on a surface that faces it, in lux, its colour, and the way to it at the start.
const EV100: f32 = 13.5;
const SUN_LUX: f32 = 80_000.0;
const SUN_COLOUR: Vec3 = Vec3::new(1.0, 0.93, 0.82);
const TOWARDS_SUN: Vec3 = Vec3::new(0.469_855, 0.573_823, 0.670_793);
/// The shadows need not reach farther than round two cars.
const SHADOWS: f32 = 25.0;
/// The light of a bar, in candela a square metre: white in the picture at the exposure of
/// the island.
const BAR: f32 = 15_000.0;
/// The bars are so many degrees apart, seen from the car, and so many wide.
const BARS: (f32, f32) = (10.0, 4.0);
/// Half of the width over which the edge of a bar fades, in degrees.
const SOFT: f32 = 0.4;
/// How far the cars are from each other when they stand side by side, in metres.
const BESIDE: f32 = 2.9;
/// The ground reflects this much in the light of the island, and under the bars.
const GROUND: (f32, f32) = (0.18, 0.02);

/// A light to see the car in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// The sun and the clear sky of the island.
    Island,
    /// Long bright bars over the car in a dark room, as those who build cars look for bumps
    /// and distortions in a body: an even surface bends a bar evenly.
    Bars,
}

/// What is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    pub light: Light,
    /// Whether plain bright metal is in the place of the paint.
    pub plain: bool,
    pub lamps: bool,
    /// The car that stands there, by its number in the order of the files, or all of them
    /// beside each other.
    pub car: usize,
    pub beside: bool,
    /// How far the sun, or the bars, are turned round the car to the left, in degrees.
    pub turned: f32,
}

impl Shown {
    /// What is there at the start.
    pub const START: Self = Self {
        light: Light::Island,
        plain: false,
        lamps: true,
        car: 0,
        beside: false,
        turned: 0.0,
    };

    /// The same in the other light. The bars show on plain metal at first: the copper is too
    /// rough to mirror them.
    pub fn in_the_other_light(self) -> Self {
        let light = match self.light {
            Light::Island => Light::Bars,
            Light::Bars => Light::Island,
        };
        Self {
            light,
            plain: light == Light::Bars,
            ..self
        }
    }
}

/// A body that was read from its file.
pub struct Body {
    /// The file and the folder that it is in, to tell it from another.
    name: String,
    parts: Parts,
    solid: Solid,
}

impl Body {
    /// Reads the body of a car.
    pub fn read(file: &Path) -> Result<Self, String> {
        let body = read(file)?;
        let mut solid = Solid::default();
        solid.add(&body, Mat4::IDENTITY);
        let parts = skin::parts(&body);
        if parts.paint.meshes.is_empty() {
            return Err(format!(
                "{}: no clear coat over a metal, which is the paint",
                file.display()
            ));
        }
        println!("{}: {} triangles", file.display(), solid.triangles());
        let folder = file.parent().and_then(Path::file_name);
        let words = folder.into_iter().chain(file.file_name());
        let words: Vec<_> = words.map(|word| word.to_string_lossy()).collect();
        Ok(Self {
            name: words.join("/"),
            parts,
            solid,
        })
    }
}

fn read(file: &Path) -> Result<Model, String> {
    GltfLoader::load_from_file(file).map_err(|error| format!("{}: {error}", file.display()))
}

/// A car on the ground.
struct Car {
    name: String,
    root: Entity,
    shade: Vec<Entity>,
    paint: Entity,
    plain: Entity,
    lit: Entity,
    unlit: Entity,
    solid: Solid,
}

/// Everything that is on the turntable.
pub struct Stage {
    cars: Vec<Car>,
    /// The picture of the bars.
    bars: PathBuf,
    shown: Option<Shown>,
    solid: Solid,
}

impl Stage {
    /// The scene before the cars are in it.
    pub fn scene() -> Result<SceneDocument, String> {
        let mut scene = SceneDocument::new("Turntable");
        let camera = scene.spawn_camera().build();
        scene
            .set_component(camera, "CameraExposure", &CameraExposure::new(EV100))
            .map_err(|error| error.to_string())?;
        let grade = SceneGrade {
            tone_curve: SceneToneCurve::AgX,
            ..SceneGrade::default()
        };
        scene
            .spawn("Sun")
            .component("DirectionalLight", &sun(&Shown::START))
            .build();
        scene
            .spawn("Look")
            .component("Skybox", &Skybox::procedural())
            .component("SceneGrade", &grade)
            .build();
        Ok(scene)
    }

    /// The settings of the renderer: the high level, with the finest models at every
    /// distance, and nothing of the air between, which is none over a few metres.
    pub fn config() -> RenderConfig {
        let level = QualityTier::High;
        let mut config = look::render_config_at(level);
        config.sun_shadows = SunShadows::of(level);
        config.mesh_levels = MeshLevels::Finest;
        config.local_exposure = LocalExposure::None;
        config.aerial_perspective = AerialPerspective::None;
        config.lit_air = LitAir::None;
        // What the screen shows is not searched for reflections: a hit in the clear coat is
        // a hard blot (issue 1779), which would be taken for a bump of the body.
        config.reflections = Reflections::SkyOnly;
        config
    }

    /// Puts the ground and the cars into the world.
    pub fn build(world: &mut World, kits: &Kits, bodies: Vec<Body>) -> Result<Self, String> {
        world.insert_resource(kits.root());
        let bars = look::write_sky("copper-cut-bars", bar);
        let bars = bars.ok_or("the picture of the bars cannot be written")?;
        let ground =
            Transform::from_position(Vec3::Y * -0.1).with_scale(Vec3::new(900.0, 0.2, 900.0));
        world.spawn((
            Name::new("Ground"),
            ground,
            Mesh::cube(),
            Material::default(),
            Ground,
        ));
        let mut cars = Vec::new();
        for (number, body) in bodies.into_iter().enumerate() {
            cars.push(place(world, kits, number, body)?);
        }
        Ok(Self {
            cars,
            bars,
            shown: None,
            solid: Solid::default(),
        })
    }

    /// Shows something else.
    pub fn show(&mut self, world: &mut World, shown: Shown) {
        if self.shown == Some(shown) {
            return;
        }
        let places = places(self.cars.len(), &shown);
        let stood = self.shown.map(|was| (was.car, was.beside));
        if stood != Some((shown.car, shown.beside)) {
            self.solid = Solid::default();
            for (car, place) in self.cars.iter().zip(&places) {
                if let Some(x) = place {
                    self.solid.add_moved(&car.solid, Vec3::X * *x);
                }
            }
        }
        for (car, place) in self.cars.iter().zip(places) {
            world.set_active(car.root, place.is_some());
            world.set_active(car.paint, !shown.plain);
            world.set_active(car.plain, shown.plain);
            world.set_active(car.lit, shown.lamps);
            world.set_active(car.unlit, !shown.lamps);
            for shade in &car.shade {
                world.set_active(*shade, shown.light == Light::Island);
            }
            if let Some(mut at) = world.get_mut::<Transform>(car.root) {
                at.position.x = place.unwrap_or(0.0);
            }
        }
        self.light(world, &shown);
        self.shown = Some(shown);
    }

    fn light(&self, world: &mut World, shown: &Shown) {
        let mut suns = world.query::<&mut DirectionalLight>();
        for mut light in suns.iter_mut(world) {
            *light = sun(shown);
        }
        let (sky, ground) = match shown.light {
            Light::Island => (Skybox::procedural(), GROUND.0),
            Light::Bars => {
                let sky = Skybox::from_picture(self.bars.to_string_lossy())
                    .with_rotation(shown.turned.rem_euclid(360.0))
                    .with_intensity(BAR);
                (sky, GROUND.1)
            }
        };
        let mut skies = world.query::<&mut Skybox>();
        for mut now in skies.iter_mut(world) {
            *now = sky.clone();
        }
        let mut grounds = world.query_filtered::<&mut Material, With<Ground>>();
        for mut material in grounds.iter_mut(world) {
            *material = Material {
                base_color: Vec3::splat(ground).extend(1.0),
                roughness: 0.9,
                ..Material::default()
            };
        }
    }

    /// What stands there, in words.
    pub fn title(&self, shown: &Shown) -> String {
        let all = self.cars.iter().enumerate();
        let there = all.filter(|(number, _)| shown.beside || *number == shown.car);
        let names: Vec<String> = there
            .map(|(number, car)| format!("{} {}", number + 1, car.name))
            .collect();
        format!("Turntable: {}", names.join(", "))
    }

    /// The number of cars.
    pub fn count(&self) -> usize {
        self.cars.len()
    }

    /// The surfaces of what is shown.
    pub fn solid(&self) -> &Solid {
        &self.solid
    }
}

/// Where each of `count` cars stands, to the left of the middle, or nowhere.
fn places(count: usize, shown: &Shown) -> Vec<Option<f32>> {
    let middle = (count as f32 - 1.0) * 0.5;
    let place = |number: usize| {
        if shown.beside {
            Some((number as f32 - middle) * BESIDE)
        } else {
            (number == shown.car).then_some(0.0)
        }
    };
    (0..count).map(place).collect()
}

/// The ground of the turntable.
struct Ground;
component!(Ground);

/// The sun as it is turned. Under the bars there is none.
fn sun(shown: &Shown) -> DirectionalLight {
    let turned = Quat::from_rotation_y(shown.turned.to_radians());
    let lux = match shown.light {
        Light::Island => SUN_LUX,
        Light::Bars => 0.0,
    };
    DirectionalLight::new(turned * -TOWARDS_SUN, SUN_COLOUR)
        .with_intensity(lux)
        .with_shadows(true)
        .with_shadow_distance(SHADOWS)
}

/// The light of the bars from a direction, with 1 in a bar. They run along the car like
/// tubes, all round it: the ground hides those below, and what of the body leans down still
/// mirrors them. They end before they meet over the nose and the tail, and their edges are
/// soft over more than a pixel of the mirrored picture, so that no edge has steps of its own.
fn bar(direction: Vec3) -> Vec3 {
    let over = direction.x.atan2(direction.y).to_degrees();
    let from_middle = (over / BARS.0 - (over / BARS.0).round()).abs() * BARS.0;
    let edge = |from: f32, to: f32, at: f32| ((at - from) / (to - from)).clamp(0.0, 1.0);
    let across = 1.0 - edge(BARS.1 * 0.5 - SOFT, BARS.1 * 0.5 + SOFT, from_middle);
    let along = 1.0 - edge(0.98, 0.99, direction.z.abs());
    Vec3::splat(across * along + 0.01)
}

/// Puts a car on the ground, with the parts of its body one by one.
fn place(world: &mut World, kits: &Kits, number: usize, body: Body) -> Result<Car, String> {
    let root = scenery::place_car(world, kits)?;
    // The body of the kits goes: the one that was asked for is in its place.
    let mut kit = world.query::<(Entity, &FromKit)>();
    let shells = kit.iter(world).filter(|(_, from)| from.0 == "shell");
    let shells: Vec<Entity> = shells.map(|(entity, _)| entity).collect();
    for shell in shells {
        world.despawn(shell);
    }
    // The box that darkens the ground by day shows its corners in a dark room.
    let mut shades = world.query_filtered::<(Entity, &Parent), With<BodyShade>>();
    let shades = shades.iter(world).filter(|(_, on)| on.0 == root);
    let shade = shades.map(|(entity, _)| entity).collect();
    let mut solid = body.solid;
    add_wheels(world, kits, root, &mut solid)?;
    scenery::pose_at_once(world, root, CarPose::default());
    let mut hang = |name: &str, model: Model| {
        let name = format!("turntable/{number}/{name}");
        made(world, &name, model);
        world.spawn((
            Name::new(name.clone()),
            Parent(root),
            Transform::default(),
            Mesh::asset(name),
        ))
    };
    hang("rest", body.parts.rest);
    Ok(Car {
        name: body.name,
        root,
        shade,
        paint: hang("paint", body.parts.paint),
        plain: hang("plain", body.parts.plain),
        lit: hang("lit", body.parts.lit),
        unlit: hang("unlit", body.parts.unlit),
        solid,
    })
}

/// Gives a made model the name by which a mesh asks for it.
fn made(world: &mut World, name: &str, model: Model) {
    // The world of a game has them, and one that is drawn without a window gets them here.
    world.init_resource::<AssetNames>();
    world.init_resource::<AssetHolds>();
    world.init_resource::<Assets<Model>>();
    let mut names = std::mem::take(&mut *world.resource_mut::<AssetNames>());
    let mut holds = world.resource_mut::<AssetHolds>();
    let handle = holds.hold::<Model>(&mut names, name);
    *world.resource_mut::<AssetNames>() = names;
    world
        .resource_mut::<Assets<Model>>()
        .insert_with_id(handle.id(), model);
}

/// Adds the wheels and brakes of a car to its surfaces.
fn add_wheels(
    world: &mut World,
    kits: &Kits,
    car: Entity,
    solid: &mut Solid,
) -> Result<(), String> {
    let mut gear = world.query::<(Entity, &FromKit, &Mesh)>();
    let gear = gear.iter(world).filter(|(_, from, _)| from.0 == "gear");
    let gear: Vec<(Entity, String)> = gear
        .filter_map(|(entity, _, mesh)| match &mesh.source {
            MeshSource::Asset(file) => Some((entity, file.clone())),
            _ => None,
        })
        .collect();
    for (entity, file) in gear {
        let (mut place, mut at) = (Mat4::IDENTITY, entity);
        while let Some(parent) = world.get::<Parent>(at).map(|parent| parent.0) {
            let own = world.get::<Transform>(at).copied().unwrap_or_default();
            place = own.to_matrix() * place;
            at = parent;
        }
        if at == car {
            solid.add(&read(&kits.folder().join(file))?, place);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars_run_along_the_car_and_all_round_it() {
        let at = |degrees: f32, along: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let out = (1.0 - along * along).sqrt();
            bar(Vec3::new(sin * out, cos * out, along)).x
        };
        for along in [-0.9, -0.5, 0.0, 0.5, 0.9] {
            assert!(at(0.0, along) > 0.99 && at(30.0, along) > 0.99);
            assert!(at(5.0, along) < 0.02 && at(-25.0, along) < 0.02);
        }
        assert!(
            at(120.0, 0.0) > 0.99,
            "a door that leans down has bars, too"
        );
        assert!(at(0.0, 0.999) < 0.02, "they end before they meet");
    }

    #[test]
    fn the_sun_goes_round_the_car_and_is_out_under_the_bars() {
        let half = Shown {
            turned: 180.0,
            ..Shown::START
        };
        let (from, to) = (sun(&Shown::START), sun(&half));
        assert!((from.direction.x + to.direction.x).abs() < 1e-5);
        assert!((from.direction.y - to.direction.y).abs() < 1e-5);
        assert_eq!(sun(&half.in_the_other_light()).intensity, 0.0);
    }

    #[test]
    fn one_car_stands_in_the_middle_and_all_of_them_side_by_side() {
        let second = Shown {
            car: 1,
            ..Shown::START
        };
        assert_eq!(places(3, &second), [None, Some(0.0), None]);
        let all = Shown {
            beside: true,
            ..second
        };
        assert_eq!(places(3, &all), [Some(-BESIDE), Some(0.0), Some(BESIDE)]);
    }

    #[test]
    fn the_bars_come_with_the_plain_metal_and_the_island_with_the_paint() {
        let bars = Shown::START.in_the_other_light();
        assert!(bars.plain && bars.light == Light::Bars);
        assert_eq!(bars.in_the_other_light(), Shown::START);
    }
}
