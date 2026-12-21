//! REQ-DEMO-014. Use a real action and physics ray with a stationary player.

use std::time::Duration;
use vibe_demo::{
    bindings::default_bindings, DemoPlugin, Door, LampLit, Lever, LeverUsed, Pickup, Player,
    PlayerState, PoweredDoor, PoweredLight, PressurePlate,
};
use vibe_engine::advanced::Uuid;
use vibe_engine::core::{Clock, WindowReport};
use vibe_engine::ecs::EventReader;
use vibe_engine::physics::sync_velocities_from_rapier;
use vibe_engine::prelude::*;
use vibe_engine::scene::EntityRef;

#[derive(Default)]
struct Log {
    step: u32,
    levers: Vec<(u32, LeverUsed)>,
    lamps: Vec<(u32, LampLit)>,
}
vibe_engine::resource!(Log);

fn record(mut log: ResMut<Log>, mut uses: EventReader<LeverUsed>, mut lit: EventReader<LampLit>) {
    log.step += 1;
    let step = log.step;
    log.levers.extend(uses.read().map(|event| (step, *event)));
    log.lamps.extend(lit.read().map(|event| (step, *event)));
}

fn reference(entity: Entity) -> EntityRef {
    EntityRef::new(Uuid::nil(), entity)
}

fn app() -> App {
    let mut app = Game::new()
        .resource(default_bindings())
        .register_component::<Lever>("Lever")
        .register_component::<PoweredLight>("PoweredLight")
        .plugin(DemoPlugin)
        .into_app();
    let step = app.world().resource::<FixedTime>().step();
    app.insert_resource(Clock::with_frames_of(step));
    app.insert_resource(Log::default());
    app.add_system_in(Phase::FixedStep, record.after(sync_velocities_from_rapier));
    app
}

fn setup(distance: f32) -> (App, Entity, Entity) {
    let mut app = app();
    let world = app.world_mut();
    let player = world.spawn((Player::default(), Transform::default()));
    let eye = world.spawn((Camera::default(), Transform::default()));
    world.set_parent(eye, player).expect("view under player");
    let lever = world.spawn((
        Lever::default(),
        Transform::from_xyz(0.0, 0.0, -distance),
        RigidBodyType::Static,
        Collider::cuboid(0.1, 0.1, 0.1),
    ));
    (app, player, lever)
}

fn key(app: &mut App, pressed: bool) {
    app.world_mut().send_event(WindowReport::Key {
        key: KeyCode::E,
        pressed,
    });
    app.update();
}

fn use_once(app: &mut App) {
    key(app, true);
    key(app, false);
}

fn powered(app: &App, lever: Entity) -> bool {
    app.world().get::<Lever>(lever).expect("lever").powered
}

#[test]
fn req_demo_014_only_one_use_and_only_on_the_first_hit_within_reach() {
    for (distance, blocker) in [(2.0, false), (3.0, false), (2.0, true)] {
        let (mut app, _, lever) = setup(distance);
        if blocker {
            app.world_mut().spawn((
                Transform::from_xyz(0.0, 0.0, -1.0),
                RigidBodyType::Static,
                Collider::cuboid(0.2, 0.2, 0.2),
            ));
        }
        app.update();
        key(&mut app, true);
        assert!(!powered(&app, lever));
        key(&mut app, false);
        let hit = distance == 2.0 && !blocker;
        assert_eq!(powered(&app, lever), hit);
        use_once(&mut app);
        assert_eq!(powered(&app, lever), hit);
        let events = &app.world().resource::<Log>().levers;
        if hit {
            assert_eq!(
                events,
                &[(
                    3,
                    LeverUsed {
                        entity: lever,
                        position: Vec3::new(0.0, 0.0, -2.0)
                    }
                )]
            );
        } else {
            assert!(events.is_empty());
        }
    }
}

#[test]
fn req_demo_014_a_use_with_full_hands_only_drops_the_pickup() {
    let (mut app, player, lever) = setup(2.0);
    let pickup = app
        .world_mut()
        .spawn((Pickup::default(), Transform::from_xyz(0.0, 0.0, -1.6)));
    app.update();
    app.world_mut()
        .get_mut::<PlayerState>(player)
        .expect("state")
        .carrying = Some(pickup);
    use_once(&mut app);
    assert_eq!(
        app.world()
            .get::<PlayerState>(player)
            .expect("state")
            .carrying,
        None
    );
    assert!(!powered(&app, lever));
    assert!(app.world().resource::<Log>().levers.is_empty());
}

fn lamp(lever: Entity, delay: f32) -> PoweredLight {
    PoweredLight {
        lever: reference(lever),
        delay,
        lit: false,
    }
}

#[test]
fn req_demo_014_fixed_steps_and_variable_frames_light_the_same_lamps_once() {
    for variable in [false, true] {
        let (mut app, _, lever) = setup(2.0);
        let offset = Vec3::new(4.0, 0.0, 0.0);
        let fixture = app.world_mut().spawn(Transform::from_position(offset));
        let lamps = [0.1, 0.135, 0.25].map(|delay| {
            let position = Vec3::new(1.0, 2.0, delay);
            let entity = app
                .world_mut()
                .spawn((lamp(lever, delay), Transform::from_position(position)));
            app.world_mut()
                .set_parent(entity, fixture)
                .expect("fixture");
            LampLit {
                entity,
                position: position + offset,
            }
        });
        app.update();
        assert!(app.world().is_active(fixture));
        assert!(lamps.iter().all(|l| !app.world().is_active(l.entity)));
        use_once(&mut app);
        let mut count = 0;
        for i in 0..30 {
            if variable {
                let ms = [7, 31, 25, 12][i % 4];
                app.world_mut()
                    .resource_mut::<Clock>()
                    .set_frame(Duration::from_millis(ms));
            }
            app.update();
            let world = app.world();
            for (index, lamp) in lamps.iter().enumerate() {
                assert_eq!(world.is_active(lamp.entity), index < count);
            }
            let now = world.resource::<Log>().lamps.len();
            assert!(now <= count + 1);
            count = now;
        }
        let log = app.world().resource::<Log>();
        assert_eq!(log.levers[0].0, 3);
        assert_eq!(log.lamps, [(9, lamps[0]), (12, lamps[1]), (18, lamps[2])]);
    }
}

#[test]
fn req_demo_014_a_point_fifteen_second_delay_takes_eighteen_steps_at_120_hz() {
    let (mut app, _, lever) = setup(2.0);
    let step = Duration::from_secs(1) / 120;
    app.world_mut().resource_mut::<FixedTime>().set_step(step);
    app.world_mut().resource_mut::<Clock>().set_frame(step);
    let light = app
        .world_mut()
        .spawn((lamp(lever, 0.15), Transform::default()));
    app.update();
    use_once(&mut app);
    for _ in 0..20 {
        app.update();
    }
    let log = app.world().resource::<Log>();
    assert_eq!(log.lamps.len(), 1);
    assert_eq!(log.lamps[0].1.entity, light);
    assert_eq!(log.lamps[0].0 - log.levers[0].0, 18);
}

fn add_plates(app: &mut App, door: Entity) -> Vec<Entity> {
    (0..2)
        .map(|_| {
            app.world_mut().spawn(PressurePlate {
                door: reference(door),
                pressed: true,
            })
        })
        .collect()
}

#[test]
fn req_demo_014_power_opens_a_door_without_waiting_for_lamps_and_requires_every_plate() {
    for plates in [false, true] {
        let (mut app, _, lever) = setup(2.0);
        let door = app.world_mut().spawn((
            Door {
                speed: 6.0,
                open_offset: Vec3::X,
                ..Door::default()
            },
            PoweredDoor {
                lever: reference(lever),
            },
            Transform::default(),
        ));
        let light = app
            .world_mut()
            .spawn((lamp(lever, 1.0), Transform::default()));
        let switches = if plates {
            add_plates(&mut app, door)
        } else {
            Vec::new()
        };
        let open = |app: &App| app.world().get::<Door>(door).expect("door").open;
        app.update();
        assert_eq!(open(&app), 0.0);
        use_once(&mut app);
        assert!((open(&app) - 0.1).abs() < 0.0001);
        for _ in 0..9 {
            app.update();
        }
        assert!((open(&app) - 1.0).abs() < 0.0001);
        assert!(!app.world().is_active(light));
        for switch in switches {
            app.world_mut()
                .get_mut::<PressurePlate>(switch)
                .expect("plate")
                .pressed = false;
            app.update();
            assert!(open(&app) < 0.95);
            app.world_mut()
                .get_mut::<PressurePlate>(switch)
                .expect("plate")
                .pressed = true;
            app.update();
            assert!(open(&app) > 0.99);
        }
    }
}

#[test]
fn req_demo_014_a_scene_loaded_during_input_starts_dark_even_without_a_step() {
    let mut app = app();
    app.update();
    let mut scene = SceneDocument::new("Archive");
    let id = scene
        .spawn("Switch")
        .component("Lever", &Lever::default())
        .build();
    let placeholder = app.world_mut().spawn_empty();
    let light = PoweredLight {
        lever: EntityRef::new(id, placeholder),
        delay: 0.1,
        lit: false,
    };
    let _ = scene
        .spawn("Lamp")
        .component("PoweredLight", &light)
        .build();
    app.world_mut()
        .resource_mut::<Clock>()
        .set_frame(Duration::ZERO);
    app.world_mut()
        .resource_mut::<Scenes>()
        .change_to(SceneSource::Document(scene));
    app.update();
    let world = app.world_mut();
    let mut lights = world.query::<(Entity, &PoweredLight)>();
    let (entity, light) = lights.iter(world).next().expect("lamp");
    assert!(!world.is_active(entity));
    assert!(!light.lit);
    assert!(
        !world
            .get::<Lever>(light.lever.entity())
            .expect("switch")
            .powered
    );
}

#[derive(Default)]
struct Warnings(std::sync::Mutex<Vec<String>>);

impl log::Log for Warnings {
    fn enabled(&self, meta: &log::Metadata<'_>) -> bool {
        meta.target() == "vibe_demo::power" && meta.level() == log::Level::Warn
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            self.0
                .lock()
                .expect("warnings")
                .push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

#[test]
fn req_demo_014_each_consumer_warns_once_if_the_switch_has_no_lever() {
    static WARNINGS: Warnings = Warnings(std::sync::Mutex::new(Vec::new()));
    log::set_logger(&WARNINGS).expect("capture power warnings");
    log::set_max_level(log::LevelFilter::Warn);
    let mut app = app();
    let world = app.world_mut();
    let target = world.spawn(Transform::default());
    let light = world.spawn((lamp(target, 0.1), Transform::default()));
    let door = world.spawn((
        Door::default(),
        PoweredDoor {
            lever: reference(target),
        },
        Transform::default(),
    ));
    for _ in 0..10 {
        app.update();
    }
    assert!(!app.world().is_active(light));
    assert_eq!(app.world().get::<Door>(door).expect("door").open, 0.0);
    let warnings = WARNINGS.0.lock().expect("warnings");
    assert_eq!(warnings.len(), 2);
    for entity in [light, door] {
        assert!(warnings
            .iter()
            .any(|line| line.contains(&format!("on {entity:?} "))));
    }
}
