//! Lamps and suns that changed are measured in layers of their own (REQ-RND-143, ADR-0213).
//!
//! The probes keep the light at rest, and beside it the light of what changed since, as a
//! difference: a lamp that went off is a lamp whose light is less than nothing. The picture is
//! the sum. So a change does not begin the light of the whole scene again, and its noise is that
//! of the change alone. After enough rounds a layer goes into the light at rest.
//!
//! This is the list of lights: which ones the light at rest was measured with, and which ones each
//! layer has. `rest` and all layers together are always the lights as they are.

use super::transition::ProbeGrids;
use crate::light_uniform::{LampUniform, Lighting};

mod entries;
#[cfg(test)]
mod tests;

use entries::{add, alike, angle, is_dark, is_sun, minus, of_frame, same_place};

/// The layers (`LAYERS`, `probe_turns.wgsl`).
pub(crate) const LAYERS: usize = 5;
/// The layer that waits to go into the light at rest.
const LEAVING: usize = 0;
/// The layers of changes that stay.
const STEADY: std::ops::Range<usize> = 1..3;
/// The layers of what moves: the lamps, and the suns.
const MOVING: [(usize, bool); 2] = [(3, false), (4, true)];
/// Frames for which a light counts as moving after it changed last.
const MOVES: u32 = 8;
/// How far a sun turns until what it changed becomes a change that stays, in degrees.
const SUN_STEP: f32 = 0.5;
/// Frames in which changes come into the same layer.
const TOGETHER: u32 = 2;
/// Lights that may change or move at the same time. With more, all light is measured anew.
const MOST_CHANGES: usize = 64;
/// While layers are measured, a probe of the grid has its turn as often as this, when probes at
/// the surfaces around the camera give the picture its light.
pub(crate) const GRID_EVERY: u32 = 4;
/// Steps of a frame at most (`steps`, `probe_common.wgsl`).
pub(crate) const MOST_STEPS: usize = 12;

/// What the GPU does with the layers before it measures (`merge`, `probe_layers.wgsl`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// A layer is added to another. If that was not in use, it takes over the rounds.
    Add {
        from: usize,
        to: usize,
        in_use: bool,
    },
    /// A layer is added to the light at rest.
    Fold { from: usize },
    /// The average of a layer begins again, from the light that it had last.
    BeginAgain { layer: usize },
    /// Probes whose light at rest changed noticeably measure it once more.
    Renew,
}

impl Step {
    fn row(self) -> [u32; 4] {
        match self {
            Self::Add { from, to, in_use } => [1, from as u32, to as u32, u32::from(in_use)],
            Self::Fold { from } => [2, from as u32, 0, 0],
            Self::BeginAgain { layer } => [3, layer as u32, 0, 0],
            Self::Renew => [4, 0, 0, 0],
        }
    }
}

#[derive(Debug, Default, Clone)]
struct Layer {
    lights: Vec<LampUniform>,
    active: bool,
    /// The frame in which it began.
    born: u32,
    /// How often its probes were measured since.
    rounds: f32,
}

/// What went into the light at rest in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Folded {
    /// Nothing, or other layers are still measured.
    No,
    /// The last layer. `lost` is whether light can have been taken away since the last time.
    All { lost: bool },
}

/// A light of the scene, as the frame before had it.
#[derive(Debug, Clone, Copy)]
struct Known {
    light: LampUniform,
    /// Frames since it changed.
    since: u32,
    /// While it moves: what the other layers have of it, and its own layer takes away.
    base: Option<LampUniform>,
}

/// The lights at rest and in layers.
#[derive(Debug, Default)]
pub(crate) struct Layers {
    rest: Vec<LampUniform>,
    layers: [Layer; LAYERS],
    /// The lights of the frame before, `None` until there was one.
    known: Option<Vec<Known>>,
    steps: Vec<Step>,
    /// Another number after each change.
    change: u32,
    frame: u32,
    lost: bool,
    /// Another number after each scene of the rays that was taken for a change.
    scene: u32,
    /// Whether the light at rest is that of an older scene of the rays. The change from it to the
    /// scene as it is now is in the layer that leaves.
    spans: bool,
    /// Whether a scene arrived in this frame that is a change.
    takes_scene: bool,
    /// Whether the GPU has the lights of all lists.
    listed: bool,
}

impl Layers {
    /// Whether they know the lights of a frame before.
    pub fn has_begun(&self) -> bool {
        self.known.is_some()
    }

    /// Whether a layer is measured.
    pub fn active(&self) -> bool {
        self.layers.iter().any(|layer| layer.active)
    }

    /// Forgets all lights, with the probes. Those of the next frame are the light at rest.
    pub fn forget(&mut self) {
        *self = Self {
            change: self.change + 1,
            scene: self.scene,
            ..Self::default()
        };
    }

    /// Whether the light at rest is that of an older scene of the rays.
    pub fn spans(&self) -> bool {
        self.spans
    }

    /// Takes the scene of the rays that arrived in this frame for a change, before
    /// [`Self::next_frame`]. The light at rest stays that of the scene before.
    pub fn take_scene(&mut self) {
        self.takes_scene = true;
    }

    /// The change to another scene of the rays is measured in the layer that leaves, together with
    /// the lights that changed until now. A second scene goes on from the average of the first.
    fn span_scenes(&mut self) {
        for steady in STEADY {
            if self.layers[steady].active {
                self.merge(steady, LEAVING);
            }
        }
        (self.scene, self.change) = (self.scene + 1, self.change + 1);
        (self.spans, self.listed) = (true, false);
        let leaving = &mut self.layers[LEAVING];
        (leaving.active, leaving.rounds, leaving.born) = (true, 0.0, self.frame);
    }

    /// Goes on by a frame with its `light`. A layer has arrived after `enough` rounds.
    ///
    /// Returns whether the layers followed. When too much changed at once, all light has to be
    /// measured anew ([`Self::give_up`]).
    pub fn next_frame(&mut self, light: &Lighting, enough: f32) -> bool {
        self.steps.clear();
        self.frame += 1;
        let takes_scene = std::mem::take(&mut self.takes_scene);
        let mut now = of_frame(light);
        let Some(mut known) = self.known.take() else {
            self.know(now);
            return true;
        };
        let most = now.len().max(known.len());
        now.resize(most, bytemuck::Zeroable::zeroed());
        known.resize(most, Known::at_rest(bytemuck::Zeroable::zeroed()));
        let changed = |(known, now): &(&Known, &LampUniform)| {
            known.base.is_some() || !alike(&known.light, now)
        };
        if known.iter().zip(&now).filter(changed).count() > MOST_CHANGES {
            self.give_up();
            self.know(now);
            return false;
        }
        if takes_scene {
            self.span_scenes();
        }
        for (known, now) in known.iter_mut().zip(&mut now) {
            self.follow(known, now);
        }
        for (layer, suns) in MOVING {
            self.move_on(layer, suns, &mut known, &now);
        }
        let arrived = |layer: &Layer| layer.active && layer.rounds >= enough;
        for steady in STEADY {
            if arrived(&self.layers[steady]) && !self.layers[LEAVING].active {
                self.merge(steady, LEAVING);
            }
        }
        for (known, now) in known.iter_mut().zip(now) {
            known.light = now;
        }
        self.known = Some(known);
        true
    }

    /// Takes the lights `now` for those at rest.
    fn know(&mut self, now: Vec<LampUniform>) {
        self.listed = false;
        self.rest = now
            .iter()
            .filter(|light| !is_dark(light))
            .copied()
            .collect();
        self.known = Some(now.into_iter().map(Known::at_rest).collect());
    }

    /// Puts a light that changed into a layer.
    fn follow(&mut self, known: &mut Known, now: &mut LampUniform) {
        known.since = known.since.saturating_add(1);
        if alike(&known.light, now) {
            // Without what the exposure rounded, so that it is found again in the lists.
            *now = known.light;
            return;
        }
        let moves = known.since <= MOVES;
        known.since = 0;
        if let Some(base) = known.base {
            if !is_dark(&base) && !is_sun(&base) && !same_place(&base, now) {
                // A lamp that only flickered until now is carried away.
                (self.change, self.listed) = (self.change + 1, false);
                let steady = self.steady();
                add(&mut self.layers[steady].lights, minus(&base));
                known.base = Some(bytemuck::Zeroable::zeroed());
            }
            return;
        }
        (self.change, self.listed) = (self.change + 1, false);
        if moves && (is_sun(now) || same_place(&known.light, now)) {
            // Its own layer has the difference: of a lamp that flickers that of the strength, and
            // of a sun that of two places that lie close together.
            known.base = Some(known.light);
            return;
        }
        let steady = self.steady();
        let lights = &mut self.layers[steady].lights;
        add(lights, minus(&known.light));
        if moves {
            known.base = Some(bytemuck::Zeroable::zeroed());
        } else {
            add(lights, *now);
        }
    }

    /// The layer for a change that stays: the one of this moment, or a free one. When both are in
    /// use, the older one leaves.
    fn steady(&mut self) -> usize {
        let is_of_now = |layer: &Layer| layer.active && self.frame - layer.born <= TOGETHER;
        if let Some(layer) = STEADY.clone().find(|i| is_of_now(&self.layers[*i])) {
            let again = Step::BeginAgain { layer };
            if !self.steps.contains(&again) {
                self.steps.push(again);
            }
            return layer;
        }
        let free = STEADY.clone().find(|i| !self.layers[*i].active);
        let layer = free.unwrap_or_else(|| {
            let older = STEADY.min_by_key(|i| self.layers[*i].born);
            let older = older.unwrap_or(STEADY.start);
            self.merge(older, LEAVING);
            older
        });
        self.layers[layer] = Layer {
            active: true,
            born: self.frame,
            ..Layer::default()
        };
        layer
    }

    fn merge(&mut self, from: usize, to: usize) {
        self.listed = false;
        let source = std::mem::take(&mut self.layers[from]);
        let target = &mut self.layers[to];
        let in_use = target.active;
        self.steps.push(Step::Add { from, to, in_use });
        for light in source.lights {
            add(&mut target.lights, light);
        }
        target.rounds = if in_use {
            target.rounds.min(source.rounds)
        } else {
            source.rounds
        };
        (target.active, target.born) = (true, source.born);
    }

    /// Brings the layer of the moving lamps or `suns` up to date. When all of them stand still, or
    /// a sun has turned far, what the layer has becomes a change that stays.
    fn move_on(&mut self, layer: usize, suns: bool, known: &mut [Known], now: &[LampUniform]) {
        let mut mine: Vec<_> = known
            .iter_mut()
            .zip(now)
            .filter(|(known, now)| known.base.is_some() && is_sun(now) == suns)
            .collect();
        if mine.is_empty() {
            if self.layers[layer].active {
                // A lamp took the place of its last sun in the list, or a sun that of a lamp.
                self.layers[layer].lights.clear();
                self.settle(layer);
            }
            return;
        }
        self.listed = false;
        let still = mine.iter().all(|(known, _)| known.since > MOVES);
        let far = |known: &Known| {
            known
                .base
                .is_some_and(|b| angle(&b, &known.light) > SUN_STEP)
        };
        let turned = suns && mine.iter().any(|(known, _)| far(known));
        if (still || turned) && self.layers[layer].active {
            self.settle(layer);
        }
        if still {
            for (known, _) in &mut mine {
                known.base = None;
            }
            return;
        }
        let mut lights = Vec::new();
        for (known, now) in mine {
            if turned {
                known.base = Some(known.light);
            }
            if let Some(base) = &known.base {
                add(&mut lights, minus(base));
            }
            add(&mut lights, *now);
        }
        let moving = &mut self.layers[layer];
        if !moving.active {
            moving.born = self.frame;
        }
        (moving.active, moving.lights) = (true, lights);
    }

    /// Gives what a layer of moving lights has to one that stays, whose average goes on from it.
    fn settle(&mut self, layer: usize) {
        let steady = self.steady();
        self.steps
            .retain(|step| *step != Step::BeginAgain { layer: steady });
        self.listed = false;
        let moved = std::mem::take(&mut self.layers[layer]);
        for light in moved.lights {
            add(&mut self.layers[steady].lights, light);
        }
        self.steps.push(Step::Add {
            from: layer,
            to: steady,
            in_use: false,
        });
    }

    /// Counts the measurements of a frame: `part` of the probes that are due.
    pub fn measured(&mut self, part: f32) {
        let active = self.layers.iter_mut().filter(|layer| layer.active);
        active.for_each(|layer| layer.rounds += part);
    }

    /// Lets the oldest layer go into the light at rest once both have arrived. `rested` is whether
    /// the light at rest has.
    pub fn fold(&mut self, rested: bool, enough: f32) -> Folded {
        let oldest = &self.layers[LEAVING];
        if !rested || !oldest.active || oldest.rounds < enough {
            return Folded::No;
        }
        self.fold_layer(LEAVING);
        self.lost |= std::mem::take(&mut self.spans);
        if self.active() {
            return Folded::No;
        }
        self.steps.push(Step::Renew);
        let lost = std::mem::take(&mut self.lost);
        Folded::All { lost }
    }

    fn fold_layer(&mut self, from: usize) {
        self.listed = false;
        let layer = std::mem::take(&mut self.layers[from]);
        for light in layer.lights {
            self.lost |= light.color[..3].iter().any(|part| *part < 0.0);
            add(&mut self.rest, light);
        }
        self.steps.push(Step::Fold { from });
    }

    /// Lets every layer go into the light at rest as it is, because all light is measured anew.
    pub fn give_up(&mut self) {
        for layer in 0..LAYERS {
            if self.layers[layer].active {
                self.fold_layer(layer);
            }
        }
        self.steps
            .retain(|step| !matches!(step, Step::BeginAgain { .. }));
        for known in self.known.iter_mut().flatten() {
            known.base = None;
        }
        (self.lost, self.spans) = (false, false);
    }

    /// Tells the shaders of the layers. Only the first turn of a frame takes the steps.
    pub fn tell(&self, grids: &mut ProbeGrids, first_turn: bool) {
        for (i, layer) in self.layers.iter().enumerate() {
            grids.active_layers |= u32::from(layer.active) << i;
        }
        grids.change = self.change;
        grids.scene_change = if self.spans { self.scene } else { 0 };
        let mut first = 0;
        for (range, lights) in grids.lights_of.iter_mut().zip(self.lists()) {
            let suns = lights.iter().filter(|light| is_sun(light)).count() as u32;
            *range = [first, lights.len() as u32, suns, 0];
            first += lights.len() as u32;
        }
        debug_assert!(self.steps.len() <= MOST_STEPS);
        let steps = self.steps.iter().filter(|_| first_turn);
        for (row, step) in grids.steps.iter_mut().zip(steps) {
            *row = step.row();
        }
    }

    /// Whether layers are added to others in this frame.
    pub fn has_steps(&self) -> bool {
        !self.steps.is_empty()
    }

    /// The lights at rest, those of each layer, and those at rest together with the layer that
    /// leaves: with these, the scene of the rays is measured as it is now.
    fn lists(&self) -> Vec<Vec<LampUniform>> {
        let mut after = Vec::new();
        if self.spans {
            after.clone_from(&self.rest);
            let leaving = &self.layers[LEAVING].lights;
            leaving.iter().for_each(|light| add(&mut after, *light));
        }
        let layers = self.layers.iter().map(|layer| layer.lights.clone());
        std::iter::once(self.rest.clone())
            .chain(layers)
            .chain([after])
            .collect()
    }

    /// The lights of all lists, one after another, the suns of each first, when they are others
    /// than the last time.
    pub fn new_lights(&mut self) -> Option<Vec<LampUniform>> {
        let known = std::mem::replace(&mut self.listed, true);
        (!known).then(|| self.lights())
    }

    fn lights(&self) -> Vec<LampUniform> {
        let of_kind = |suns: bool| {
            move |lights: &Vec<LampUniform>| {
                let kind = lights.iter().filter(move |light| is_sun(light) == suns);
                kind.copied().collect::<Vec<_>>()
            }
        };
        self.lists()
            .iter()
            .flat_map(|list| [of_kind(true)(list), of_kind(false)(list)].concat())
            .collect()
    }
}

impl Known {
    fn at_rest(light: LampUniform) -> Self {
        Self {
            light,
            since: MOVES,
            base: None,
        }
    }
}
