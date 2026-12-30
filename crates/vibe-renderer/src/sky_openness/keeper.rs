//! Keeps the blocks around the camera.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use glam::Vec3;

use super::block::BRIGHTNESS;
use super::makers::{make_at_once, Job, Makers};
use super::stand_in::Widest;
use super::{BlockPlace, Detail, Occluders, OpenBlock, Window};

/// The cosine of the angle, a degree, by which the sun turns before the blocks are made again.
const SAME_SUN: f32 = 0.999_848;

/// How far the camera can go in a frame, in metres. Farther is a cut to another place.
const CUT: f32 = 16.0;

/// The same in the frame after a wait. That was a long frame, in which a fast car goes farther: the
/// clock tells of 250 ms at the most, which are 64 m at 920 km/h. Else each wait would be the reason
/// for the next one.
const CUT_AFTER_WAIT: f32 = 64.0;

/// How near to the camera the widest cells have to be known at the levels that wait on a drive, in
/// metres to the side and up or down.
const NEAR: Vec3 = Vec3::new(32.0, 16.0, 32.0);

/// How near to the camera the next narrower cells have to be known after a cut, in metres.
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
    /// The widest blocks, and what stands in for them.
    widest: Widest,
    makers: Makers,
    /// The things of the scene, once it has any.
    occluders: Option<Arc<Occluders>>,
    /// The direction to the sun that the blocks are made for.
    to_sun: Option<Vec3>,
    /// Counts the states of the scene.
    scene: u64,
    /// The state of the scene at the last cut of the camera.
    scene_of_cut: u64,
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
            widest: Widest::default(),
            makers: Makers::new(),
            occluders: None,
            to_sun: None,
            scene: 0,
            scene_of_cut: 0,
            eye: Vec3::ZERO,
            has_cut: true,
            has_waited: false,
            is_changed: false,
        }
    }

    pub fn detail(&self) -> Detail {
        self.detail
    }

    /// Makes so many blocks in each frame and none beside it ([`Makers::pace`]).
    pub fn pace(&mut self, blocks: Option<f32>) {
        self.makers.pace(blocks);
    }

    /// The windows, the narrowest first.
    pub fn windows(&self) -> impl Iterator<Item = &Window> {
        self.windows.iter().rev()
    }

    /// Whether a block is there, if only for an older state of the scene. After a cut of the camera
    /// one for an older state is not kept.
    pub fn is_ready(&self, block: BlockPlace) -> bool {
        self.known
            .get(&block)
            .is_some_and(|known| known.made_for.is_some())
    }

    /// Whether there are cells to show for a block: its own, or for one of the widest those of
    /// another.
    pub fn is_shown(&self, block: BlockPlace) -> bool {
        self.is_ready(block) || self.widest.has(block)
    }

    /// Whether a block has the widest cells. Behind them is only the full sky.
    pub fn is_widest(&self, block: BlockPlace) -> bool {
        self.windows.first().is_some_and(|window| window.has(block))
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
        self.forget_after_cut();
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

    /// Whether the camera has cut to another place since the last picture.
    pub fn has_cut(&self) -> bool {
        self.has_cut
    }

    /// After a cut, forgets the blocks that were made for an older state of the scene, if something
    /// in it has changed them. On a drive such a block is shown until the new one is there. After a
    /// cut it can be that of a place where a room has come since, which would have the full sky.
    fn forget_after_cut(&mut self) {
        if !self.has_cut {
            return;
        }
        self.scene_of_cut = self.scene;
        let outdated = self.known.values_mut();
        for known in outdated.filter(|known| known.asked_for.is_some()) {
            known.made_for = None;
        }
    }

    /// The blocks that have to be there before the next picture.
    ///
    /// At the start and after a cut of the camera these are all of the widest, and around the camera
    /// the next narrower ones too, because a cell of 4 m is too wide for a room. On a drive
    /// other cells stand in for the widest that are missing ([`Widest`]), and only the finest detail
    /// waits for those near the camera ([`Detail::waits_on_a_drive`]).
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
        if !self.has_cut && !self.detail.waits_on_a_drive() {
            return HashSet::new();
        }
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
        self.forget_after_cut();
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
        self.forget_after_cut();
        self.is_changed = true;
    }

    /// Takes the blocks that were made, and gives the makers what is still missing. Returns what is
    /// new to show.
    pub fn update(&mut self) -> Vec<OpenBlock> {
        let mut new = self.receive();
        if let Some(window) = self.windows.first() {
            new.extend(self.widest.follow(window));
        }
        new
    }

    fn receive(&mut self) -> Vec<OpenBlock> {
        self.has_cut = false;
        self.has_waited = false;
        let mut new = Vec::new();
        for (scene, block) in self.makers.take() {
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
        let mut new = self.receive();
        let missing = needed.into_iter().filter(|block| !self.is_ready(*block));
        let missing: Vec<_> = missing.filter_map(|block| self.job(block)).collect();
        log::debug!("The picture waits for {} blocks, {reason}", missing.len());
        for (scene, block) in make_at_once(&missing) {
            new.extend(self.accept(scene, block));
        }
        if let Some(window) = self.windows.first() {
            new.extend(self.widest.follow(window));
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

    /// A block that is still wanted and newer than the one there. One that was begun before a cut of
    /// the camera is not taken if the scene has changed it since.
    fn accept(&mut self, scene: u64, block: OpenBlock) -> Option<OpenBlock> {
        let known = self.known.get_mut(&block.place)?;
        if known.made_for.is_some_and(|made_for| made_for >= scene) {
            return None;
        }
        let is_outdated = known.asked_for.is_some_and(|asked_for| asked_for > scene);
        if is_outdated && scene < self.scene_of_cut {
            return None;
        }
        known.made_for = Some(scene);
        known.colour = block.colour;
        if known.asked_for.is_some_and(|asked_for| asked_for <= scene) {
            known.asked_for = None;
        }
        if self.is_widest(block.place) {
            self.widest.take(block.clone());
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
mod tests;
