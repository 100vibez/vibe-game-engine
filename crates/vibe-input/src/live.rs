//! Route real reports separately from reports delivered to gameplay.
use crate::{Gamepads, InputLoads, InputPlayer, InputRecorder, Keyboard, Mouse, Touches};
use vibe_core::ecs::{EventWriter, ResMut};
use vibe_core::{
    Clock, CursorGrab, FixedTime, GamepadChange, KeyCode, MouseButton, TouchPhase, WindowReport,
    World,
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
    /// The gamepads that came and went during a load, which only the loading view was told.
    missed: Vec<WindowReport>,
    /// The frame before this one was one of a load.
    waited: bool,
    before: Option<(FixedTime, std::time::Duration, bool)>,
}
vibe_core::resource!(Live);

pub(crate) fn route(world: &mut World, report: WindowReport) -> bool {
    let player = world.resource::<InputPlayer>();
    let active = player.steps() || world.resource::<InputRecorder>().steps();
    let is_pad = matches!(report, WindowReport::Gamepad { .. });
    // The next frame is the first one of a recording, which has gamepads of its own.
    let is_too_late = is_pad && player.is_starting();
    // Or the first one after it, in which those of the machine count, as far as the window has
    // the focus.
    let is_for_pads = is_pad || matches!(report, WindowReport::Focused(_));
    let returns = player.returning_to_window() || is_for_pads && player.is_returning();
    let mut live = world.resource_mut::<Live>();
    if active {
        live.input.push(report);
    } else {
        live.physical.accept(report);
    }
    if !active && returns {
        world.resource_mut::<InputPlayer>().returning.push(report);
        return true;
    }
    active || is_too_late
}

impl Live {
    /// Says at the first step after a load which gamepads came and went during it. A
    /// recording that plays has its own.
    fn catch_up(&mut self, playback: bool, reports: &mut EventWriter<WindowReport>) {
        for report in self.missed.drain(..) {
            if !playback {
                reports.send(report);
            }
        }
    }

    /// Ends a run with loads. It can end during one, with reports that nobody was told yet.
    fn end(&mut self, playback: bool, reports: &mut EventWriter<WindowReport>) {
        self.game = Down::default();
        self.waited = false;
        let untold = self.input.drain(..).filter(comes_or_goes);
        self.missed.extend(untold);
        self.catch_up(playback, reports);
    }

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
            if loads.waiting() {
                self.missed.extend(comes_or_goes(&report).then_some(report));
                cursor.note(&report);
                loading.push(report);
            } else if !playback && self.game.accept(report) {
                reports.send(report);
            }
        }
        loads.collect(loading);
    }
}

fn comes_or_goes(report: &WindowReport) -> bool {
    let WindowReport::Gamepad { change, .. } = report else {
        return false;
    };
    matches!(change, GamepadChange::Connected | GamepadChange::Removed)
}

pub(crate) fn prepare(
    mut live: ResMut<Live>,
    mut player: ResMut<InputPlayer>,
    mut recorder: ResMut<InputRecorder>,
    mut keyboard: ResMut<Keyboard>,
    mut mouse: ResMut<Mouse>,
    mut touches: ResMut<Touches>,
    mut pads: ResMut<Gamepads>,
    mut fixed: ResMut<FixedTime>,
    mut clock: ResMut<Clock>,
    mut cursor: ResMut<CursorGrab>,
    mut reports: EventWriter<WindowReport>,
) {
    if recorder.is_starting() || player.is_starting() {
        // A recording holds no gamepad from before it, so the game that it is made of has none
        // either, nor has one that plays it: the reader says for its first frame which there are.
        pads.forget();
    }
    let playing = player.steps();
    if !playing && !recorder.steps() {
        if let Some((old, max, played)) = live.before.take() {
            *fixed = old;
            clock.set_max_frame(max);
            live.end(played, &mut reports);
            // Playback emits the remaining releases itself.
            if !played {
                keyboard.release_all();
                mouse.release_all();
                touches.release_all();
                pads.let_go();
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
        pads.let_go();
    }
    if loads.failure().is_none() {
        if !loads.waiting() && std::mem::take(&mut live.waited) {
            live.catch_up(playing, &mut reports);
            pads.ask();
        }
        live.waited = loads.waiting();
        live.deliver(loads, playing, &mut cursor, &mut reports);
    }
}
