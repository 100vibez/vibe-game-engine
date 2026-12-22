//! The player, the light and what the keys do. One system does it once a frame.

use vibe_engine::prelude::*;
use vibe_engine::renderer::CameraExposure;

use crate::rooms::{self, drawn_box, glow, Marked, Room, LIGHT_HEIGHT};
use crate::shade::{Now, Rule, Shade};
use crate::shadow::shadow_of;
use crate::tuning::Tuning;

/// The height of the middle of the player over the ground, and of the eye over the middle.
const MIDDLE: f32 = 0.92;
const EYE: f32 = 0.72;
const LOOK_SPEED: f32 = 0.002;
/// How near the hand must be to the light, to a pedestal and to the wheel, in metres.
const HAND: f32 = 1.9;
const WHEEL_SPEED: f32 = 0.6;
const LAMP: Vec3 = Vec3::new(1.0, 0.72, 0.4);
const STARS: Vec3 = Vec3::new(0.5, 0.65, 1.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Hand,
    Pedestal(usize),
}

/// Everything about the game that is not an entity.
pub struct Play {
    pub rooms: Vec<Room>,
    pub room: usize,
    pub player: Entity,
    eye: Entity,
    lamp: Entity,
    bulb: Entity,
    text: Entity,
    help: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub held: Held,
    pub last_pedestal: usize,
    pub open: bool,
    /// How far the hand holds the light from the body.
    arm: f32,
    pub angle: f32,
    pub shade: Shade,
    pub tuning: Tuning,
    show_tuning: bool,
    pub done: bool,
    pub falls: u32,
}
vibe_engine::resource!(Play);

pub fn start(world: &mut World) {
    let rooms = rooms::build(world);
    world.insert_resource(AmbientLight {
        color: STARS,
        intensity: 0.25,
    });
    // Without a sun the engine adds one.
    world.spawn((
        Transform::default(),
        DirectionalLight::default().with_intensity(0.0),
    ));
    let player = world.spawn((
        Transform::default(),
        GlobalTransform::default(),
        RigidBodyType::KinematicPositionBased,
        Collider::capsule(0.6, 0.3),
        CharacterController::default(),
        CharacterMotion::default(),
    ));
    let eye = world.spawn((
        Camera::default(),
        CameraExposure { ev100: 3.0 },
        Transform::from_xyz(0.0, EYE, 0.0),
        GlobalTransform::default(),
    ));
    world.set_parent(eye, player).expect("both were just made");
    let light = PointLight::new(LAMP, 30.0).with_shadows(true);
    let lamp = world.spawn((Transform::default(), GlobalTransform::default(), light));
    let size = Transform::default().with_scale(Vec3::splat(0.05));
    let bulb = drawn_box(world, size, glow(LAMP, 40.0));
    let text = world.spawn((words(18.0, ScreenPlace::TopLeft, [16.0, 12.0]),));
    let help = world.spawn((words(20.0, ScreenPlace::Bottom, [0.0, -18.0]),));
    let mut play = Play {
        rooms,
        room: 0,
        player,
        eye,
        lamp,
        bulb,
        text,
        help,
        yaw: 0.0,
        pitch: -0.15,
        held: Held::Pedestal(0),
        last_pedestal: 0,
        open: true,
        arm: 0.6,
        angle: 0.0,
        shade: Shade::default(),
        tuning: Tuning::default(),
        show_tuning: false,
        done: false,
        falls: 0,
    };
    play.enter(world, 0);
    world.insert_resource(play);
}

fn words(size: f32, place: ScreenPlace, offset: [f32; 2]) -> TextOnScreen {
    let look = TextLook::new(size).with_outline(1.0, [0.0, 0.0, 0.0, 1.0]);
    TextOnScreen::new("").with_look(look).at(place, offset)
}

/// The system of the game.
pub fn update(world: &mut World) {
    let Some(mut play) = world.remove_resource::<Play>() else {
        return;
    };
    play.frame(world);
    world.insert_resource(play);
}

fn hit(world: &World, key: KeyCode) -> bool {
    world.resource::<Keyboard>().just_pressed(key)
}

fn axis(world: &World, less: KeyCode, more: KeyCode) -> f32 {
    let keys = world.resource::<Keyboard>();
    f32::from(u8::from(keys.pressed(more))) - f32::from(u8::from(keys.pressed(less)))
}

impl Play {
    fn frame(&mut self, world: &mut World) {
        let seconds = world.resource::<Time>().delta_secs();
        self.look_and_walk(world);
        self.change_numbers(world);
        for (key, room) in [
            (KeyCode::Digit1, 0),
            (KeyCode::Digit2, 1),
            (KeyCode::Digit3, 2),
        ] {
            if hit(world, key) {
                self.enter(world, room);
            }
        }
        if self.done && hit(world, KeyCode::Enter) {
            self.enter(world, (self.room + 1) % self.rooms.len());
        }
        self.use_light(world, seconds);
        self.turn_wheel(world, seconds);
        let feet = self.feet(world);
        if feet.y < -3.0 {
            self.falls += 1;
            let pedestal = self.rooms[self.room].pedestals[self.last_pedestal];
            self.recall_light(world);
            self.stand_at(world, pedestal + Vec3::new(0.0, 0.0, 1.0));
        }
        if feet.distance(self.rooms[self.room].exit) < 0.9 {
            self.done = true;
        }
        self.throw_shadow(world, seconds);
        self.show(world);
    }

    /// Starts a room from its beginning.
    pub fn enter(&mut self, world: &mut World, room: usize) {
        self.room = room;
        self.last_pedestal = 0;
        self.recall_light(world);
        self.angle = -0.7;
        self.arm = 0.6;
        self.done = false;
        self.pitch = -0.15;
        let start = self.rooms[room].start;
        let to = self.rooms[room].pedestals[0] - start;
        self.yaw = (-to.x).atan2(-to.z);
        self.stand_at(world, start);
    }

    /// Puts the open light back on the last pedestal; no shadow stays.
    fn recall_light(&mut self, world: &mut World) {
        self.held = Held::Pedestal(self.last_pedestal);
        self.open = true;
        self.shade.clear(world);
    }

    fn stand_at(&self, world: &mut World, ground: Vec3) {
        if let Some(mut place) = world.get_mut::<Transform>(self.player) {
            place.position = ground + Vec3::Y * (MIDDLE + 0.02);
        }
        if let Some(mut state) = world.get_mut::<CharacterState>(self.player) {
            state.vertical_speed = 0.0;
        }
    }

    pub fn feet(&self, world: &World) -> Vec3 {
        let place = world.get::<Transform>(self.player);
        place.map_or(Vec3::ZERO, |place| place.position - Vec3::Y * MIDDLE)
    }

    fn look_and_walk(&mut self, world: &mut World) {
        if world.resource::<Mouse>().just_pressed(MouseButton::Left) {
            let mut cursor = world.resource_mut::<CursorGrab>();
            cursor.set_release_key(Some(KeyCode::Escape));
            cursor.grab();
        }
        let (x, y) = world.resource::<Mouse>().raw_delta();
        self.yaw -= x * LOOK_SPEED;
        self.pitch = (self.pitch - y * LOOK_SPEED).clamp(-1.5, 1.5);
        let ahead = axis(world, KeyCode::S, KeyCode::W);
        let right = axis(world, KeyCode::A, KeyCode::D);
        let turn = Quat::from_rotation_y(self.yaw);
        let way = (turn * Vec3::new(right, 0.0, -ahead)).clamp_length_max(1.0);
        let jump = hit(world, KeyCode::Space);
        if let Some(mut motion) = world.get_mut::<CharacterMotion>(self.player) {
            motion.walk = way * self.tuning.walk();
            motion.jump |= jump;
        }
        if let Some(mut eye) = world.get_mut::<Transform>(self.eye) {
            eye.rotation = turn * Quat::from_rotation_x(self.pitch);
        }
    }

    fn change_numbers(&mut self, world: &World) {
        let tuning = &mut self.tuning;
        if hit(world, KeyCode::T) {
            tuning.rule = match tuning.rule {
                Rule::Lid => Rule::Time,
                Rule::Time => Rule::Lid,
            };
        }
        if hit(world, KeyCode::ArrowDown) {
            tuning.choose(1);
        }
        if hit(world, KeyCode::ArrowUp) {
            tuning.choose(tuning.values.len() - 1);
        }
        for (key, steps) in [(KeyCode::ArrowLeft, -1.0), (KeyCode::ArrowRight, 1.0)] {
            if hit(world, key) {
                tuning.change(steps);
            }
        }
        self.show_tuning ^= hit(world, KeyCode::H);
    }

    fn use_light(&mut self, world: &mut World, seconds: f32) {
        let mouse = world.resource::<Mouse>();
        let lid = hit(world, KeyCode::F) || mouse.just_pressed(MouseButton::Right);
        let scroll = mouse.scroll().1.clamp(-1.0, 1.0) * 0.08;
        let keys = axis(world, KeyCode::Z, KeyCode::X) * seconds * 0.8;
        if self.held == Held::Hand {
            self.arm = (self.arm + scroll + keys).clamp(0.3, 1.5);
        }
        if lid && self.held == Held::Hand {
            self.open = !self.open;
        }
        if hit(world, KeyCode::R) {
            self.recall_light(world);
        }
        if hit(world, KeyCode::E) {
            self.take_or_set_down(world);
        }
    }

    /// The pedestal in reach, or the one with the light when it is not in the hand.
    fn pedestal_in_reach(&self, world: &World) -> Option<usize> {
        let feet = self.feet(world);
        let far = |i: &usize| self.rooms[self.room].pedestals[*i].distance(feet);
        let near = (0..self.rooms[self.room].pedestals.len())
            .filter(|i| self.held == Held::Hand || self.held == Held::Pedestal(*i))
            .min_by(|a, b| far(a).total_cmp(&far(b)))?;
        (far(&near) < HAND).then_some(near)
    }

    fn take_or_set_down(&mut self, world: &World) {
        let Some(pedestal) = self.pedestal_in_reach(world) else {
            return;
        };
        if self.held == Held::Hand {
            self.held = Held::Pedestal(pedestal);
            self.last_pedestal = pedestal;
            self.open = true;
        } else {
            self.held = Held::Hand;
        }
    }

    fn wheel_in_reach(&self, world: &World) -> bool {
        let hub = self.rooms[self.room].wheel;
        hub.is_some_and(|hub| (hub - self.feet(world)).with_y(0.0).length() < HAND + 0.5)
    }

    fn turn_wheel(&mut self, world: &mut World, seconds: f32) {
        if self.wheel_in_reach(world) {
            self.angle += axis(world, KeyCode::C, KeyCode::Q) * WHEEL_SPEED * seconds;
        }
        let turn = Quat::from_rotation_y(self.angle);
        let hub = self.rooms[self.room].wheel;
        for (marked, place) in world.query::<(&Marked, &mut Transform)>().iter_mut(world) {
            let (Some(hub), Some(offset)) = (hub, marked.on_wheel) else {
                continue;
            };
            let mut place = place;
            place.position = hub + turn * offset;
            place.rotation = turn;
        }
    }

    pub fn light(&self, world: &World) -> Vec3 {
        let up = Vec3::Y * (self.tuning.height() - LIGHT_HEIGHT);
        match self.held {
            Held::Pedestal(i) => self.rooms[self.room].pedestals[i] + Vec3::Y * LIGHT_HEIGHT + up,
            Held::Hand => {
                let hand = Quat::from_rotation_y(self.yaw) * Vec3::new(0.3, 0.0, -self.arm);
                self.feet(world) + hand + Vec3::Y * LIGHT_HEIGHT + up
            }
        }
    }

    fn throw_shadow(&mut self, world: &mut World, seconds: f32) {
        let light = self.light(world);
        let plane = self.rooms[self.room].plane;
        let room = self.room;
        let mut parts = world.query::<(&Marked, &Transform)>();
        let part = parts.iter(world).find(|(marked, _)| marked.room == room);
        let shape = part.map_or(Vec::new(), |(_, part)| {
            shadow_of(part, light, &plane, self.tuning.reach())
        });
        let now = Now {
            open: self.open,
            feet: self.feet(world),
            seconds,
            light,
            angle: self.angle,
            rule: self.tuning.rule,
            settle: self.tuning.settle(),
            stay: self.tuning.stay(),
            slack: self.tuning.slack(),
        };
        self.shade.update(world, &plane, shape, &now);
        let (color, intensity) = if self.open {
            (LAMP, self.tuning.brightness())
        } else {
            (STARS, 5.0)
        };
        if let Some(mut lamp) = world.get_mut::<PointLight>(self.lamp) {
            lamp.color = color;
            lamp.intensity = intensity;
            lamp.cast_shadows = self.open;
        }
        for entity in [self.lamp, self.bulb] {
            if let Some(mut place) = world.get_mut::<Transform>(entity) {
                // The bulb is above the source, so that it hides no light from the floor.
                let up = if entity == self.bulb { 0.08 } else { 0.0 };
                place.position = light + Vec3::Y * up;
            }
        }
        let look = glow(color, if self.open { 40.0 } else { 3.0 });
        world.insert(self.bulb, look);
    }

    fn show(&self, world: &mut World) {
        let room = &self.rooms[self.room];
        let state = match (self.open, self.shade.is_solid()) {
            (true, true) => "shadow SOLID".to_string(),
            (true, false) => format!(
                "shadow {:.0}%",
                100.0 * self.shade.settled(self.tuning.settle())
            ),
            (false, true) => "lid closed, shadow kept".to_string(),
            (false, false) => "lid closed, no shadow".to_string(),
        };
        let mut text = format!("{}\n{}\n{state}\n", room.name, room.hint);
        if self.show_tuning {
            text += &format!("\n{}", self.tuning.text());
        } else {
            text += &format!("rule {:?} (T)   H numbers\n", self.tuning.rule);
        }
        self.write(world, self.text, text);
        self.write(world, self.help, self.help_line(world));
    }

    fn help_line(&self, world: &World) -> String {
        if self.done {
            return "You are across. Enter: next room".into();
        }
        let near = self.pedestal_in_reach(world).is_some();
        let mut line = match (self.held, near) {
            (Held::Hand, true) => "E set down   F lid   Wheel or Z/X nearer, farther",
            (Held::Hand, false) => "F lid   Wheel or Z/X nearer, farther",
            (_, true) => "E take the light",
            (_, false) => "WASD walk   Mouse look",
        }
        .to_string();
        if self.wheel_in_reach(world) {
            line += "   Q/C turn the wheel";
        }
        line + "   R light back   1 2 3 rooms"
    }

    fn write(&self, world: &mut World, entity: Entity, text: String) {
        if let Some(mut words) = world.get_mut::<TextOnScreen>(entity) {
            if words.text != text {
                words.text = text;
            }
        }
    }

    /// The view of the player: where the capture looks from.
    pub fn view(&self, world: &World) -> (Vec3, Quat) {
        let turn = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch);
        (self.feet(world) + Vec3::Y * (MIDDLE + EYE), turn)
    }
}
