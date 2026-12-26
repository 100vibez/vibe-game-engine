//! Probes at the surfaces that can be seen from around the camera (ADR-0191).
//!
//! Space is divided into cells, 1 m wide near the camera and twice as wide with each level
//! beyond. A cell in which rays from the camera find a surface gets a probe at each of its eight
//! corners; cells next to each other share theirs. Rays go in all directions, so a turn of the
//! camera needs no other probes.
//!
//! Under a roof a cell is also no wider than a part of the room, so that its probes stand in the
//! room and not behind its walls. The wide cells stay there too, and count where the narrow ones
//! do not: in the picture nothing is ever without probes because there are too few for both.

use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec3, Vec3};

mod fade;
mod live;
mod tables;

use fade::Fade;
pub(crate) use live::{LiveSurfaces, LOOK_RAYS};
use tables::MOST_CELLS;
pub(crate) use tables::{Header, HEADER_AT, PLACES_AT, SURFACE_PROBES, TABLES_SIZE};

/// The width of a cell of level 0, in metres.
const FIRST_SPACING: f32 = 1.0;
/// Where the corners of the cells begin, in metres. Floors and walls often stand at whole and half
/// metres. A probe right on one has no side of it, and can come to stand behind it.
const LATTICE_AT: Vec3 = Vec3::new(0.37, 0.41, 0.33);
/// The width of a cell as a part of its distance from the camera.
const PART_OF_DISTANCE: f32 = 0.08;
/// The width of a cell under a roof as a part of the width of the room.
const PART_OF_WIDTH: f32 = 0.34;
/// The coarsest level.
const LAST_LEVEL: u32 = 10;
/// Over this part of the distance at which a level ends, the next one is there too, so that the
/// light can pass from one to the other.
const OVERLAP: f32 = 0.2;
/// Looks around after which a cell that no ray found is given up. A look has other rays than the
/// one before, and a far floor, seen flat, is found by few of them.
const KEPT_LOOKS: u32 = 16;
/// Looks around after which a cell without probes is forgotten that only leads to narrower ones:
/// later than those are gone.
const KEPT_AS_WAY: u32 = 4 * KEPT_LOOKS;
/// How far the camera has to be from where a cell was found last before it is given up, as a part
/// of its distance from there. While the camera stays, nothing is given up, so that the light of
/// a picture at rest does not change.
const GIVEN_UP_AFTER: f32 = 0.02;
/// How far from a surface the light is read, towards the viewer and along the normal, in widths of
/// a cell: as `light_in_cage` in `probes.wgsl` does.
const READ_FROM: (f32, f32) = (0.18, 0.045);
/// How often the probes of a cell are measured before it counts: a probe can be moved out of a wall
/// five times, and forgets each time what it measured (`MAX_MOVES`, `probe_update.wgsl`).
const ROUNDS_TO_USE: f32 = 6.0;
/// Places on the surfaces of a cell that have looked for its corners before one that none of them
/// sees is taken for hidden.
const SURE_AFTER: u32 = 32;
/// How much farther away a cell has to be than a new one to make room for it.
const MAKES_ROOM: f32 = 1.5;
/// Cells at most into which the rays of one look are aimed.
pub const MOST_AIMS: usize = 1024;
/// The number of the probe beside one that has none.
const NOTHING_BESIDE: u32 = (1 << 13) - 1;

/// A cell, or the corner of cells where a probe stands: its level, and its place in widths of a
/// cell of this level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub level: u32,
    pub at: [i32; 3],
}

impl Place {
    fn around(point: Vec3, level: u32) -> Self {
        let at = ((point - LATTICE_AT) / spacing(level)).floor().as_ivec3();
        Self {
            level,
            at: at.to_array(),
        }
    }

    fn corners(self) -> [Self; 8] {
        std::array::from_fn(|i| {
            let step = IVec3::new(i as i32 & 1, i as i32 >> 1 & 1, i as i32 >> 2);
            Self {
                at: (IVec3::from(self.at) + step).to_array(),
                ..self
            }
        })
    }

    /// How far the middle of the cell is from `eye`.
    fn distance(self, eye: Vec3) -> f32 {
        eye.distance(self.position() + 0.5 * spacing(self.level))
    }

    /// Where it is in the world: the lower corner of a cell, or the probe.
    #[must_use]
    pub fn position(self) -> Vec3 {
        LATTICE_AT + IVec3::from(self.at).as_vec3() * spacing(self.level)
    }
}

/// The width of the cells of a level.
#[must_use]
pub fn spacing(level: u32) -> f32 {
    FIRST_SPACING * (1_u32 << level.min(LAST_LEVEL)) as f32
}

/// The distance from the camera at which a level ends.
fn end_of(level: u32) -> f32 {
    if level >= LAST_LEVEL {
        return f32::MAX;
    }
    spacing(level) / PART_OF_DISTANCE
}

/// The level at a distance, and the next one where it is there too.
fn levels_at(distance: f32) -> (u32, Option<u32>) {
    let level = (0..LAST_LEVEL)
        .find(|level| distance <= end_of(*level))
        .unwrap_or(LAST_LEVEL);
    let next = distance > end_of(level) * (1.0 - OVERLAP);
    (level, next.then_some(level + 1))
}

/// The narrowest level for a surface in a room of this width.
fn level_of_width(width: f32) -> u32 {
    let widest = width * PART_OF_WIDTH;
    (0..LAST_LEVEL)
        .take_while(|level| spacing(level + 1) <= widest)
        .count() as u32
}

/// What a ray of a look around found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    pub place: Vec3,
    pub normal: Vec3,
    /// The width of the room before it under a roof, and more than any level in the open.
    pub width: f32,
    /// The level of a cell around it, and which of the eight corners of this cell it sees, a bit
    /// for each.
    pub sight: (u32, u8),
}

/// What a cell is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Role {
    /// It has the width for its distance.
    by_distance: bool,
    /// It has the width for its room, and its light does not pass to a wider one with the distance.
    by_width: bool,
    /// Narrower cells are in its place.
    leads_on: bool,
}

/// What is known of a cell.
#[derive(Debug, Clone, Copy, Default)]
struct Seen {
    role: Role,
    /// The corners that its surfaces see, a bit for each, and how many places on them looked.
    sight: u8,
    looked: u32,
    /// Whether a ray found it in the look around that goes on.
    found: bool,
    /// Looks around since one found it, and where the camera was then.
    missed: u32,
    from: Vec3,
    /// Its probes, once it has them.
    placed: Option<Placed>,
}

/// A cell with its probes.
#[derive(Debug, Clone, Copy)]
struct Placed {
    slots: [u32; 8],
    fade: Fade,
    /// The round of measuring from which it counts.
    ready: f32,
    /// Whether it goes to make room for a nearer one, and so does not come back when it is found.
    makes_room: bool,
    /// The corners that count, a bit for each: those that its surfaces saw when it began to count.
    /// They stay the same, so that the light does not change at once.
    corners: u8,
}

/// A probe, and how many cells use it.
#[derive(Debug, Clone, Copy)]
struct Used {
    slot: u32,
    cells: u32,
    /// The round of measuring in which it was new.
    since: f32,
    /// The probe beside it that it starts from, or [`NOTHING_BESIDE`].
    beside: u32,
}

/// When something happens to the cells.
#[derive(Debug, Clone, Copy, Default)]
pub struct Moment {
    /// The clock of the shares ([`fade`]).
    pub clock: u32,
    /// How often all probes have been measured.
    pub rounds: f32,
}

/// The probes at the surfaces, and the cells that they are for.
#[derive(Debug, Clone)]
pub struct SurfaceProbes {
    cells: BTreeMap<Place, Seen>,
    probes: BTreeMap<Place, Used>,
    /// Places in the buffers that no probe has, the next one last.
    free: Vec<u32>,
    /// Cells with probes.
    placed: usize,
}

impl SurfaceProbes {
    /// Probes with the places in the buffers from `first` to [`SURFACE_PROBES`]. The last ones are
    /// taken first: the volumes have those before `first`, and may need more.
    #[must_use]
    pub fn new(first: u32) -> Self {
        Self {
            cells: BTreeMap::new(),
            probes: BTreeMap::new(),
            free: (first..SURFACE_PROBES).collect(),
            placed: 0,
        }
    }

    /// The places before `first` belong to the volumes from now on. The cells with probes there
    /// lose them at once.
    pub fn start_from(&mut self, first: u32) {
        let taken = |slots: &[u32; 8]| slots.iter().any(|slot| *slot < first);
        let lost = |seen: &Seen| seen.placed.is_some_and(|placed| taken(&placed.slots));
        self.remove(lost);
        let used: BTreeSet<_> = self.probes.values().map(|probe| probe.slot).collect();
        self.free = (first..SURFACE_PROBES)
            .filter(|slot| !used.contains(slot))
            .collect();
    }

    /// Takes in what rays from `eye` found.
    pub fn see(&mut self, eye: Vec3, found: impl IntoIterator<Item = Surface>) {
        let mut cells = Vec::new();
        for surface in found {
            let (level, next) = levels_at(eye.distance(surface.place));
            let to_eye = (eye - surface.place).normalize_or_zero();
            let of_room = level_of_width(surface.width);
            let narrowest = level.min(of_room);
            for wide in narrowest..=next.unwrap_or(level) {
                // The cell that the picture reads, and not the one of the surface: a floor can
                // lie on the border of two.
                let away = to_eye * READ_FROM.0 + surface.normal * READ_FROM.1;
                let role = Role {
                    by_distance: wide >= level,
                    by_width: wide == of_room,
                    // Also the one for a little farther away, or the rays of the probes would read it
                    // where the light begins to pass to it.
                    leads_on: wide > of_room,
                };
                let sight = Some(surface.sight.1).filter(|_| surface.sight.0 == wide);
                let cell = Place::around(surface.place + away * spacing(wide), wide);
                cells.push((cell, role, sight));
            }
        }
        // Many rays find the same cell.
        cells.sort_unstable();
        cells.dedup();
        for (cell, role, sight) in cells {
            let seen = self.cells.entry(cell).or_default();
            (seen.found, seen.from) = (true, eye);
            seen.role.by_distance |= role.by_distance;
            seen.role.by_width |= role.by_width;
            seen.role.leads_on |= role.leads_on;
            seen.sight |= sight.unwrap_or(0);
            seen.looked += u32::from(sight.is_some());
        }
    }

    /// Ends a look around: gives up cells that were not found for long, and gives new ones their
    /// probes, nearest `eye` first. A probe keeps its place in the buffers for as long as a cell
    /// uses it, and a cell keeps its probes until it does not count any more. Returns how many
    /// probes are new.
    pub fn end_look(&mut self, eye: Vec3, now: Moment) -> u32 {
        for (cell, seen) in &mut self.cells {
            seen.missed = if seen.found { 0 } else { seen.missed + 1 };
            let away = eye.distance(seen.from) > GIVEN_UP_AFTER * eye.distance(cell.position());
            let given_up = away && seen.missed > KEPT_LOOKS;
            let corners = seen.corners();
            let hidden = seen.looked >= SURE_AFTER;
            if let Some(placed) = &mut seen.placed {
                // Something came between the surfaces and a probe that counts.
                let hidden = hidden && placed.corners & !corners != 0;
                placed.go_on(given_up || hidden, seen.found && !hidden, corners, now);
            }
        }
        self.remove(|seen| match seen.placed {
            Some(placed) => placed.is_gone(now.clock),
            None if seen.role.leads_on => seen.missed > KEPT_AS_WAY,
            None => !seen.found,
        });
        let (new, missing) = self.place_wanted(eye, now);
        if let Some(missing) = missing {
            self.make_room(missing, now, eye);
        }
        for seen in self.cells.values_mut() {
            seen.found = false;
        }
        new
    }

    /// The scene changed: what the surfaces see of the corners is found out again.
    pub fn look_anew(&mut self) {
        for seen in self.cells.values_mut() {
            (seen.sight, seen.looked) = (0, 0);
        }
    }

    /// Goes on without a look: cells come and go to the end, and those that were found but have no
    /// probes get those that are free by now. Returns how many probes are new.
    pub fn settle(&mut self, eye: Vec3, now: Moment) -> u32 {
        for seen in self.cells.values_mut() {
            let corners = seen.corners();
            if let Some(placed) = &mut seen.placed {
                placed.go_on(false, false, corners, now);
            }
        }
        self.remove(|seen| seen.placed.is_some_and(|placed| placed.is_gone(now.clock)));
        self.place_wanted(eye, now).0
    }

    /// Gives cells without probes theirs: first those that are as wide as their distance allows,
    /// then the narrower ones, each nearest `eye` first. Returns how many probes are new, and what
    /// is missing.
    fn place_wanted(&mut self, eye: Vec3, now: Moment) -> (u32, Option<Missing>) {
        let mut wanted: Vec<_> = (self.cells.iter())
            .filter(|(_, seen)| seen.placed.is_none() && seen.role.has_probes())
            .map(|(cell, seen)| (!seen.role.by_distance, cell.distance(eye), *cell))
            .collect();
        wanted.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut new = 0;
        for (number, (narrow, distance, cell)) in wanted.iter().enumerate() {
            let Some(added) = self.place(*cell, now) else {
                let missing = Missing {
                    distance: *distance,
                    narrow: *narrow,
                    count: wanted.len() - number,
                };
                return (new, Some(missing));
            };
            new += added;
        }
        (new, None)
    }

    /// Lets cells go for those that have no probes: first those that were not found this time, then
    /// narrow ones, and the farthest ones first. A wide cell makes room only for wide ones.
    fn make_room(&mut self, missing: Missing, now: Moment, eye: Vec3) {
        let mut others: Vec<_> = (self.cells.iter())
            .filter(|(_, seen)| seen.placed.is_some_and(|placed| !placed.goes()))
            .map(|(cell, seen)| {
                let wide = seen.role.by_distance;
                (seen.missed == 0, wide, -cell.distance(eye), *cell)
            })
            .filter(|(found, wide, near, _)| {
                let farther = -near > MAKES_ROOM * missing.distance;
                !found || (!wide && !missing.narrow) || (*wide != missing.narrow && farther)
            })
            .collect();
        others.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
        for (.., cell) in others.into_iter().take(missing.count) {
            let placed = self.cells.get_mut(&cell).and_then(|s| s.placed.as_mut());
            if let Some(placed) = placed {
                placed.fade = placed.fade.leave(now.clock);
                placed.makes_room = true;
            }
        }
    }

    /// Gives a cell its probes and returns how many of them are new, unless there are too few
    /// left.
    fn place(&mut self, cell: Place, now: Moment) -> Option<u32> {
        let corners = cell.corners();
        let missing = corners.iter().filter(|c| !self.probes.contains_key(c));
        let missing = missing.count();
        if missing > self.free.len() || self.placed >= MOST_CELLS {
            return None;
        }
        let mut ready = f32::MIN;
        let slots = corners.map(|corner| {
            let beside = self.beside(corner, now);
            let free = &mut self.free;
            let probe = self.probes.entry(corner).or_insert_with(|| Used {
                slot: free.pop().unwrap_or_default(),
                cells: 0,
                since: now.rounds,
                beside,
            });
            probe.cells += 1;
            ready = ready.max(probe.since + ROUNDS_TO_USE);
            probe.slot
        });
        let seen = self.cells.entry(cell).or_default();
        seen.placed = Some(Placed {
            slots,
            fade: Fade::Waiting,
            ready,
            makes_room: false,
            corners: u8::MAX,
        });
        self.placed += 1;
        Some(missing as u32)
    }

    /// The probe nearest a new one that has been measured: of the same level, or of the next.
    fn beside(&self, place: Place, now: Moment) -> u32 {
        if self.probes.contains_key(&place) {
            return NOTHING_BESIDE;
        }
        let at = IVec3::from(place.at);
        let steps = [IVec3::X, IVec3::Z, IVec3::Y].map(|step| [step, -step]);
        let same = steps.as_flattened().iter();
        let same = same.map(|step| (place.level, at + *step));
        let coarser = (place.level + 1, at.div_euclid(IVec3::splat(2)));
        let finer = (place.level.wrapping_sub(1), at * 2);
        same.chain([coarser, finer])
            .filter_map(|(level, at)| {
                let at = at.to_array();
                self.probes.get(&Place { level, at })
            })
            .find(|probe| probe.since + 1.0 < now.rounds)
            .map_or(NOTHING_BESIDE, |probe| probe.slot)
    }

    /// Forgets cells, and the probes that no other cell uses.
    fn remove(&mut self, which: impl Fn(&Seen) -> bool) {
        let (probes, free) = (&mut self.probes, &mut self.free);
        let placed = &mut self.placed;
        self.cells.retain(|cell, seen| {
            if !which(seen) {
                return true;
            }
            if seen.placed.is_none() {
                return false;
            }
            *placed -= 1;
            for corner in cell.corners() {
                free.extend(let_go(probes, corner));
            }
            false
        });
    }

    /// The cells that lead on to narrower ones, for the look with this number: their lower corners
    /// and widths. Few rays in even directions find a narrow cell far away, so others are aimed.
    pub fn aims(&self, number: u32) -> Vec<[f32; 4]> {
        let wide = self.cells.iter().filter(|(_, seen)| seen.role.leads_on);
        let mut aims: Vec<_> = wide
            .map(|(cell, _)| cell.position().extend(spacing(cell.level)).to_array())
            .collect();
        if aims.len() > MOST_AIMS {
            let first = number as usize * MOST_AIMS % aims.len();
            aims.rotate_left(first);
            aims.truncate(MOST_AIMS);
        }
        aims
    }

    /// Probes that are there.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.probes.len() as u32
    }

    /// Whether a cell waits, comes or goes.
    #[must_use]
    pub fn changes(&self) -> bool {
        let changes = |placed: Placed| placed.fade != Fade::Whole;
        (self.cells.values()).any(|seen| seen.placed.is_some_and(changes))
    }
}

/// Cells for which there are no probes left.
#[derive(Debug, Clone, Copy)]
struct Missing {
    count: usize,
    /// How far away the first of them is, and whether it is one for the width of a room.
    distance: f32,
    narrow: bool,
}

impl Role {
    /// Whether the cell has probes, and does not only lead to others.
    fn has_probes(self) -> bool {
        self.by_distance || self.by_width
    }
}

/// A cell does not use a probe any more. Returns its place in the buffers when no other does.
fn let_go(probes: &mut BTreeMap<Place, Used>, corner: Place) -> Option<u32> {
    let used = probes.get_mut(&corner)?;
    used.cells -= 1;
    let last = (used.cells == 0).then_some(used.slot);
    if last.is_some() {
        probes.remove(&corner);
    }
    last
}

impl Seen {
    /// The corners that its surfaces see. All of them while that is not known, or when none is
    /// seen: a guess is better than no light.
    fn corners(&self) -> u8 {
        if self.sight == 0 {
            return u8::MAX;
        }
        self.sight
    }
}

impl Placed {
    /// Goes on by a look: it goes when it is `given_up`, and comes when its probes are ready or
    /// when it was `found` again. From when it comes, these `corners` count.
    fn go_on(&mut self, given_up: bool, found: bool, corners: u8, now: Moment) {
        if self.fade == Fade::Waiting {
            self.corners = corners;
        }
        self.fade = match self.fade {
            Fade::Waiting | Fade::Whole | Fade::Coming(_) if given_up => self.fade.leave(now.clock),
            Fade::Waiting if now.rounds >= self.ready => self.fade.come(now.clock),
            Fade::Leaving(_) if found && !self.makes_room && !self.is_gone(now.clock) => {
                self.fade.come(now.clock)
            }
            Fade::Coming(_) if self.fade.share(now.clock) == fade::WHOLE_SHARE => Fade::Whole,
            fade => fade,
        };
    }

    fn goes(&self) -> bool {
        matches!(self.fade, Fade::Leaving(_))
    }

    fn is_gone(&self, clock: u32) -> bool {
        self.goes() && self.fade.share(clock) == 0
    }
}

#[cfg(test)]
mod tests;
