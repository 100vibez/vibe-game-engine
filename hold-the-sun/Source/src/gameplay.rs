//! The scene supplies the architecture, the caster, its receiver, the bowl and the cameras.
use crate::{
    bowl::Bowl,
    living_sun::{breath, LivingSun, SunLook},
    projection::Receiver,
    shadow::Shadow,
};
use std::collections::HashMap;
use vibe_engine::renderer::{CameraExposure, Exposure, IndirectLight, LampShadows};
use vibe_engine::{
    advanced::serde::{Deserialize, Serialize},
    assets::project::Project,
    prelude::*,
};
mod banks;
mod bridge;
mod caster;
mod casting;
mod fall;
mod footfalls;
mod hinge;
mod hints;
mod lamp;
mod movement;
mod outline;
mod overlook;
mod stars;
mod water;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
struct WalkableShadowCaster {}
vibe_engine::component!(WalkableShadowCaster);

/// Luminance of the open sun in the picture, in cd/m².
const SUN_LUMINANCE: f32 = 2_500.0;
/// The same for its glow and its tongues, which local exposure would flatten if they were as strong.
const SUN_GLOW: f32 = 120.0;

/// Black sky and a single local emitter, shared by Play and the offline checks.
pub fn rendering(sun: &LivingSun) -> RenderConfig {
    let mut config = RenderConfig {
        exposure: Exposure::Fixed,
        // The sun draws its own glow. Bloom of the brightly lit bowl would lie on the dark as a patch.
        bloom: vibe_engine::renderer::Bloom::None,
        tonemapping: Tonemapping::ACES,
        local_exposure: vibe_engine::renderer::LocalExposure::BilateralGrid(
            vibe_engine::renderer::LocalExposureSettings {
                highlights_from: -0.8,
                highlight_contrast: 0.17,
                region_contrast: 0.5,
            },
        ),
        indirect_light: IndirectLight::SkyOnly,
        occlusion: vibe_engine::renderer::Occlusion::ScreenSpace(
            vibe_engine::renderer::QualityTier::High.ssao_settings(),
        ),
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        added: vec![sun.feature()],
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.0);
    config
}

/// Play the authored project using the same game in the editor and packaged build.
pub fn game(project: Project) -> Game {
    let sun = LivingSun::default();
    let controls = std::fs::read_to_string(project.root().join("Controls.txt")).unwrap_or_default();
    Game::new()
        .project(project)
        .render_pipeline_config(rendering(&sun))
        .register_component::<WalkableShadowCaster>("WalkableShadowCaster")
        .describe_component(
            vibe_engine::scene::ComponentType::of::<WalkableShadowCaster>("WalkableShadowCaster"),
        )
        .plugin(FirstMinute {
            sun,
            camera_bob: movement::camera_bob(&controls),
        })
}

struct FirstMinute {
    sun: LivingSun,
    camera_bob: bool,
}
struct CameraBob(bool);
vibe_engine::resource!(CameraBob);
impl Plugin for FirstMinute {
    fn build(&self, app: &mut App) {
        app.insert_resource(CameraBob(self.camera_bob));
        app.insert_resource(AmbientLight {
            color: Vec3::new(0.35, 0.58, 1.0),
            intensity: 0.03,
        });
        app.insert_resource(self.sun.clone());
        footfalls::install(app);
    }
}

struct Scene {
    names: HashMap<String, Entity>,
    receiver: Receiver,
    banks: banks::Banks,
    caster: Entity,
    projection: caster::Caster,
    lens: f32,
    wake: Vec3,
    pedestal: Vec3,
    overlook: Vec3,
}

impl Scene {
    fn load(world: &mut World) -> Option<Self> {
        let names: HashMap<_, _> = world
            .query::<(Entity, &Name)>()
            .iter(world)
            .map(|(e, n)| (n.as_str().to_owned(), e))
            .collect();
        let transform = |key: &str| world.get::<Transform>(*names.get(key)?).copied();
        let r = transform("Receiver")?;
        let half = Vec2::new(r.scale.x, r.scale.z) * 0.5;
        let receiver = Receiver {
            origin: r.position,
            across: r.rotation * Vec3::X,
            along: r.rotation * Vec3::NEG_Z,
            min: -half,
            max: half,
        };
        let wake = transform("Wake checkpoint")?.position;
        let pedestal = transform("Chasm checkpoint")?.position;
        let overlook = transform("Reveal ledge")?.position;
        let floors = names
            .keys()
            .filter(|n| {
                n.starts_with("Carved tread")
                    || matches!(
                        n.as_str(),
                        "Near bank" | "Far bank" | "Waking shelf" | "Overlook"
                    )
            })
            .filter_map(|n| transform(n))
            .collect();
        let banks = banks::Banks::new(transform("Near bank")?, transform("Far bank")?, floors);
        let caster = world
            .query_filtered::<Entity, With<WalkableShadowCaster>>()
            .iter(world)
            .next()?;
        let vibe_engine::renderer::Projection::Perspective { fov: lens, .. } =
            world.get::<Camera>(names["Player view"])?.projection
        else {
            return None;
        };
        Some(Self {
            names,
            receiver,
            banks,
            projection: caster::Caster::new(world.get::<Collider>(caster)?)?,
            caster,
            lens,
            wake,
            pedestal,
            overlook,
        })
    }
}

/// Game progress read by the input walkthrough.
pub struct Play {
    scene: Scene,
    player: Entity,
    bowl: Bowl,
    hinge: hinge::Hinge,
    hints: hints::Hints,
    lamp_shadows: lamp::BowlShadows,
    shadow: Shadow,
    bridge: bridge::Bridge,
    great_bowl: overlook::GreatBowl,
    stars: stars::Stars,
    water: water::Drift,
    motion: movement::Motion,
    fall: fall::Fall,
    wall: Vec3,
    yaw: f32,
    pitch: f32,
    falls: u32,
    revealed: bool,
    time: f32,
    breathes: bool,
}
vibe_engine::resource!(Play);
const CENTRE: f32 = 0.92;
impl Play {
    fn start(world: &mut World, scene: Scene) -> Self {
        let position = world
            .get::<Transform>(scene.names["Start feet"])
            .expect("spawn transform")
            .position;
        let place = Transform::from_position(position + Vec3::Y * CENTRE);
        let player = world.spawn((
            place,
            GlobalTransform::from(place),
            RigidBodyType::KinematicPositionBased,
            Collider::capsule(0.6, 0.3),
            CharacterController::default(),
            CharacterMotion::default(),
            vibe_engine::Footsteps::default(),
        ));
        footfalls::pictures::install(world);
        let stars = stars::Stars::new(world);
        let local = world
            .get::<Transform>(scene.names["Lid hinge"])
            .expect("lid hinge")
            .position;
        let mut hinge = hinge::Hinge::new(local);
        hinge.face_right(scene.wake, position);
        Self {
            hints: hints::Hints::spawn(world),
            lamp_shadows: lamp::BowlShadows::from_scene(world, scene.names["Sunlight"]),
            hinge,
            great_bowl: overlook::GreatBowl::new(world, &scene.names),
            water: water::Drift::new(world, scene.names["Still water"]),
            bowl: Bowl::new(scene.wake),
            scene,
            player,
            shadow: Shadow::default(),
            bridge: Default::default(),
            stars,
            motion: movement::Motion::new(position.y, world.resource::<CameraBob>().0),
            fall: fall::Fall::default(),
            wall: Vec3::ZERO,
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: -0.22,
            falls: 0,
            revealed: false,
            time: 0.0,
            breathes: false,
        }
    }
    /// Ground position of the player.
    pub fn feet(&self, world: &World) -> Vec3 {
        world
            .get::<Transform>(self.player)
            .expect("player")
            .position
            - Vec3::Y * CENTRE
    }
    /// Number of recoveries after a fall.
    pub fn falls(&self) -> u32 {
        self.falls
    }
    /// The player opened the bowl on the overlook.
    pub fn revealed(&self) -> bool {
        self.revealed
    }
    /// Whether the lamp breathes with the surface of the sun. Off at the start: the indirect
    /// light follows a change slowly.
    pub fn breathe(&mut self, on: bool) {
        self.breathes = on;
    }
    /// Progress of the outward pulse while it is travelling to the great bowl.
    pub fn overlook_pulse(&self) -> Option<f32> {
        self.great_bowl.front()
    }
    /// World position of the bowl.
    pub fn light(&self) -> Vec3 {
        if self.bowl.resting() {
            return self.bowl.position();
        }
        self.bowl.position() + self.great_bowl.hand_offset() + self.wall
    }
    /// Solid surface under a world-space point.
    pub fn supports(&self, p: Vec3) -> bool {
        self.shadow
            .surfaces()
            .any(|s| s.contains(self.scene.receiver.local(p)))
    }

    fn frame(&mut self, world: &mut World) {
        let dt = world.resource::<Time>().delta_secs();
        let feet = self.feet(world);
        if self
            .fall
            .advance(world, self.scene.names["Player view"], feet.y < -0.45, dt)
        {
            self.recover(world);
            return;
        }
        self.water.advance(world, dt);
        movement::frame_view(world, self.scene.names["Player view"], self.scene.lens);
        let body = self.motion.body(feet);
        self.controls(world, body, dt);
        self.time += dt;
        self.bowl.animate(dt);
        let here = !self.bowl.resting() && feet.distance(self.scene.overlook) < 1.4;
        self.great_bowl
            .advance(world, here, self.bowl.is_open(), dt);
        self.wall = self.wall_offset(world, feet);
        self.cast(world, dt);
        self.draw_bowl(world);
        self.stars.draw(
            world,
            self.light(),
            self.bowl.aperture(),
            self.scene.receiver,
            &self.shadow,
        );
        if here && self.bowl.is_open() {
            self.revealed = true;
        }
    }
    fn controls(&mut self, world: &mut World, feet: Vec3, dt: f32) {
        let mouse = world.resource::<Mouse>();
        let (x, y) = mouse.raw_delta();
        let click = mouse.just_pressed(MouseButton::Left);
        let lid = mouse.just_pressed(MouseButton::Right);
        self.yaw -= x * 0.002;
        self.pitch = (self.pitch - y * 0.002).clamp(-1.45, 1.45);
        let heading = Quat::from_rotation_y(self.yaw);
        let keys = world.resource::<Keyboard>();
        let axis =
            |a, b| f32::from(u8::from(keys.pressed(a))) - f32::from(u8::from(keys.pressed(b)));
        let walk = heading
            * Vec3::new(
                axis(KeyCode::D, KeyCode::A),
                0.0,
                axis(KeyCode::S, KeyCode::W),
            )
            .clamp_length_max(1.0);
        let reach = axis(KeyCode::X, KeyCode::Z);
        let interact = keys.just_pressed(KeyCode::E);
        let toggle = lid || keys.just_pressed(KeyCode::F);
        if toggle {
            self.bowl.toggle();
        }
        if click {
            let mut grab = world.resource_mut::<CursorGrab>();
            grab.set_release_key(Some(KeyCode::Escape));
            grab.grab();
        }
        let velocity = self.motion.velocity(walk, dt);
        let step = footfalls::stepped(world, self.player);
        world
            .get_mut::<CharacterMotion>(self.player)
            .expect("controller")
            .walk = self.scene.banks.velocity(self, feet, velocity, dt);
        let mut eye = world
            .get_mut::<Transform>(self.scene.names["Player view"])
            .expect("camera");
        eye.position = self.motion.eye(feet, dt, step);
        eye.rotation = heading * Quat::from_rotation_x(self.pitch);
        self.handle_bowl(
            world,
            feet,
            dt,
            (heading * Vec3::NEG_Z, reach),
            interact,
            toggle,
        );
    }
    fn handle_bowl(
        &mut self,
        world: &mut World,
        feet: Vec3,
        dt: f32,
        motion: (Vec3, f32),
        interact: bool,
        toggle: bool,
    ) {
        let was_carried = !self.bowl.resting();
        let before = self.bowl.position();
        if interact {
            self.interact(feet);
        }
        self.hints
            .used(world, toggle, was_carried == self.bowl.resting());
        self.bowl.reach(dt * motion.1);
        let transferring = self.bowl.in_transfer();
        self.bowl.follow(feet, motion.0, dt);
        let moved = (self.bowl.position() - before).with_y(0.0).length();
        let overlook = feet.distance(self.scene.overlook) < 3.2;
        if !transferring && !self.bowl.resting() && (moved > 0.05 * dt || overlook) {
            self.hinge.turn(self.bowl.position(), feet, overlook, dt);
        }
    }
    fn interact(&mut self, feet: Vec3) {
        if self.bowl.resting() {
            if (feet + Vec3::Y * 1.5).distance(self.bowl.position()) < 1.6 {
                self.bowl.take(feet);
            }
        } else if let Some(base) = [self.scene.pedestal, self.scene.wake]
            .into_iter()
            .find(|p| p.distance(feet) < 1.6)
        {
            self.bowl.place(base);
        }
    }
    fn recover(&mut self, world: &mut World) {
        self.bowl.place(self.scene.pedestal);
        let base = self.bowl.recover();
        world
            .get_mut::<Transform>(self.player)
            .expect("player")
            .position = base + Vec3::new(0.85, CENTRE + 0.02, 0.4);
        if let Some(mut state) = world.get_mut::<CharacterState>(self.player) {
            state.vertical_speed = 0.0;
        }
        let post = world
            .get::<Transform>(self.scene.caster)
            .expect("post")
            .position;
        self.hinge.aim(base, self.feet(world), post);
        self.motion.reset(base.y);
        self.wall = Vec3::ZERO;
        self.shadow = Shadow::default();
        self.bridge.clear(world);
        self.falls += 1;
    }
    fn draw_bowl(&mut self, world: &mut World) {
        let at = self.light();
        let aperture = self.bowl.aperture();
        self.lamp_shadows.update(world, aperture);
        let optics = self.bowl.sun();
        let lift = optics.height * 0.085;
        let mut bowl = world
            .get_mut::<Transform>(self.scene.names["Bowl"])
            .expect("bowl anchor");
        let sway = if self.bowl.resting() {
            0.0
        } else {
            (0.004 * self.motion.phase.sin() - self.motion.dip()) / 0.17
        };
        // The bowl swings round the sun, so that the lamp keeps its place.
        let centre = at - Vec3::Y * (0.085 - lift);
        bowl.rotation = self.hinge.carried_rotation(sway);
        bowl.position = centre - bowl.rotation * Vec3::Y * lift;
        world
            .get_mut::<Transform>(self.scene.names["Sunlight"])
            .expect("lamp anchor")
            .position = centre;
        let mut lamp = world
            .get_mut::<PointLight>(self.scene.names["Sunlight"])
            .expect("lamp");
        lamp.intensity =
            3.5 + 7000.0 * optics.brightness * (optics.diameter / 0.05).powi(2) * aperture;
        // The breath comes last: at the change of the casters the lamp stays at zero.
        lamp.intensity =
            lamp::output(aperture, 3.5, lamp.intensity) * breath(self.time, self.breathes);
        lamp.intensity *= lamp::INTENSITY_SCALE;
        lamp.radius = optics.diameter * 0.5;
        lamp.range = 6.0 + 109.0 * aperture;
        lamp.cast_shadows = true;
        let mut sun = world
            .get_mut::<Transform>(self.scene.names["Living sun"])
            .expect("sun");
        sun.position.y = lift;
        // A dim ball just inside the drawn sun gives it its place in the depth of the picture.
        sun.scale = Vec3::splat(optics.diameter * 0.97);
        world
            .get_mut::<Material>(self.scene.names["Living sun"])
            .expect("solar emission")
            .emissive_intensity = 0.02 * SUN_GLOW * optics.brightness;
        let ev100 = active_exposure(world);
        let look = SunLook::of(&optics, centre, [SUN_LUMINANCE, SUN_GLOW], ev100, self.time);
        world.resource::<LivingSun>().set(look);
        world
            .get_mut::<Transform>(self.scene.names["Lid hinge"])
            .expect("hinge")
            .rotation = Quat::from_rotation_x(-110.0_f32.to_radians() * aperture);
    }
}

/// The EV100 of the camera that shows the picture.
fn active_exposure(world: &mut World) -> f32 {
    world
        .query::<(&Camera, &CameraExposure)>()
        .iter(world)
        .find(|(camera, _)| camera.is_active)
        .map_or(0.0, |(_, exposure)| exposure.ev100)
}

fn update(world: &mut World) {
    let Some(mut play) = world
        .remove_resource::<Play>()
        .or_else(|| Scene::load(world).map(|s| Play::start(world, s)))
    else {
        return;
    };
    play.frame(world);
    world.insert_resource(play);
    footfalls::draw(world);
}
