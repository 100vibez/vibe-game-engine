//! The phases of a frame (REQ-CORE-010).

use crate::ecs::World;
use crate::events::EventLists;
use crate::fixed_time::run_fixed_steps;
use vibe_ecs::engine::Systems;

/// A part of a frame. The phases run in the order in which they are written here, and every
/// system of a phase has finished before the next phase starts.
///
/// A system is added to a phase with [`App::add_system_in`](crate::App::add_system_in).
/// A game cannot add a phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// The clock, what the window reported, and the state of keys, mouse and touch.
    Input,
    /// Work at a fixed rate, such as physics. It runs zero or more times in a frame; see
    /// [`FixedTime`](crate::FixedTime).
    FixedStep,
    /// The logic of the game. A system that names no phase is here.
    Update,
    /// Values that are computed from others: world transforms, bounds, what is visible.
    Derive,
    /// The copy of what the renderer needs.
    Collect,
    /// The picture.
    Draw,
}

impl Phase {
    /// Every phase, in the order of the frame.
    pub const ALL: [Phase; 6] = [
        Phase::Input,
        Phase::FixedStep,
        Phase::Update,
        Phase::Derive,
        Phase::Collect,
        Phase::Draw,
    ];
}

/// The systems of the engine that start a frame, in the phase [`Phase::Input`]: the clock,
/// and the dropping of old events and of old records of removed components. A system of
/// that phase that reads the time or what the window reported states that it runs
/// `.after(StartOfFrame)`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct StartOfFrame;
crate::system_group!(StartOfFrame);

/// The systems of the engine that write what the window reported for this frame, in the
/// phase [`Phase::Input`]: the size of the window, the keyboard, the mouse and touch. They
/// run after [`StartOfFrame`]. A system of that phase that has to run after all of them
/// states `.after(WindowInput)`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct WindowInput;
crate::system_group!(WindowInput);

/// The systems of physics, in the phase [`Phase::FixedStep`], one group for each crate of
/// physics: `vibe-physics` puts its systems in `Dim3`, `vibe-physics-2d` in `Dim2`. Both
/// write [`Transform`](crate::Transform) and [`StepPoses`](crate::StepPoses), so the
/// systems of 2D run after those of 3D in an app with both (ADR-0105). A system of that
/// phase that reads what a step gave states `.after` the group of its crate.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PhysicsSystems {
    /// The systems of `vibe-physics`.
    Dim3,
    /// The systems of `vibe-physics-2d`. They run after those of `Dim3`.
    Dim2,
}
crate::system_group!(PhysicsSystems);

/// The systems of every phase.
#[derive(Default)]
pub(crate) struct Frame {
    phases: [Systems; 6],
    pub(crate) before_input: Vec<fn(&mut World)>,
}

impl Frame {
    pub(crate) fn systems_mut(&mut self, phase: Phase) -> &mut Systems {
        &mut self.phases[phase as usize]
    }

    /// Works out the order of the systems of every phase.
    ///
    /// # Panics
    ///
    /// Panics when the orders of a phase cannot all be kept, or a system uses an event type
    /// that was not added. The message names the systems.
    pub(crate) fn prepare(&mut self, world: &mut World, find_unordered: bool) {
        for phase in Phase::ALL {
            if let Err(problem) = self.systems_mut(phase).prepare(world, find_unordered) {
                panic!("the phase {phase:?} cannot run: {problem}");
            }
        }
    }

    /// Runs every phase in order: the fixed step zero or more times, the others once.
    pub(crate) fn run(&mut self, world: &mut World, find_unordered: bool) {
        world.apply_activation();
        vibe_ecs::engine::running_frame(world, true);
        for prepare in &self.before_input {
            prepare(world);
        }
        for phase in Phase::ALL {
            // A system of an earlier phase may have changed what this phase needs.
            self.prepare(world, find_unordered);
            let systems = self.systems_mut(phase);
            let mut run = |world: &mut World| {
                systems.run(world);
                vibe_ecs::engine::end_construction(world);
            };
            if phase != Phase::FixedStep {
                run(world);
            } else if run_fixed_steps(world, run) > 0 {
                EventLists::note_fixed_step(world);
            }
        }
        vibe_ecs::engine::running_frame(world, false);
    }

    pub(crate) fn names(&self) -> Vec<(Phase, Vec<String>)> {
        Phase::ALL
            .into_iter()
            .map(|phase| (phase, self.phases[phase as usize].names()))
            .collect()
    }

    pub(crate) fn unordered(&self) -> Vec<(Phase, String)> {
        Phase::ALL
            .into_iter()
            .filter_map(|phase| {
                let pairs = self.phases[phase as usize].unordered()?;
                Some((phase, pairs.to_string()))
            })
            .collect()
    }
}
