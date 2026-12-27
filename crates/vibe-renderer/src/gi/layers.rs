//! TRIAL 3 of #1580, local only: rested light stays, what changed is measured in layers of its own.
use crate::light_uniform::{LampUniform, Lighting};
use super::vx;

pub const LAYERS: usize = 5;
const STATICS: std::ops::Range<usize> = 1..3;
const LAMPS: usize = 3;
const SUNS: usize = 4;
/// Frames for which a light counts as moving after it changed last.
const MOVES: u32 = 8;
/// Frames in which a change that stays counts as new: half a second.
const NEW_FOR: u32 = 30;
/// The mark of a sun among the entries.
const SUN: f32 = 2.0;
pub const MOST_ENTRIES: usize = 1024;

type Entry = LampUniform;

#[derive(Default, Clone)]
struct Layer { entries: Vec<Entry>, active: bool, born: u32, visits: f32 }

/// What the shaders read of the layers (`ProbeGrids`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LayersUniform {
    /// First entry, entries, suns among them (they come first): the rest, the layers, all lights now
    /// without those that move.
    pub ranges: [[u32; 4]; 8],
    /// Merges: 1 merge or 2 fold, from, to, whether the target was in use.
    pub ops: [[u32; 4]; 8],
    pub active: u32,
    pub moving: u32,
    pub geometry: u32,
    pub op_count: u32,
    pub rest_total: f32,
    pub move_keep: f32,
    pub grid_every: u32,
    pub need: u32,
    /// Bits of the layers whose average begins again.
    pub reset: u32,
    /// Another number after each change.
    pub change: u32,
    /// The first box of the older scene of the rays.
    pub old_root: u32,
    pub pad: u32,
}

#[derive(Default)]
pub struct Layers {
    rest: Vec<Entry>,
    layers: [Layer; LAYERS],
    before: Option<Vec<Entry>>,
    since: Vec<u32>,
    base: Vec<Option<Entry>>,
    geometry: u32,
    spans: bool,
    ops: Vec<[u32; 4]>,
    reset: u32,
    change: u32,
    frame: u32,
    pub folded: bool,
    /// Whether what went into the light at rest since it was renewed can have taken light away.
    pub lost: bool,
    /// The rounds after which the light of before has left a layer.
    pub enough: f32,
}

fn is_sun(e: &Entry) -> bool { e.cone[2] == SUN }
fn dark(e: &Entry) -> bool { e.color[..3].iter().all(|c| *c == 0.0) }
fn minus(e: &Entry) -> Entry { let mut e = *e; for c in &mut e.color[..3] { *c = -*c; } e }
fn same(a: &Entry, b: &Entry) -> bool { bytemuck::bytes_of(a) == bytemuck::bytes_of(b) }
/// Whether two entries differ only by what the exposure rounds.
fn alike(a: &Entry, b: &Entry) -> bool {
    let mut a = *a;
    let near = a.color.iter().zip(&b.color).all(|(a, b)| (a - b).abs() <= 1e-5 * b.abs());
    a.color = b.color;
    near && same(&a, b)
}

/// Adds a light; it takes away its opposite.
fn add(to: &mut Vec<Entry>, e: Entry) {
    if dark(&e) { return; }
    let other = minus(&e);
    if let Some(at) = to.iter().position(|o| same(o, &other)) { to.remove(at); } else { to.push(e); }
}

/// All lights of a frame without the exposure.
fn entries(light: &Lighting) -> Vec<Entry> {
    let by = 1.0 / light.uniform.exposure;
    let suns = (0..light.uniform.num_directional as usize).map(|i| {
        let sun = &light.uniform.directional_lights[i];
        LampUniform { position: [0.0; 4], direction: sun.direction, color: sun.color, cone: [0.0, 0.0, SUN, 0.0] }
    });
    let mut all: Vec<_> = suns.chain(light.lamps.iter().copied()).collect();
    for e in &mut all {
        for c in &mut e.color[..3] { *c *= by; }
        e.color[3] = 0.0;
        if !is_sun(e) { e.cone[2] = 0.0; e.direction[3] = 0.0; }
    }
    all
}

impl Layers {
    pub fn known(&self) -> bool { self.before.is_some() }
    pub fn active(&self) -> bool { self.layers.iter().any(|l| l.active) }
    pub fn forget(&mut self) { let (g, c, e) = (self.geometry, self.change, self.enough); *self = Self::default(); (self.geometry, self.change, self.enough) = (g, c + 1, e); }
    /// Whether the light from before is of an older scene of the rays.
    pub fn spans(&self) -> bool { self.spans }

    fn merge(&mut self, from: usize, to: usize) {
        let l = std::mem::take(&mut self.layers[from]);
        let t = &mut self.layers[to];
        self.ops.push([1, from as u32, to as u32, u32::from(t.active)]);
        for e in l.entries { add(&mut t.entries, e); }
        t.visits = if t.active { t.visits.min(l.visits) } else { l.visits };
        t.active = true;
        t.born = l.born;
    }

    /// A layer for a change that stays.
    fn fresh(&mut self) -> usize {
        if let Some(s) = STATICS.clone().find(|s| self.layers[*s].active && self.frame - self.layers[*s].born <= 2) {
            self.reset |= 1 << s;
            return s;
        }
        let free = STATICS.clone().find(|s| !self.layers[*s].active);
        let s = free.unwrap_or_else(|| {
            let old = STATICS.clone().min_by_key(|s| self.layers[*s].born).unwrap_or(1);
            self.merge(old, 0);
            old
        });
        self.layers[s] = Layer { active: true, born: self.frame, ..Default::default() };
        s
    }

    /// Goes on by a frame.
    pub fn next_frame(&mut self, light: &Lighting, scene: bool) {
        self.ops.clear();
        self.reset = 0;
        self.folded = false;
        self.frame += 1;
        let mut now = entries(light);
        let Some(mut before) = self.before.take() else {
            self.rest = now.iter().filter(|e| !dark(e)).copied().collect();
            self.since = vec![1000; now.len()];
            self.base = vec![None; now.len()];
            self.before = Some(now);
            return;
        };
        let none: Entry = bytemuck::Zeroable::zeroed();
        let most = now.len().max(before.len());
        now.resize(most, none);
        before.resize(most, none);
        self.since.resize(most, 1000);
        self.base.resize(most, None);
        if scene {
            for s in STATICS.clone() { if self.layers[s].active { self.merge(s, 0); } }
            self.geometry += 1;
            self.change += 1;
            self.spans = true;
            let born = self.frame;
            let o = &mut self.layers[0];
            (o.active, o.visits, o.born) = (true, 0.0, born);
        }
        for i in 0..most {
            self.since[i] = self.since[i].saturating_add(1);
            if alike(&before[i], &now[i]) { now[i] = before[i]; continue; }
            let moving = self.since[i] <= MOVES;
            self.since[i] = 0;
            if self.base[i].is_some() { continue; }
            let s = self.fresh();
            self.change += 1;
            if moving {
                // What moves gets a layer of its own. Of a sun it holds the difference.
                if is_sun(&now[i]) { self.base[i] = Some(before[i]); } else {
                    add(&mut self.layers[s].entries, minus(&before[i]));
                    self.base[i] = Some(none);
                }
            } else {
                add(&mut self.layers[s].entries, minus(&before[i]));
                add(&mut self.layers[s].entries, now[i]);
            }
        }
        for (m, suns) in [(LAMPS, false), (SUNS, true)] { self.move_on(m, suns, &before, &now); }
        for s in STATICS.clone() {
            if self.layers[s].active && self.layers[s].visits >= self.enough && !self.layers[0].active { self.merge(s, 0); }
        }
        self.before = Some(now);
    }

    fn move_on(&mut self, m: usize, suns: bool, before: &[Entry], now: &[Entry]) {
        let mine: Vec<usize> = (0..now.len()).filter(|i| self.base[*i].is_some() && is_sun(&now[*i]) == suns).collect();
        if mine.is_empty() { return; }
        let turned = suns && mine.iter().any(|i| {
            let (a, b) = (self.base[*i].unwrap().direction, before[*i].direction);
            (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos().to_degrees() > vx("VX_SUN_STEP", 50) as f32 / 100.0
        });
        let still = mine.iter().all(|i| self.since[*i] > MOVES);
        if (still || turned) && self.layers[m].active {
            let s = self.fresh();
            self.reset &= !(1 << s);
            let l = std::mem::take(&mut self.layers[m]);
            for e in l.entries { add(&mut self.layers[s].entries, e); }
            self.ops.push([1, m as u32, s as u32, 0]);
        }
        if still { for i in mine { self.base[i] = None; } return; }
        let mut list = Vec::new();
        for i in mine {
            if turned { self.base[i] = Some(before[i]); }
            if suns { add(&mut list, minus(&self.base[i].unwrap())); }
            add(&mut list, now[i]);
        }
        let born = self.frame;
        let l = &mut self.layers[m];
        if !l.active { l.born = born; }
        (l.active, l.entries) = (true, list);
    }

    /// Counts a turn: `part` is the part of all probes that it measures. `rested` is whether the
    /// light at rest is measured.
    pub fn measured(&mut self, part: f32, rested: bool) {
        for l in &mut self.layers { if l.active { l.visits += part; } }
        let _ = rested;
    }

    /// Lets the oldest layer go into the light at rest.
    pub fn fold(&mut self, rested: bool) {
        if rested && self.layers[0].active && self.layers[0].visits >= self.enough {
            let o = std::mem::take(&mut self.layers[0]);
            self.lost |= self.spans || o.entries.iter().any(|e| e.color[..3].iter().any(|c| *c < 0.0));
            for e in o.entries { add(&mut self.rest, e); }
            self.ops.push([2, 0, 0, 0]);
            self.spans = false;
            self.folded = true;
            if vx("VX_SAY", 0) > 0 { eprintln!("frame {}: folded, {} lights at rest", self.frame, self.rest.len()); }
        }
    }

    /// Whether a change that stays came in the last frames. A layer knows least then, and the picture
    /// has the longest way to go, so it is worth a second turn.
    pub fn is_new(&self) -> bool {
        let new = |l: &Layer| l.active && self.frame - l.born < NEW_FOR;
        new(&self.layers[0]) || STATICS.clone().any(|s| new(&self.layers[s]))
    }

    /// Nothing changes any more: the probes that a change reached are renewed.
    pub fn renew(&mut self) { self.ops.push([4, 0, 0, 0]); }

    /// All light has to be measured anew: every layer goes into the light at rest as it is.
    pub fn give_up(&mut self) {
        for s in 0..LAYERS {
            if !self.layers[s].active { continue; }
            let l = std::mem::take(&mut self.layers[s]);
            for e in l.entries { add(&mut self.rest, e); }
            self.ops.push([2, s as u32, 0, 0]);
            self.folded = true;
        }
        self.base.fill(None);
        self.reset = 0;
        self.spans = false;
    }

    /// The uniform and the entries, with the exposure of the frame.
    pub fn frame(&self, exposure: f32, rest_total: f32) -> (LayersUniform, Vec<Entry>) {
        let mut u: LayersUniform = bytemuck::Zeroable::zeroed();
        let mut all: Vec<Entry> = Vec::new();
        let mut after = self.rest.clone();
        for e in &self.layers[0].entries { add(&mut after, *e); }
        let lists = std::iter::once(&self.rest).chain(self.layers.iter().map(|l| &l.entries)).chain([&after]);
        for (i, list) in lists.enumerate() {
            let suns = list.iter().filter(|e| is_sun(e));
            let count = suns.clone().count();
            u.ranges[i] = [all.len() as u32, list.len() as u32, count as u32, 0];
            all.extend(suns.copied());
            all.extend(list.iter().filter(|e| !is_sun(e)).copied());
        }
        for e in &mut all { for c in &mut e.color[..3] { *c *= exposure; } }
        assert!(all.len() <= MOST_ENTRIES && self.ops.len() <= 8, "trial: too many");
        let mut ops = self.ops.clone();
        for s in 0..LAYERS as u32 { if self.reset >> s & 1 > 0 { ops.push([3, s, 0, 0]); } }
        assert!(ops.len() <= 8, "trial: too many ops");
        for (to, op) in u.ops.iter_mut().zip(&ops) { *to = *op; }
        u.op_count = ops.len() as u32;
        for (i, l) in self.layers.iter().enumerate() { u.active |= u32::from(l.active) << i; }
        u.moving = 1 << LAMPS | 1 << SUNS;
        u.geometry = if self.spans { self.geometry } else { 0 };
        u.rest_total = rest_total;
        u.move_keep = vx("VX_MOVE_KEEP", 4) as f32;
        u.grid_every = vx("VX_GRID_EVERY", 4).max(1);
        u.need = vx("VX_NEED", 1);
        u.reset = self.reset;
        u.change = self.change;
        (u, all)
    }

    pub fn say(&self) {
        if vx("VX_SAY", 0) > 1 {
            let l: Vec<_> = self.layers.iter().map(|l| (l.active, l.entries.len(), l.visits as u32)).collect();
            eprintln!("frame {}: rest {} layers {l:?} ops {:?} reset {}", self.frame, self.rest.len(), self.ops, self.reset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light_uniform::DirectionalLightUniform;

    fn lit(lamps: &[[f32; 2]], sun: f32) -> Lighting {
        let mut l = Lighting::new();
        l.add_directional_light(DirectionalLightUniform { direction: [sun.sin(), -sun.cos(), 0.0, 0.0], color: [1.0, 1.0, 1.0, 0.0] });
        for [x, c] in lamps { l.add_lamp(LampUniform { position: [*x, 0.0, 0.0, 9.0], direction: [0.0; 4], color: [*c, *c, *c, 0.0], cone: [-1.0, -2.0, 1.0, 0.0] }); }
        l
    }

    /// Rest and layers together are always the lights as they are.
    fn check(l: &Layers, light: &Lighting) {
        let mut all = l.rest.clone();
        for layer in &l.layers { for e in &layer.entries { add(&mut all, *e); } }
        let now: Vec<_> = entries(light).into_iter().filter(|e| !dark(e)).collect();
        assert_eq!(all.len(), now.len(), "frame {}", l.frame);
        assert!(now.iter().all(|e| all.iter().any(|a| same(a, e))));
    }

    #[test]
    fn the_layers_and_the_rest_are_the_lights_as_they_are() {
        let mut l = Layers { enough: 64.0, ..Default::default() };
        for f in 0..900u32 {
            let x = if (100..400).contains(&f) { f as f32 * 0.025 } else if f < 100 { 2.5 } else { 10.0 };
            let blink = |n: u32| f32::from(u8::from(f < 450 || (f / 30 + n) % 4 != 0));
            let sun = if f > 200 && f < 500 { (f - 200) as f32 * 0.004 } else if f >= 500 { 1.2 } else { 0.0 };
            let light = lit(&[[x, 5.0], [1.0, blink(0)], [2.0, blink(1)], [3.0, blink(2)]], sun);
            l.next_frame(&light, f == 300 || f == 330);
            check(&l, &light);
            l.measured(0.1, false);
            l.fold(true);
            check(&l, &light);
            l.frame(1.0, 0.0);
        }
        let end = lit(&[[10.0, 5.0], [1.0, 1.0], [2.0, 1.0], [3.0, 1.0]], 1.2);
        for _ in 0..3000 { l.next_frame(&end, false); l.measured(0.1, false); l.fold(true); }
        assert!(!l.active() && !l.spans());
        check(&l, &end);
        // Another exposure is no change, and giving up loses no light.
        let mut other = end.clone();
        other.uniform.exposure = 0.3;
        for e in &mut other.lamps { for c in &mut e.color[..3] { *c *= 0.3; } }
        for c in &mut other.uniform.directional_lights[0].color[..3] { *c *= 0.3; }
        l.next_frame(&other, false);
        assert!(!l.active());
        l.next_frame(&lit(&[[3.0, 5.0], [1.0, 0.0]], 0.4), false);
        assert!(l.active());
        l.give_up();
        assert!(!l.active());
        check(&l, &lit(&[[3.0, 5.0]], 0.4));
    }
}
