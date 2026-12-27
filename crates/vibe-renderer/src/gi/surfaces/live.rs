//! The probes at surfaces from frame to frame: when to look around, and when all is as it stays.

use glam::Vec3;

use super::fade::{later, WHOLE_SHARE};
use super::{Header, Moment, Surface, SurfaceProbes};

/// Rays of a look around.
pub const LOOK_RAYS: u32 = 16_384;
/// Looks around after the camera moved or the scene changed. Each has other rays. After so many,
/// what is not found yet is too small in the picture to wait for.
const LOOKS: u32 = 48;
/// Frames from one time that cells go on without a look to the next, as many as a look takes.
const SETTLES_EVERY: u32 = 5;
/// How far the camera moves until it looks around again, in metres.
const MOVED: f32 = 0.01;

/// The probes at surfaces of the scene that is drawn.
pub struct LiveSurfaces {
    probes: SurfaceProbes,
    /// The places before this one belong to the volumes.
    first: u32,
    now: Moment,
    /// Looks around that are still to come.
    looks: u32,
    /// Looks around until now. Each has other directions.
    number: u32,
    /// Where the camera was when it moved last.
    eye: Vec3,
    /// Whether cells wait, come or go.
    changes: bool,
    /// Frames since the cells went on without a look.
    frame: u32,
    /// The tables that the shaders do not have yet.
    tables: Option<Vec<u8>>,
}

impl LiveSurfaces {
    /// None yet. The first `first` places in the buffers belong to the volumes.
    pub fn new(first: u32) -> Self {
        let probes = SurfaceProbes::new(first);
        Self {
            tables: Some(probes.tables()),
            probes,
            first,
            now: Moment::default(),
            looks: crate::gi::vx("VX_LOOKS", LOOKS),
            number: 0,
            eye: Vec3::ZERO,
            changes: false,
            frame: 0,
        }
    }

    /// Goes on by a frame, seen from `eye`. `anew` is whether the scene of the rays changed, `first`
    /// how many places belong to the volumes, and `share` the most that a cell may count more or
    /// less, or `None` when it may change at once. Returns whether probes are new.
    pub fn next_frame(
        &mut self,
        eye: Vec3,
        (anew, first): (bool, u32),
        share: Option<f32>,
    ) -> bool {
        if first != self.first {
            self.first = first;
            self.probes.start_from(first);
            self.tables = Some(self.probes.tables());
        }
        if anew {
            self.probes.look_anew();
        }
        if anew || eye.distance(self.eye) > MOVED {
            (self.eye, self.looks) = (eye, crate::gi::vx("VX_LOOKS", LOOKS));
        }
        if self.changes {
            let step = share.map_or(2.0, |share| share.min(1.0)) * WHOLE_SHARE as f32;
            self.now.clock = later(self.now.clock, (step as u32).max(1));
        }
        self.frame = (self.frame + 1) % SETTLES_EVERY;
        if self.looks > 0 || !self.changes || self.frame > 0 {
            return false;
        }
        // Without another look: it would find other small cells each time, and never rest.
        let new = self.probes.settle(eye, self.now);
        self.show();
        new > 0
    }

    /// Notes what the shaders have to know after the cells changed.
    fn show(&mut self) {
        self.changes = self.probes.changes();
        self.tables = Some(self.probes.tables());
    }

    /// So many of `all` probes are measured.
    pub fn measured(&mut self, probes: u32, all: u32) {
        self.now.rounds += probes as f32 / all.max(1) as f32;
    }

    /// The number of the next look around, if there is one to do.
    pub fn next_look(&self) -> Option<u32> {
        (self.looks > 0).then_some(self.number)
    }

    /// The cells into which the rays of the next look are aimed ([`SurfaceProbes::aims`]).
    pub fn aims(&self) -> Vec<[f32; 4]> {
        self.probes.aims(self.number)
    }

    /// Takes in what a look around from `eye` found. Returns whether probes are new.
    pub fn end_look(&mut self, eye: Vec3, found: impl IntoIterator<Item = Surface>) -> bool {
        self.probes.see(eye, found);
        let new = self.probes.end_look(eye, self.now);
        (self.looks, self.number) = (self.looks.saturating_sub(1), self.number.wrapping_add(1));
        self.show();
        new > 0
    }

    /// Whether nothing comes or goes any more.
    pub fn rests(&self) -> bool {
        self.looks == 0 && !self.changes
    }

    pub fn count(&self) -> u32 {
        self.probes.count()
    }

    pub fn header(&self, eye: Vec3) -> Header {
        Header {
            eye: eye.to_array(),
            probes: self.count(),
            clock: self.now.clock,
            _unused: [0; 3],
        }
    }

    /// The tables, when they are others than those that were taken last.
    pub fn take_tables(&mut self) -> Option<Vec<u8>> {
        self.tables.take()
    }
}
