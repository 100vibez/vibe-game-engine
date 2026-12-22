//! Floor-plane shadow of the marked face of an upright post.
//! Receiver coordinates are metres across (x) and along (y) the crossing.
use glam::{Vec2, Vec3};

/// An authored post face at y=0 in receiver coordinates; height is above the floor.
#[derive(Copy, Clone, Debug)]
pub struct Post {
    pub marked: bool,
    pub height: f32,
    pub width: f32,
}

/// A trapezoid bounded by the rays through the sides of the post.
/// Its end may be clipped to the receiving plane on the far landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    pub start: f32,
    pub end: f32,
    pub left: [f32; 2],
    pub right: [f32; 2],
}

impl Path {
    /// Side coordinates at a given distance from the post.
    pub fn edges(self, distance: f32) -> (f32, f32) {
        let t = ((distance - self.start) / (self.end - self.start)).clamp(0.0, 1.0);
        let edge = |[a, b]: [f32; 2]| a + (b - a) * t;
        (edge(self.left), edge(self.right))
    }

    /// Is this floor position on the walkable surface?
    pub fn contains(self, point: Vec2) -> bool {
        let (left, right) = self.edges(point.y);
        (self.start..=self.end).contains(&point.y) && (left..=right).contains(&point.x)
    }

    /// Preserve just the strip actually supporting the player when the light moves.
    fn foothold(self, feet: Vec2) -> Self {
        let start = (feet.y - 0.34).max(self.start);
        let end = (feet.y + 0.34).min(self.end);
        let (a, b) = self.edges(start);
        let (c, d) = self.edges(end);
        Self {
            start,
            end,
            left: [a.max(feet.x - 0.34), c.max(feet.x - 0.34)],
            right: [b.min(feet.x + 0.34), d.min(feet.x + 0.34)],
        }
    }
}

/// Project the marked face onto the floor. The light is (across, height, along).
pub fn project(post: Post, light: Vec3, receiver_end: f32) -> Option<Path> {
    let distance = -light.z;
    if !post.marked
        || distance <= 0.0
        || light.y <= 0.0
        || post.height <= 0.0
        || post.width <= 0.0
        || receiver_end <= 0.0
    {
        return None;
    }
    let end = if post.height >= light.y {
        receiver_end
    } else {
        (distance * post.height / (light.y - post.height)).min(receiver_end)
    };
    let side = |x: f32| [x, x + (x - light.x) * end / distance];
    Some(Path {
        start: 0.0,
        end,
        left: side(-post.width / 2.0),
        right: side(post.width / 2.0),
    })
}

/// A still open light makes a solid; closing the lid freezes it until it is opened elsewhere.
#[derive(Debug, Default)]
pub struct Shadow {
    anchor: Option<Vec3>,
    still: f32,
    solid: Option<Path>,
    footing: Option<Path>,
}

impl Shadow {
    /// Advance the rule. Supply feet only when supported on the receiver plane.
    pub fn update(
        &mut self,
        open: bool,
        light: Vec3,
        preview: Option<Path>,
        feet: Option<Vec2>,
        seconds: f32,
    ) {
        self.footing = self.footing.filter(|p| feet.is_some_and(|f| p.contains(f)));
        if !open {
            return;
        }
        if self.anchor.is_none_or(|old| old.distance(light) > 0.002)
            || preview != self.solid && self.solid.is_some()
        {
            if let Some((path, foot)) = self.solid.take().zip(feet).filter(|(p, f)| p.contains(*f))
            {
                self.footing = Some(path.foothold(foot));
            }
            self.anchor = Some(light);
            self.still = 0.0;
            return;
        }
        self.still += seconds.max(0.0);
        if self.still >= 0.25 {
            self.solid = preview;
        }
    }

    /// Solid path and any remaining footprint, for both collision and drawing.
    pub fn surfaces(&self) -> impl Iterator<Item = Path> {
        self.solid.into_iter().chain(self.footing)
    }
}
