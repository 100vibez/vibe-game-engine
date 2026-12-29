//! Keeps the blocks around the camera.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use glam::Vec3;

use super::block::BRIGHTNESS;
use super::makers::{make_at_once, Job, Makers};
use super::{BlockPlace, Detail, Occluders, OpenBlock, Window};

/// The cosine of the angle, a degree, by which the sun turns before the blocks are made again.
const SAME_SUN: f32 = 0.999_848;

/// How far the camera can go in a frame, in metres. Farther is a cut to another place.
const CUT: f32 = 16.0;

/// The same in the frame after a wait. That was a long frame, in which a fast car goes farther: the
/// clock tells of 250 ms at the most, which are 64 m at 920 km/h. Else each wait would be the reason
/// for the next one.
const CUT_AFTER_WAIT: f32 = 64.0;

/// How near to the camera the widest cells have to be known, in metres to the side and up or down.
/// While the camera drives, blocks come in at more than 80 m to the side and 20 m up or down.
const NEAR: Vec3 = Vec3::new(32.0, 16.0, 32.0);

/// The same for the next narrower cells after a cut.
const ROOM: Vec3 = Vec3::splat(8.0);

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
    /// Whether the camera has cut to another place, or was nowhere before.
    has_cut: bool,
    /// Whether the last picture waited for blocks.
    has_waited: bool,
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
            has_cut: true,
            has_waited: false,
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
        let far = if self.has_waited { CUT_AFTER_WAIT } else { CUT };
        self.has_cut |= eye.distance(self.eye) > far;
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

    /// The blocks that have to be there before the next picture. Where the widest cells are missing,
    /// a place has the light of the full sky.
    ///
    /// At the start and after a cut of the camera these are all of the widest, and around the camera
    /// the next narrower ones too, because a cell of 4 m is too wide for a room. Else they are the
    /// widest near the camera, which are only missing if it is faster than the threads.
    fn needed(&self) -> HashSet<BlockPlace> {
        let is_near = |block: &BlockPlace, reach: Vec3| {
            let low = block.number.as_vec3() * block.size();
            let nearest = self.eye.clamp(low, low + block.size());
            (nearest - self.eye).abs().cmple(reach).all()
        };
        let blocks = |window: usize| {
            self.windows
                .get(window)
                .into_iter()
                .flat_map(Window::blocks)
        };
        if !self.has_cut {
            return blocks(0).filter(|block| is_near(block, NEAR)).collect();
        }
        let narrower = blocks(1).filter(|block| is_near(block, ROOM));
        blocks(0).chain(narrower).collect()
    }

    /// Whether the next picture has to wait for blocks ([`Self::wait`]).
    pub fn must_wait(&self) -> bool {
        self.needed().iter().any(|block| !self.is_ready(*block))
    }

    /// Takes another scene. `changed` are the corners of the boxes in which something came, went
    /// or changed; a block that none of them can shade stays as it is. An old block is shown until
    /// the new one is there.
    pub fn take_scene(&mut self, occluders: Arc<Occluders>, changed: &[[Vec3; 2]]) {
        self.occluders = Some(occluders);
        self.scene += 1;
        for (block, known) in &mut self.known {
            let [from, to] = block.depends_on(self.to_sun);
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
        self.has_cut = false;
        self.has_waited = false;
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

    /// Makes the blocks without which a picture has the light of the full sky in the shade. All
    /// cores make them, because the frame has nothing else to do.
    pub fn wait(&mut self) -> Vec<OpenBlock> {
        let needed = self.needed();
        let reason = if self.has_cut {
            "after a cut of the camera"
        } else {
            "because the camera is faster than the threads"
        };
        // Nothing is asked for before these are made, so that no thread makes one of them alone.
        self.is_changed = false;
        let mut new = self.update();
        let missing = needed.into_iter().filter(|block| !self.is_ready(*block));
        let missing: Vec<_> = missing.filter_map(|block| self.job(block)).collect();
        log::debug!("The picture waits for {} blocks, {reason}", missing.len());
        for (scene, block) in make_at_once(&missing) {
            new.extend(self.accept(scene, block));
        }
        // The threads do not make them once more.
        self.ask();
        self.has_waited = true;
        new
    }

    /// What it takes to make a block, once there is a scene.
    fn job(&self, place: BlockPlace) -> Option<Job> {
        Some(Job {
            place,
            scene: self.scene,
            occluders: Arc::clone(self.occluders.as_ref()?),
            to_sun: self.to_sun,
            detail: self.detail,
        })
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
        let jobs = missing.into_iter().filter_map(|(place, _)| self.job(place));
        self.makers.ask(jobs.collect());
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

    // REQ-RND-156, criterion 5
    #[test]
    fn req_rnd_156_a_picture_waits_for_the_widest_cells_after_a_cut_and_not_on_a_drive() {
        let mut keeper = Keeper::new(&[2, 4], Detail::Coarse);
        keeper.follow(Vec3::Y);
        keeper.take_scene(roof(0.0), &[]);
        assert!(keeper.must_wait(), "nothing is there at the start");
        let is_whole = |keeper: &Keeper| {
            let mut blocks = keeper.windows[0].blocks();
            blocks.all(|block| keeper.is_ready(block))
        };
        for eye in [Vec3::Y, Vec3::X * 1000.0, Vec3::X * 1070.0, Vec3::Y * 90.0] {
            keeper.follow(eye);
            assert!(!is_whole(&keeper) && keeper.must_wait(), "a cut to {eye}");
            keeper.wait();
            assert!(is_whole(&keeper) && !keeper.must_wait());
        }
        // 72 km/h and up a hill, with threads that are 2 s late.
        let mut eye = keeper.eye;
        let mut late = std::collections::VecDeque::new();
        for frame in 0..1800 {
            eye += Vec3::new(20.0, 2.0, 5.0) / 60.0;
            keeper.follow(eye);
            assert!(!keeper.must_wait(), "in frame {frame}");
            late.push_back(keeper.windows[0].blocks().collect::<Vec<_>>());
            if late.len() < 120 {
                continue;
            }
            let done = late.pop_front().unwrap_or_default();
            keeper
                .known
                .iter_mut()
                .filter(|(block, _)| done.contains(block))
                .for_each(|(_, known)| known.made_for = Some(1));
        }
    }

    // REQ-RND-156, criterion 5
    #[test]
    fn req_rnd_156_another_camera_of_the_same_car_and_a_long_frame_are_no_cuts() {
        let mut keeper = Keeper::new(&[1, 2, 4], Detail::Coarse);
        let chase = Vec3::new(3.0, 3.0, 8.0);
        keeper.follow(chase);
        keeper.take_scene(roof(0.0), &[]);
        keeper.wait();
        // Behind the car, on its bonnet and in its cabin, in turns.
        for eye in [Vec3::Y, Vec3::new(3.0, 1.0, -2.0), chase, Vec3::Y, chase] {
            keeper.follow(eye);
            assert!(!keeper.must_wait(), "the camera at {eye}");
            keeper.update();
        }
        // A cut to a car with 300 km/h, whose next frames are as long as the clock allows.
        let mut eye = Vec3::X * 500.0;
        keeper.follow(eye);
        assert!(keeper.must_wait());
        keeper.wait();
        eye.x += 83.3 * 0.25;
        keeper.follow(eye);
        assert!(!keeper.must_wait(), "a long frame is taken for a cut");
        // Another cut right after the first is one.
        keeper.wait();
        keeper.follow(eye + Vec3::X * 300.0);
        assert!(keeper.must_wait());
    }

    /// One of the eight corners of a box.
    fn corner([low, high]: [Vec3; 2], bits: usize) -> Vec3 {
        let side = |axis: usize| [low[axis], high[axis]][bits >> axis & 1];
        Vec3::new(side(0), side(1), side(2))
    }

    /// The sides of boxes.
    fn boxes(all: &[[Vec3; 2]]) -> Arc<Occluders> {
        let sides = all.iter().flat_map(|one| {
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
                corners: corners.map(|bits| corner(*one, bits)),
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
