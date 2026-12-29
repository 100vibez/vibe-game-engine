//! Keeps the blocks around the camera.

use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec3;

use super::block::BRIGHTNESS;
use super::makers::{Job, Makers};
use super::{BlockPlace, Detail, Occluders, OpenBlock, Window, REACH};

/// The cosine of the angle, a degree, by which the sun turns before the blocks are made again.
const SAME_SUN: f32 = 0.999_848;

/// What is known of a block in a window.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Known {
    /// The state of the scene for which it was made. `None` before it is there.
    made_for: Option<u64>,
    /// The state of the scene for which it is asked, if that is a newer one.
    asked_for: Option<u64>,
    /// The light of the sun that comes back in it ([`OpenBlock::colour`]).
    colour: Vec3,
}

/// The blocks around the camera, in windows of cells of several sizes.
pub(crate) struct Keeper {
    /// The widest first, because it stands in for the others while they are made.
    windows: Vec<Window>,
    detail: Detail,
    known: HashMap<BlockPlace, Known>,
    makers: Makers,
    /// The things of the scene, once it has any.
    occluders: Option<Arc<Occluders>>,
    /// The direction to the sun that the blocks are made for.
    to_sun: Option<Vec3>,
    /// Counts the states of the scene.
    scene: u64,
    eye: Vec3,
    /// Whether the jobs are other ones than the makers have.
    is_changed: bool,
}

impl Keeper {
    /// Windows with cells of a quarter of a metre that is `doubled` so often.
    pub fn new(doubled: &[u32], detail: Detail) -> Self {
        let mut doubled = doubled.to_vec();
        doubled.sort_unstable_by(|a, b| b.cmp(a));
        Self {
            windows: doubled.into_iter().map(Window::new).collect(),
            detail,
            known: HashMap::new(),
            makers: Makers::new(),
            occluders: None,
            to_sun: None,
            scene: 0,
            eye: Vec3::ZERO,
            is_changed: false,
        }
    }

    pub fn detail(&self) -> Detail {
        self.detail
    }

    /// The windows, the narrowest first.
    pub fn windows(&self) -> impl Iterator<Item = &Window> {
        self.windows.iter().rev()
    }

    /// Whether a block is there, if only for an older state of the scene.
    pub fn is_ready(&self, block: BlockPlace) -> bool {
        self.known
            .get(&block)
            .is_some_and(|known| known.made_for.is_some())
    }

    /// The colour of the light of the sun that comes back around the camera, with a brightness of
    /// 1. It is one for all cells.
    pub fn sunlit(&self) -> Vec3 {
        let all: Vec3 = self.known.values().map(|known| known.colour).sum();
        all / all.dot(BRIGHTNESS).max(1e-6)
    }

    /// Whether every block is there for the scene as it is.
    pub fn rests(&self) -> bool {
        self.known.values().all(|known| known.asked_for.is_none())
    }

    /// Moves the windows with the camera.
    pub fn follow(&mut self, eye: Vec3) {
        self.eye = eye;
        for window in &mut self.windows {
            for block in window.follow(eye) {
                let new = Known {
                    made_for: None,
                    asked_for: Some(self.scene),
                    colour: Vec3::ZERO,
                };
                self.known.insert(block, new);
                self.is_changed = true;
            }
        }
        let windows = &self.windows;
        let is_kept = |block: &BlockPlace| windows.iter().any(|window| window.has(*block));
        self.known.retain(|block, _| is_kept(block));
    }

    /// Takes another scene. `changed` are the corners of the boxes in which something came, went
    /// or changed; a block that none of them can shade stays as it is. An old block is shown until
    /// the new one is there.
    pub fn take_scene(&mut self, occluders: Arc<Occluders>, changed: &[[Vec3; 2]]) {
        self.occluders = Some(occluders);
        self.scene += 1;
        for (block, known) in &mut self.known {
            let from = block.number.as_vec3() * block.size() - REACH;
            let to = from + block.size() + 2.0 * REACH;
            let is_near = |[low, high]: &[Vec3; 2]| low.cmple(to).all() && high.cmpge(from).all();
            if known.made_for.is_none() || changed.iter().any(is_near) {
                known.asked_for = Some(self.scene);
            }
        }
        self.is_changed = true;
    }

    /// Takes the direction to the sun. All blocks are made again when it has turned by more than a
    /// degree, or came or went.
    pub fn take_sun(&mut self, to_sun: Option<Vec3>) {
        let stays = match (self.to_sun, to_sun) {
            (Some(before), Some(now)) => before.dot(now) > SAME_SUN,
            (before, now) => before == now,
        };
        if stays {
            return;
        }
        self.to_sun = to_sun;
        self.scene += 1;
        for known in self.known.values_mut() {
            known.asked_for = Some(self.scene);
        }
        self.is_changed = true;
    }

    /// Takes the blocks that were made, and gives the makers what is still missing.
    pub fn update(&mut self) -> Vec<OpenBlock> {
        let done: Vec<_> = self.makers.take().collect();
        let mut new = Vec::new();
        for (scene, block) in done {
            new.extend(self.accept(scene, block));
        }
        if std::mem::take(&mut self.is_changed) {
            self.ask();
        }
        new
    }

    /// Waits for the widest cells, so that the first picture of a scene has its shade. They are
    /// the first that are made.
    pub fn wait_for_widest(&mut self) -> Vec<OpenBlock> {
        let mut new = self.update();
        let widest = self.windows.first().cloned();
        let blocks = || widest.iter().flat_map(Window::blocks);
        while self.occluders.is_some() && !blocks().all(|block| self.is_ready(block)) {
            let Some((scene, block)) = self.makers.wait() else {
                break;
            };
            new.extend(self.accept(scene, block));
        }
        new
    }

    /// A block that is still wanted and newer than the one there.
    fn accept(&mut self, scene: u64, block: OpenBlock) -> Option<OpenBlock> {
        let known = self.known.get_mut(&block.place)?;
        if known.made_for.is_some_and(|made_for| made_for >= scene) {
            return None;
        }
        known.made_for = Some(scene);
        known.colour = block.colour;
        if known.asked_for.is_some_and(|asked_for| asked_for <= scene) {
            known.asked_for = None;
        }
        Some(block)
    }

    /// Asks for all that is missing: what has no block yet before what has an old one, wide cells
    /// before narrow ones, and near before far.
    fn ask(&self) {
        let Some(occluders) = &self.occluders else {
            return;
        };
        let missing = self
            .known
            .iter()
            .filter(|(_, known)| known.asked_for.is_some());
        let mut missing: Vec<_> = missing.map(|(block, known)| (*block, *known)).collect();
        let far = |block: &BlockPlace| {
            let middle = (block.number.as_vec3() + 0.5) * block.size();
            middle.distance_squared(self.eye)
        };
        missing.sort_by(|(a, known_a), (b, known_b)| {
            let first = known_a.made_for.is_some().cmp(&known_b.made_for.is_some());
            let wide = b.doubled.cmp(&a.doubled);
            first.then(wide).then(far(a).total_cmp(&far(b)))
        });
        let job = |(place, _)| Job {
            place,
            scene: self.scene,
            occluders: Arc::clone(occluders),
            to_sun: self.to_sun,
            detail: self.detail,
        };
        self.makers.ask(missing.into_iter().map(job).collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky_openness::Occluder;

    fn roof(x: f32) -> Arc<Occluders> {
        let at = |a: f32, b: f32| Vec3::new(x + a, 6.0, b);
        let halves = [
            [at(-9.0, -9.0), at(9.0, -9.0), at(9.0, 9.0)],
            [at(-9.0, -9.0), at(9.0, 9.0), at(-9.0, 9.0)],
        ];
        let halves = halves.map(|corners| Occluder {
            corners,
            cover: 1.0,
        });
        Arc::new(Occluders::new(halves))
    }

    /// Waits until all is made. Returns the blocks in the order in which they came.
    fn made(keeper: &mut Keeper) -> Vec<OpenBlock> {
        let mut all = keeper.update();
        while !keeper.rests() {
            let (scene, block) = keeper.makers.wait().expect("a maker");
            all.extend(keeper.accept(scene, block));
        }
        all
    }

    // REQ-RND-156, criterion 5
    #[test]
    fn req_rnd_156_wide_blocks_come_first_and_a_change_makes_only_what_it_can_shade() {
        let mut keeper = Keeper::new(&[2, 4], Detail::Coarse);
        keeper.follow(Vec3::Y);
        // Without a scene nothing is known, and nothing is made.
        assert!(keeper.update().is_empty() && !keeper.rests());
        keeper.take_scene(roof(0.0), &[]);
        let all = made(&mut keeper);
        assert_eq!(all.len(), 64);
        let last_wide = all.iter().rposition(|block| block.place.doubled == 4);
        // The makers end in another order than they begin, by a few blocks.
        assert!(last_wide.is_some_and(|last| last < 40), "{last_wide:?}");
        assert!(all.iter().all(|block| keeper.is_ready(block.place)));

        // Something 200 m to the side changes nothing within 32 m of the camera.
        let far = [Vec3::new(195.0, 0.0, -5.0), Vec3::new(205.0, 5.0, 5.0)];
        keeper.take_scene(roof(0.0), &[far]);
        let again = made(&mut keeper);
        assert!(!again.is_empty() && again.iter().all(|block| block.place.doubled == 4));

        // A block that is made again is shown as it was until then.
        let near = [Vec3::splat(-9.0), Vec3::splat(9.0)];
        keeper.take_scene(roof(3.0), &[near]);
        assert!(!keeper.rests() && all.iter().all(|block| keeper.is_ready(block.place)));
        assert_eq!(made(&mut keeper).len(), 64);
    }

    /// The sides of boxes.
    fn boxes(all: &[[Vec3; 2]]) -> Arc<Occluders> {
        let sides = all.iter().flat_map(|[low, high]| {
            let corner = move |bits: usize| {
                let side = |axis: usize| [low[axis], high[axis]][bits >> axis & 1];
                Vec3::new(side(0), side(1), side(2))
            };
            let sides = [
                [0, 4, 6, 2],
                [1, 3, 7, 5],
                [0, 1, 5, 4],
                [2, 6, 7, 3],
                [0, 2, 3, 1],
                [4, 5, 7, 6],
            ];
            let halves = sides
                .into_iter()
                .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]]);
            halves.map(move |corners| Occluder {
                corners: corners.map(corner),
                cover: 1.0,
            })
        });
        Arc::new(Occluders::new(sides))
    }

    // REQ-RND-156, criterion 8
    #[test]
    fn req_rnd_156_what_shades_a_wall_that_a_block_sees_makes_the_block_again() {
        let wall = [Vec3::new(13.0, 95.0, -4.0), Vec3::new(14.0, 105.0, 5.0)];
        // 139 m above the block, on the way of the sun to the wall.
        let shade = [Vec3::new(-48.0, 155.0, -6.0), Vec3::new(-36.0, 156.0, 6.0)];
        let to_sun = Vec3::new(-1.0, 1.0, 0.0).normalize();
        let mut keeper = Keeper::new(&[2], Detail::Coarse);
        keeper.take_sun(Some(to_sun));
        keeper.follow(Vec3::splat(8.0));
        keeper.take_scene(boxes(&[wall]), &[]);
        let place = BlockPlace {
            number: glam::IVec3::ZERO,
            doubled: 2,
        };
        let of_place = |all: Vec<OpenBlock>| all.into_iter().rfind(|block| block.place == place);
        let before = of_place(made(&mut keeper)).expect("the block");

        let both = boxes(&[wall, shade]);
        let fresh = OpenBlock::new(place, &both, Some(to_sun), Detail::Coarse);
        assert_ne!(before.lit, fresh.lit, "the shade changes nothing");
        keeper.take_scene(both, &[shade]);
        let after = of_place(made(&mut keeper)).unwrap_or(before);
        let wrong = after.lit.iter().zip(&fresh.lit).filter(|(a, b)| a != b);
        assert_eq!(wrong.count(), 0, "cells with the light of before");
    }

    #[test]
    fn a_block_that_the_camera_has_left_is_not_taken() {
        let mut keeper = Keeper::new(&[2], Detail::Coarse);
        keeper.follow(Vec3::ZERO);
        keeper.take_scene(roof(0.0), &[]);
        let first = made(&mut keeper).remove(0);
        keeper.follow(Vec3::X * 1000.0);
        assert!(!keeper.is_ready(first.place));
        assert_eq!(keeper.accept(9, first), None);
    }
}
