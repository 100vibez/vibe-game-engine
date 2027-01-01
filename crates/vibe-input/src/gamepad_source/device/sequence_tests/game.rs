//! A game with a machine that has two gamepads, and what the game has to read of them.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use vibe_core::{
    App, FixedTime, GamepadAxis, GamepadButton, GamepadChange, InputGate, WindowReport,
};

use super::super::{poll, Reader, Search};
use super::machine::{report, Library, Machine, Pad, IDS};
use super::Op::{self, *};
use crate::{
    Gamepad, Gamepads, InputPlayer, InputPlugin, InputRecorder, InputRecording, InputVisit,
    StepsWait,
};

const PULLED: f32 = 0.75;

fn south(pressed: bool) -> GamepadChange {
    let button = GamepadButton::South;
    GamepadChange::Button { button, pressed }
}

fn pull(value: f32) -> GamepadChange {
    let axis = GamepadAxis::RightTrigger;
    GamepadChange::Axis { axis, value }
}

/// What a game reads in a frame: the gamepad in hand, and of each gamepad its number, its right
/// trigger, and South down, new, and just let go of.
#[derive(Debug, Clone, PartialEq)]
struct Read {
    in_hand: Option<u32>,
    pads: Vec<(u32, f32, bool, bool, bool)>,
}

fn read(app: &App) -> Read {
    let pads = app.world().resource::<Gamepads>();
    let button = GamepadButton::South;
    let of = |pad: &Gamepad| {
        let trigger = pad.raw(GamepadAxis::RightTrigger);
        let (is_new, is_up) = (pad.just_pressed(button), pad.just_released(button));
        (pad.id(), trigger, pad.pressed(button), is_new, is_up)
    };
    Read {
        in_hand: pads.in_hand().map(Gamepad::id),
        pads: pads.iter().map(of).collect(),
    }
}

fn plain() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app
}

fn recorder(app: &mut App) -> &mut InputRecorder {
    app.world_mut().resource_mut::<InputRecorder>().into_inner()
}

fn player(app: &mut App) -> &mut InputPlayer {
    app.world_mut().resource_mut::<InputPlayer>().into_inner()
}

/// The frame of the tape in which South is pressed.
const PRESSED: u64 = 2;

/// A recording of four frames. Its gamepad has the number of the first one of the machine. It
/// pulls the trigger in the second frame, presses South in the third, and holds both to the end.
fn tape(with_loads: bool) -> InputRecording {
    let mut made = InputRecording::new(FixedTime::default().step());
    made.waits = with_loads.then(Vec::new);
    for change in [GamepadChange::Connected, pull(PULLED), south(true)] {
        made.push_frame(vec![report(IDS[0], change)]);
    }
    made.push_frame(Vec::new());
    made
}

/// What a game without a machine reads in a frame of the tape.
fn clean(frame: u64) -> Read {
    let trigger = if frame > 0 { PULLED } else { 0.0 };
    let (is_down, is_new) = (frame >= PRESSED, frame == PRESSED);
    Read {
        in_hand: Some(IDS[0]),
        pads: vec![(IDS[0], trigger, is_down, is_new, false)],
    }
}

pub(super) struct Game {
    app: App,
    gate: InputGate,
    machine: Arc<Mutex<Machine>>,
    focused: bool,
    /// What happened since the last frame, each with the playing during which it did.
    since: Vec<(Option<u32>, Op)>,
    /// Whether South counts as down: pressed anew, and not let go of by anything after it.
    south: [bool; 2],
    /// The gamepad that was used last.
    used: Option<usize>,
    /// How many frames in a row the game could hear the machine.
    free: u32,
    /// The playing that was asked for last, and the one that the last frame was one of.
    asked: u32,
    played: Option<u32>,
    visit: Option<InputVisit>,
    /// Whether the recording that is made has loads, and the one that plays.
    with_loads: bool,
    plays_loads: bool,
    /// Whether South of the recording that plays was let go of.
    tape_is_up: bool,
    /// A recording begins with the next frame, or a load.
    begins: bool,
    enters: bool,
    /// What the game read in the steps of the recording that is made.
    steps: Vec<Read>,
    /// The recordings, each with what the game read.
    made: Vec<(InputRecording, Vec<Read>)>,
    /// The first thing that was not as it has to be.
    pub(super) wrong: Option<String>,
}

impl Game {
    pub(super) fn new() -> Self {
        let mut machine = Machine::default();
        machine.pads[0].is_there = true;
        let machine = Arc::new(Mutex::new(machine));
        let mut app = plain();
        app.world_mut().insert_resource(Reader::Open {
            device: Box::new(Mutex::new(Library(machine.clone()))),
            search: Search::Since(Instant::now()),
        });
        Self {
            app,
            gate: InputGate::default(),
            machine,
            focused: true,
            since: Vec::new(),
            south: [false; 2],
            used: None,
            free: 0,
            asked: 0,
            played: None,
            visit: None,
            with_loads: false,
            plays_loads: false,
            tape_is_up: false,
            begins: false,
            enters: false,
            steps: Vec::new(),
            made: Vec::new(),
            wrong: None,
        }
    }

    fn pad(&self, index: usize) -> Pad {
        self.machine.lock().expect("one thread").pads[index]
    }

    fn is_playing(&self) -> bool {
        self.app.world().resource::<InputPlayer>().is_playing()
    }

    fn is_recording(&self) -> bool {
        self.app.world().resource::<InputRecorder>().is_recording()
    }

    fn steps_wait(&self) -> bool {
        self.app.world().contains_resource::<StepsWait>()
    }

    /// Whether an operation is one now: what is not there is not removed. While a recording plays,
    /// one that is made asks for no load (REQ-INPUT-020 has no order for the two).
    pub(super) fn can(&self, op: Op) -> bool {
        match op {
            Connect(index) => !self.pad(index).is_there,
            Remove(index) => self.pad(index).is_there,
            Press(index) => self.pad(index).is_there && !self.pad(index).south,
            Release(index) => self.pad(index).south,
            Pull(index) => self.pad(index).is_there && self.pad(index).trigger == 0.0,
            Rest(index) => self.pad(index).trigger != 0.0,
            Focus(focused) => focused != self.focused,
            Start | StartWithLoads => true,
            Stop => self.is_recording(),
            Load if self.is_playing() => self.plays_loads,
            Load => self.is_recording() && self.with_loads && self.visit.is_none(),
            Ready | Fail => self.is_recording() && self.visit.is_some(),
            Play | PlayWithLoads => self.visit.is_none() && !self.enters,
            StopPlaying => self.is_playing(),
            Wait => !self.steps_wait(),
            GoOn => self.steps_wait(),
            Frame => true,
        }
    }

    pub(super) fn run(&mut self, op: Op) {
        match op {
            Frame => return self.frame(),
            Connect(index) => self.change(index, GamepadChange::Connected, |pad| {
                *pad = Pad::default();
                pad.is_there = true;
            }),
            Remove(index) => {
                self.change(index, GamepadChange::Removed, |pad| *pad = Pad::default());
            }
            Press(index) => self.change(index, south(true), |pad| pad.south = true),
            Release(index) => self.change(index, south(false), |pad| pad.south = false),
            Pull(index) => self.change(index, pull(PULLED), |pad| pad.trigger = PULLED),
            Rest(index) => self.change(index, pull(0.0), |pad| pad.trigger = 0.0),
            Focus(focused) => {
                // As the window loop does it.
                self.ask();
                let report = WindowReport::Focused(focused);
                self.gate.admit(self.app.world_mut(), report);
                self.focused = focused;
            }
            Wait => self.app.world_mut().insert_resource(StepsWait),
            GoOn => drop(self.app.world_mut().remove_resource::<StepsWait>()),
            border => self.border(border),
        }
        // Without the focus only which ones there are is known.
        let is_known = matches!(op, Connect(_) | Remove(_) | Focus(_));
        if self.focused || is_known {
            let during = self.is_playing().then_some(self.asked);
            self.since.push((during, op));
        }
    }

    fn change(&mut self, index: usize, change: GamepadChange, set: impl FnOnce(&mut Pad)) {
        let mut machine = self.machine.lock().expect("one thread");
        set(&mut machine.pads[index]);
        machine.changes.push(report(IDS[index], change));
        drop(machine);
        // The reader is asked at once, so that the change is on its side of what follows.
        self.ask();
    }

    fn ask(&mut self) {
        for report in poll(self.app.world_mut()) {
            self.gate.admit(self.app.world_mut(), report);
        }
    }

    fn border(&mut self, op: Op) {
        match op {
            Start | StartWithLoads => {
                self.with_loads = op == StartWithLoads;
                if self.with_loads {
                    recorder(&mut self.app).start_with_loads();
                } else {
                    recorder(&mut self.app).start();
                }
                (self.begins, self.enters, self.visit) = (true, false, None);
                self.steps.clear();
            }
            Stop => {
                let recording = recorder(&mut self.app).stop();
                self.made.push((recording, std::mem::take(&mut self.steps)));
                (self.begins, self.enters, self.visit) = (false, false, None);
            }
            // The recording that plays has none, so that ends it in the next frame.
            Load if self.is_playing() => {
                player(&mut self.app).loads().request("town");
            }
            Load => {
                // A second one before the next step fails the recording.
                let visit = recorder(&mut self.app).loads().request("town");
                self.visit = self.is_recording().then_some(visit);
                self.enters = self.is_recording();
                self.begins &= self.enters;
            }
            Ready | Fail => {
                let visit = self.visit.take().expect("a load");
                let loads = recorder(&mut self.app).loads();
                if op == Ready {
                    loads.ready(&visit);
                } else {
                    loads.fail(&visit, "no such town");
                    (self.begins, self.enters) = (false, false);
                }
            }
            Play | PlayWithLoads => {
                self.asked += 1;
                self.plays_loads = op == PlayWithLoads;
                self.tape_is_up = false;
                if op == Play {
                    player(&mut self.app).play(tape(false));
                } else {
                    player(&mut self.app).play_with_loads(tape(true));
                }
            }
            StopPlaying => player(&mut self.app).stop(),
            other => unreachable!("{other:?} is no border"),
        }
    }

    fn frame(&mut self) {
        let (was_playing, played) = (self.is_playing(), player(&mut self.app).frames_played());
        self.ask();
        self.app.update();
        let now = player(&mut self.app).frames_played();
        let is_load = recorder(&mut self.app).loads().loading_input().is_some();
        let waits = self.steps_wait() || is_load;
        let read = read(&self.app);
        let since = std::mem::take(&mut self.since);
        let expected = if was_playing && (now > played || self.is_playing()) {
            self.played = Some(self.asked);
            (self.south, self.used, self.free) = ([false; 2], None, 0);
            // What is held when a recording starts is let go of, also what another one holds.
            self.tape_is_up |= self.begins && played > PRESSED;
            self.check_tape(&read, (now > played).then_some(played))
        } else {
            self.follow(since, waits);
            self.check(&read, waits)
        };
        if let Err(what) = expected {
            let at = self.steps.len();
            self.wrong
                .get_or_insert(format!("{what}, read {read:?} after {at} steps"));
        }
        (self.begins, self.enters) = (false, false);
        if self.is_recording() && !waits {
            self.steps.push(read);
        }
    }

    /// Takes what happened since the last frame into the model.
    fn follow(&mut self, since: Vec<(Option<u32>, Op)>, waits: bool) {
        let played = self.played.take();
        if played.is_some() || self.begins {
            (self.south, self.used) = ([false; 2], None);
        }
        if played.is_some() || self.begins || self.enters {
            (self.south, self.free) = ([false; 2], 0);
        }
        for (during, op) in since {
            // What is done while a recording plays is not for the game after it.
            let counts = !waits && (played.is_none() || during != played);
            match op {
                Press(index) if counts => (self.south[index], self.used) = (true, Some(index)),
                Pull(index) if counts => self.used = Some(index),
                Release(index) => self.south[index] = false,
                Remove(index) => {
                    self.south[index] = false;
                    self.used = self.used.filter(|&used| used != index);
                }
                Focus(false) => (self.south, self.free) = ([false; 2], 0),
                _ => {}
            }
        }
        self.free += 1;
        if waits || !self.focused {
            self.free = 0;
        }
        if waits {
            self.south = [false; 2];
        }
    }

    /// What the game reads of the machine, when no recording plays.
    fn check(&self, read: &Read, waits: bool) -> Result<(), String> {
        let there: Vec<usize> = (0..2).filter(|&index| self.pad(index).is_there).collect();
        let ids: Vec<u32> = there.iter().map(|&index| IDS[index]).collect();
        let known: Vec<u32> = read.pads.iter().map(|pad| pad.0).collect();
        if known != ids {
            return Err(format!("{ids:?} are connected"));
        }
        for (&index, pad) in there.iter().zip(&read.pads) {
            let stands = self.pad(index).trigger;
            let is_right = match self.free {
                0 => pad.1 == 0.0,
                // What is held through a border counts again by the next step.
                1 => pad.1 == 0.0 || pad.1 == stands,
                _ => pad.1 == stands,
            };
            if !is_right {
                return Err(format!(
                    "the trigger of {} stands at {stands}, heard for {} frames",
                    pad.0, self.free
                ));
            }
            if pad.2 != self.south[index] {
                return Err(format!("South of {} counts: {}", pad.0, self.south[index]));
            }
        }
        let held = read.pads.iter().find(|pad| pad.1 != 0.0).map(|pad| pad.0);
        let used = self.used.map(|index| IDS[index]);
        let in_hand = used.or(held).or(ids.first().copied());
        if !waits && read.in_hand != in_hand {
            return Err(format!("{in_hand:?} is in hand"));
        }
        Ok(())
    }

    /// What the game reads while the tape plays, in its step or in a wait.
    fn check_tape(&self, read: &Read, step: Option<u64>) -> Result<(), String> {
        let Some(mut expected) = step.map(clean) else {
            let is_still = read.pads.iter().all(|pad| pad.1 == 0.0 && !pad.2);
            return is_still.then_some(()).ok_or("the steps wait".into());
        };
        expected.pads[0].2 &= !self.tape_is_up;
        let what = format!("the recording that plays gives {expected:?}");
        (*read == expected).then_some(()).ok_or(what)
    }

    /// Ends all that runs, and lets the game hear the machine again. Then every recording is
    /// played. Returns how many were.
    pub(super) fn finish(&mut self) -> usize {
        for op in [GoOn, Ready, Focus(true), Frame, Frame, Frame, Stop] {
            if self.can(op) {
                self.run(op);
            }
        }
        // The tape is over by now at the latest.
        for _ in 0..4 {
            self.run(Frame);
        }
        let made = std::mem::take(&mut self.made).into_iter();
        // One that was stopped in a load is not a whole one.
        let whole = made.filter_map(|(recording, live)| {
            let read = InputRecording::from_json(&recording.to_json());
            Some((read.ok()?, live))
        });
        let mut count = 0;
        for (recording, live) in whole {
            self.play_again(&recording, &live, 0);
            self.play_again(&recording, &live, 2);
            count += 2;
        }
        count
    }

    fn play_again(&mut self, recording: &InputRecording, live: &[Read], frames: usize) {
        let again = replay(recording.clone(), frames);
        if again != live {
            let wrong = format!("live {live:?}, with waits of {frames} {again:?}");
            self.wrong.get_or_insert(wrong);
        }
    }
}

/// What a game without a machine reads in the steps of a recording. Each load takes `frames`
/// frames, and so does its first picture, after the first step.
fn replay(recording: InputRecording, frames: usize) -> Vec<Read> {
    let mut app = plain();
    let waits = recording.waits.clone();
    let count = recording.frame_count();
    match waits {
        Some(_) => player(&mut app).play_with_loads(recording),
        None => player(&mut app).play(recording),
    }
    let mut all = Vec::new();
    for step in 0..count {
        let is_load = |waits: &Vec<_>| {
            waits
                .iter()
                .any(|wait: &crate::loads::Wait| wait.step == step)
        };
        if waits.as_ref().is_some_and(is_load) {
            let visit = player(&mut app).loads().request("town");
            (0..frames).for_each(|_| app.update());
            player(&mut app).loads().ready(&visit);
        }
        if step == 1 && frames > 0 {
            app.insert_resource(StepsWait);
            (0..frames).for_each(|_| app.update());
            app.world_mut().remove_resource::<StepsWait>();
        }
        app.update();
        all.push(read(&app));
    }
    all
}
