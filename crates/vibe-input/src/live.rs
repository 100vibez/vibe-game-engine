//! Route real reports separately from reports delivered to gameplay.
use crate::{InputLoads, InputPlayer, InputRecorder, Keyboard, Mouse, Touches};
use vibe_core::ecs::{EventWriter, ResMut};
use vibe_core::{
    Clock, CursorGrab, FixedTime, KeyCode, MouseButton, TouchPhase, WindowReport, World,
};

#[derive(Default)]
struct Down {
    keys: Vec<KeyCode>,
    buttons: Vec<MouseButton>,
    touches: Vec<u64>,
}

fn change<T: PartialEq>(held: &mut Vec<T>, item: T, pressed: bool) -> bool {
    if let Some(at) = held.iter().position(|i| *i == item) {
        if !pressed {
            held.swap_remove(at);
        }
        !pressed
    } else {
        if pressed {
            held.push(item);
        }
        pressed
    }
}

impl Down {
    fn accept(&mut self, report: WindowReport) -> bool {
        match report {
            WindowReport::Key { key, pressed } => change(&mut self.keys, key, pressed),
            WindowReport::MouseButton { button, pressed } => {
                change(&mut self.buttons, button, pressed)
            }
            WindowReport::Touch {
                id,
                phase: TouchPhase::Moved,
                ..
            } => self.touches.contains(&id),
            WindowReport::Touch { id, phase, .. } => {
                change(&mut self.touches, id, phase == TouchPhase::Started)
            }
            WindowReport::Focused(false) => {
                *self = Self::default();
                true
            }
            _ => true,
        }
    }
}

#[derive(Default)]
pub(crate) struct Live {
    input: Vec<WindowReport>,
    physical: Down,
    game: Down,
    before: Option<(FixedTime, std::time::Duration, bool)>,
}
vibe_core::resource!(Live);

pub(crate) fn route(world: &mut World, report: WindowReport) -> bool {
    // No input at all, neither for the game nor for the view of a load.
    if crate::gamepad::wrong(&report).is_some() {
        return true;
    }
    crate::gamepad_line::enter(world, report);
    let is_gamepad = matches!(report, WindowReport::Gamepad { .. });
    let active =
        world.resource::<InputPlayer>().steps() || world.resource::<InputRecorder>().steps();
    let mut live = world.resource_mut::<Live>();
    if active {
        live.input.push(report);
    } else {
        live.physical.accept(report);
    }
    if is_gamepad {
        // It has a line of its own. Only a loading view reads it here.
        return true;
    }
    if !active && world.resource::<InputPlayer>().returning_to_window() {
        world.resource_mut::<InputPlayer>().returning.push(report);
        return true;
    }
    active
}

impl Live {
    fn deliver(
        &mut self,
        loads: &mut InputLoads,
        playback: bool,
        cursor: &mut CursorGrab,
        reports: &mut EventWriter<WindowReport>,
    ) {
        let mut loading = Vec::new();
        for report in self.input.drain(..) {
            if !self.physical.accept(report) {
                continue;
            }
            let is_gamepad = matches!(report, WindowReport::Gamepad { .. });
            if loads.waiting() {
                cursor.note(&report);
                loading.push(report);
            } else if !playback && !is_gamepad && self.game.accept(report) {
                reports.send(report);
            }
        }
        loads.collect(loading);
    }
}

pub(crate) fn prepare(
    mut live: ResMut<Live>,
    mut player: ResMut<InputPlayer>,
    mut recorder: ResMut<InputRecorder>,
    mut keyboard: ResMut<Keyboard>,
    mut mouse: ResMut<Mouse>,
    mut touches: ResMut<Touches>,
    mut fixed: ResMut<FixedTime>,
    mut clock: ResMut<Clock>,
    mut cursor: ResMut<CursorGrab>,
    mut reports: EventWriter<WindowReport>,
) {
    let playing = player.steps();
    if !playing && !recorder.steps() {
        if let Some((old, max, played)) = live.before.take() {
            *fixed = old;
            clock.set_max_frame(max);
            live.game = Down::default();
            // Playback emits the remaining releases itself.
            if !played {
                keyboard.release_all();
                mouse.release_all();
                touches.release_all();
            }
        }
        live.input.clear();
        return;
    }
    let first = live.before.is_none();
    if first {
        live.before = Some((fixed.clone(), clock.max_frame(), playing));
        // Start without a fraction of the preceding clock's step.
        let step = fixed.step();
        *fixed = FixedTime::default();
        fixed.set_step(step);
        clock.set_max_frame(std::time::Duration::MAX);
    }
    let loads = if playing {
        player.prepare_loads()
    } else {
        recorder.loads()
    };
    if loads.enter() || first {
        live.game = Down::default();
        *keyboard = Keyboard::default();
        *mouse = Mouse::default();
        *touches = Touches::default();
    }
    if loads.failure().is_none() {
        live.deliver(loads, playing, &mut cursor, &mut reports);
    }
}
