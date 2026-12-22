//! When a shadow becomes solid, how long it stays, and how it is drawn.

use vibe_engine::prelude::*;

use crate::rooms::{drawn_box, glow, material};
use crate::shadow::{strips, ShadowPlane};

/// Which of the two rules says how long a solid shadow stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Closing the lid keeps the solid shadow; opening it, or moving the open light, lets go.
    Lid,
    /// A solid shadow stays for a while after the light left it, and fades.
    Time,
}

const FAINT: Vec3 = Vec3::new(0.35, 0.5, 1.0);
const FIRM: Vec3 = Vec3::new(1.0, 0.55, 0.2);
/// The thickness of a solid shadow, under its plane.
const THICKNESS: f32 = 0.12;
/// Half the side of what stays under someone who stands on a shadow that is let go.
const FOOTHOLD: f32 = 0.7;
/// How far outside a shadow the feet still stand on it: the radius of the player.
const FOOT: f32 = 0.3;

/// A shape in the world with what draws it and what carries.
#[derive(Default)]
struct Placed {
    shape: Vec<Vec2>,
    parts: Vec<Entity>,
    edges: Vec<Entity>,
}

impl Placed {
    fn clear(&mut self, world: &mut World) {
        for entity in self.parts.drain(..).chain(self.edges.drain(..)) {
            world.despawn(entity);
        }
        self.shape.clear();
    }

    fn edge(&mut self, world: &mut World, y: f32, width: f32, look: &Material) {
        for (i, &a) in self.shape.iter().enumerate() {
            let b = self.shape[(i + 1) % self.shape.len()];
            let place = lying((a + b) / 2.0, (b - a) / 2.0, y, Vec2::splat(width));
            self.edges.push(drawn_box(world, place, look.clone()));
        }
    }

    fn preview(world: &mut World, shape: Vec<Vec2>, y: f32) -> Self {
        let mut placed = Self {
            shape,
            ..Self::default()
        };
        let look = glow(FAINT, 0.6);
        placed.edge(world, y + 0.02, 0.025, &look);
        for (at, half, across) in strips(&placed.shape, 0.4) {
            let place = lying(at, across * half, y + 0.015, Vec2::splat(0.02));
            placed.parts.push(drawn_box(world, place, look.clone()));
        }
        placed
    }

    fn solid(world: &mut World, shape: Vec<Vec2>, y: f32) -> Self {
        let mut placed = Self {
            shape,
            ..Self::default()
        };
        placed.edge(world, y + 0.02, 0.05, &glow(FIRM, 2.0));
        let step = 0.1;
        for (at, half, across) in strips(&placed.shape, step) {
            let size = Vec2::new(step * 1.05, 0.02);
            let place = lying(at, across * half, y + 0.005, size);
            let look = material(Vec3::new(0.02, 0.02, 0.05));
            placed.parts.push(drawn_box(world, place, look));
        }
        let ends = [y + 0.005, y - THICKNESS];
        let corners = placed.shape.iter();
        let points = corners.flat_map(|p| ends.map(|y| Vec3::new(p.x, y, p.y)));
        let shape = ColliderShape::ConvexHull {
            points: points.collect(),
        };
        placed.parts.push(world.spawn((
            Transform::default(),
            GlobalTransform::default(),
            RigidBodyType::Static,
            Collider::new(shape),
        )));
        placed
    }

    fn fade(&self, world: &mut World, left: f32) {
        for edge in &self.edges {
            if let Some(mut look) = world.get_mut::<Material>(*edge) {
                look.emissive_intensity = 2.0 * left;
            }
        }
    }

    fn holds(&self, feet: Vec3, y: f32) -> bool {
        let on_top = feet.y > y - 0.3 && feet.y < y + 0.25;
        on_top && inside(&self.shape, Vec2::new(feet.x, feet.z), FOOT)
    }
}

/// A box that lies along `half`, with its width and height in `size`.
fn lying(at: Vec2, half: Vec2, y: f32, size: Vec2) -> Transform {
    Transform::from_xyz(at.x, y, at.y)
        .with_rotation(Quat::from_rotation_y((-half.y).atan2(half.x)))
        .with_scale(Vec3::new(half.length() * 2.0, size.y, size.x))
}

/// Whether a point is in a convex polygon or at most `margin` outside its sides.
fn inside(shape: &[Vec2], p: Vec2, margin: f32) -> bool {
    shape.len() > 2
        && (0..shape.len()).all(|i| {
            let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
            (b - a).normalize_or_zero().perp_dot(p - a) > -margin
        })
}

/// What the light does in this frame.
pub struct Now {
    pub open: bool,
    pub feet: Vec3,
    pub seconds: f32,
    /// The light and the angle of the wheel: a change of either moves the shadow.
    pub light: Vec3,
    pub angle: f32,
    pub rule: Rule,
    /// Seconds until a still shadow is solid.
    pub settle: f32,
    /// Seconds that a solid shadow stays, by the rule of time.
    pub stay: f32,
    /// How far the hand may move before it lets a solid shadow go, in metres.
    pub slack: f32,
}

/// The shadow of the one marked object of a room.
#[derive(Default)]
pub struct Shade {
    preview: Placed,
    solid: Placed,
    foothold: Placed,
    still_at: Option<(Vec3, f32)>,
    still_for: f32,
    solid_from: Option<(Vec3, f32)>,
    left_for: f32,
}

/// How far the light may tremble while it counts as still.
const STILL: f32 = 0.03;

fn moved(from: Option<(Vec3, f32)>, now: &Now, slack: f32) -> bool {
    from.is_none_or(|(light, angle)| {
        light.distance(now.light) > slack || (angle - now.angle).abs() > 0.01
    })
}

impl Shade {
    pub fn clear(&mut self, world: &mut World) {
        self.preview.clear(world);
        self.solid.clear(world);
        self.foothold.clear(world);
        *self = Self::default();
    }

    pub fn is_solid(&self) -> bool {
        !self.solid.shape.is_empty()
    }

    /// How near the shadow is to being solid, from 0 to 1.
    pub fn settled(&self, settle: f32) -> f32 {
        (self.still_for / settle.max(0.01)).min(1.0)
    }

    pub fn update(&mut self, world: &mut World, plane: &ShadowPlane, shape: Vec<Vec2>, now: &Now) {
        if !self.foothold.holds(now.feet, plane.y) {
            self.foothold.clear(world);
        }
        self.keep_or_let_go(world, plane, now);
        if !now.open {
            self.preview.clear(world);
            self.still_for = 0.0;
            self.still_at = None;
            return;
        }
        if moved(self.still_at, now, STILL) {
            self.still_at = Some((now.light, now.angle));
            self.still_for = 0.0;
        } else {
            self.still_for += now.seconds;
        }
        let current = self.is_solid() && !moved(self.solid_from, now, now.slack);
        if current {
            self.preview.clear(world);
        } else if self.still_for >= now.settle && !shape.is_empty() {
            self.let_go(world, plane, now.feet);
            self.preview.clear(world);
            self.solid = Placed::solid(world, shape, plane.y);
            self.solid_from = Some((now.light, now.angle));
            self.left_for = 0.0;
        } else if self.preview.shape != shape {
            self.preview.clear(world);
            self.preview = Placed::preview(world, shape, plane.y);
        }
    }

    fn keep_or_let_go(&mut self, world: &mut World, plane: &ShadowPlane, now: &Now) {
        if !self.is_solid() {
            return;
        }
        let left = moved(self.solid_from, now, now.slack);
        match now.rule {
            Rule::Lid if now.open && left => self.let_go(world, plane, now.feet),
            Rule::Lid => {}
            Rule::Time if now.open && !left => {
                self.left_for = 0.0;
                self.solid.fade(world, 1.0);
            }
            Rule::Time => {
                self.left_for += now.seconds;
                let left = 1.0 - self.left_for / now.stay.max(0.01);
                self.solid.fade(world, left.max(0.1));
                if left <= 0.0 && !self.solid.holds(now.feet, plane.y) {
                    self.solid.clear(world);
                }
            }
        }
    }

    /// Removes the solid shadow, except the part under someone who stands on it.
    fn let_go(&mut self, world: &mut World, plane: &ShadowPlane, feet: Vec3) {
        if self.solid.holds(feet, plane.y) && !self.foothold.holds(feet, plane.y) {
            let shape = crate::shadow::around(&self.solid.shape, feet, FOOTHOLD);
            if !shape.is_empty() {
                self.foothold = Placed::solid(world, shape, plane.y);
            }
        }
        self.solid.clear(world);
    }
}
