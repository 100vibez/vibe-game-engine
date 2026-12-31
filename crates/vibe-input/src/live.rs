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
    /// What came since a run with loads ended, for the next frame.
    after: Vec<WindowReport>,
}
vibe_core::resource!(Live);

pub(crate) fn route(world: &mut World, report: WindowReport) -> bool {
    let player = world.resource::<InputPlayer>();
    let recorder = world.resource::<InputRecorder>();
    let active = player.steps() || recorder.steps();
    let starts = player.is_starting() || recorder.is_starting();
    let is_pad = matches!(report, WindowReport::Gamepad { .. });
    // The next frame is the first one of a recording, which has gamepads of its own.
    let is_too_late = is_pad && player.is_starting();
    // Or the first one after it, in which those of the machine count, as far as the window has
    // the focus.
    let is_for_pads = is_pad || matches!(report, WindowReport::Focused(_));
    let returns = !active && (player.returning_to_window() || is_for_pads && player.is_returning());
    let mut live = world.resource_mut::<Live>();
    if returns {
        live.physical.accept(report);
        world.resource_mut::<InputPlayer>().returning.push(report);
    } else if live.before.is_some() && (starts || !active) {
        // A run ended since the last frame, and has not been closed yet.
        live.after.extend((!is_too_late).then_some(report));
    } else if active {
        live.input.push(report);
    } else {
        live.physical.accept(report);
        return is_too_late;
    }
    true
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

    /// Closes a run with loads. It can end during one, with gamepads that came and went and
    /// nobody was told of yet; what follows with gamepads of its own is not told either. Then
    /// comes what was done since the end, which is for the new run if one with loads `starts`.
    fn end(&mut self, has_own_pads: bool, starts: bool, reports: &mut EventWriter<WindowReport>) {
        self.game = Down::default();
        self.waited = false;
        let untold = self.input.drain(..).filter(comes_or_goes);
        self.missed.extend(untold);
        self.catch_up(has_own_pads, reports);
        if starts {
            self.input.append(&mut self.after);
        }
        for report in self.after.drain(..) {
            self.physical.accept(report);
            reports.send(report);
        }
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
    let starts = recorder.is_starting() || player.is_starting();
    if starts {
        // A recording holds no gamepad from before it, so the game that it is made of has none
        // either, nor has one that plays it: the reader says for its first frame which there are.
        pads.forget();
    }
    let playing = player.steps();
    let active = playing || recorder.steps();
    let before = live.before.take_if(|_| starts || !active);
    if let Some((old, max, played)) = before {
        *fixed = old;
        clock.set_max_frame(max);
        live.end(played || starts, active, &mut reports);
        // Playback emits the remaining releases itself.
        if !played {
            keyboard.release_all();
            mouse.release_all();
            touches.release_all();
            pads.let_go();
        }
    }
    if !active {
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
