//! A game with a machine that has two gamepads, and what the game has to read of them.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use vibe_core::{App, GamepadAxis, GamepadButton, GamepadChange, InputGate, WindowReport};

use super::super::{poll, Reader, Search};
use super::machine::{report, Library, Machine, Pad, IDS};
use super::tape::{clean, load, replay, tape, LOAD, PRESSED};
use super::Op::{self, *};
use crate::{
    Gamepad, Gamepads, InputPlayer, InputPlugin, InputRecorder, InputRecording, InputVisit,
    StepsWait,
};
use model::Known;

mod model;

pub(super) const PULLED: f32 = 0.75;

pub(super) fn south(pressed: bool) -> GamepadChange {
    let button = GamepadButton::South;
    GamepadChange::Button { button, pressed }
}

pub(super) fn pull(value: f32) -> GamepadChange {
    let axis = GamepadAxis::RightTrigger;
    GamepadChange::Axis { axis, value }
}

/// What a game reads in a frame: the gamepad in hand, and of each gamepad its number, its right
/// trigger, and South down, new, and just let go of.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Read {
    pub(super) in_hand: Option<u32>,
    pub(super) pads: Vec<(u32, f32, bool, bool, bool)>,
}

pub(super) fn read(app: &App) -> Read {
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

pub(super) fn plain() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app
}

fn recorder(app: &mut App) -> &mut InputRecorder {
    app.world_mut().resource_mut::<InputRecorder>().into_inner()
}

pub(super) fn player(app: &mut App) -> &mut InputPlayer {
    app.world_mut().resource_mut::<InputPlayer>().into_inner()
}

pub(super) struct Game {
    app: App,
    gate: InputGate,
    machine: Arc<Mutex<Machine>>,
    focused: bool,
    /// What happened since the last frame, each with the playing during which it did.
    since: Vec<(Option<u32>, Op)>,
    pads: [Known; 2],
    /// Whether the last frame was one of a wait.
    waited: bool,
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
    /// Whether the one that plays has a load, for how many frames it was asked for, and it.
    crosses: bool,
    load_frames: u32,
    tape_visit: Option<InputVisit>,
    /// Whether South of the recording that plays was let go of.
    tape_is_up: bool,
    /// A recording begins with the next frame, or a load.
    begins: bool,
    enters: bool,
    /// What the game read in the steps of the recording that is made.
    steps: Vec<Read>,
    /// Whether no step came since the last load that the recording asked for. Its file is not a
    /// whole one then, and has to be refused.
    ends_in_load: bool,
    /// The recordings, each with what the game read, and whether it ended so.
    made: Vec<(InputRecording, Vec<Read>, bool)>,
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
            pads: [Known::default(); 2],
            waited: false,
            used: None,
            free: 0,
            asked: 0,
            played: None,
            visit: None,
            with_loads: false,
            plays_loads: false,
            crosses: false,
            load_frames: 0,
            tape_visit: None,
            tape_is_up: false,
            begins: false,
            enters: false,
            steps: Vec::new(),
            ends_in_load: false,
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
    /// one that is made asks for no load (#1767).
    pub(super) fn can(&self, op: Op) -> bool {
        match op {
            Connect(index) => !self.pad(index).is_there,
            Remove(index) => self.pad(index).is_there,
            Press(index) => self.pad(index).is_there && !self.pad(index).south,
            Release(index) => self.pad(index).south,
            Pull(index) => self.pad(index).is_there && self.pad(index).trigger == 0.0,
            Rest(index) => self.pad(index).trigger != 0.0,
            Focus(focused) => focused != self.focused,
            Start | StartWithLoads | Nonsense => true,
            Stop => self.is_recording(),
            Load if self.is_playing() => self.plays_loads && !self.crosses,
            Load => self.is_recording() && self.with_loads && self.visit.is_none(),
            Ready | Fail => self.is_recording() && self.visit.is_some(),
            Play | PlayWithLoads | PlayAcrossLoad => self.visit.is_none() && !self.enters,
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
            Nonsense => self.say_nonsense(),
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

    /// As the window hands it over, and as a test sends it.
    fn say_nonsense(&mut self) {
        let axis = GamepadAxis::LeftStickX;
        let value = f32::NAN;
        let moved = report(IDS[1], GamepadChange::Axis { axis, value });
        self.gate.admit(self.app.world_mut(), moved);
        let value = f32::INFINITY;
        let stands = report(IDS[1], GamepadChange::Stands { axis, value });
        self.app.world_mut().send_event(stands);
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
                self.ends_in_load = false;
            }
            Stop => {
                let recording = recorder(&mut self.app).stop();
                let steps = std::mem::take(&mut self.steps);
                self.made.push((recording, steps, self.ends_in_load));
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
                self.ends_in_load = self.enters;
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
            Play | PlayWithLoads | PlayAcrossLoad => self.play(op),
            StopPlaying => player(&mut self.app).stop(),
            other => unreachable!("{other:?} is no border"),
        }
    }

    fn play(&mut self, op: Op) {
        self.asked += 1;
        self.plays_loads = op != Play;
        self.crosses = op == PlayAcrossLoad;
        (self.load_frames, self.tape_visit) = (0, None);
        self.tape_is_up = false;
        let mut tape = tape(self.plays_loads);
        if self.crosses {
            tape.waits = Some(vec![load()]);
        }
        if self.plays_loads {
            player(&mut self.app).play_with_loads(tape);
        } else {
            player(&mut self.app).play(tape);
        }
    }

    /// The load of the tape takes two frames.
    fn cross(&mut self) {
        let loads = player(&mut self.app).loads();
        match self.load_frames {
            0 => self.tape_visit = Some(loads.request("town")),
            2 => loads.ready(&self.tape_visit.take().expect("a load")),
            _ => {}
        }
        self.load_frames += 1;
    }

    fn frame(&mut self) {
        let (was_playing, played) = (self.is_playing(), player(&mut self.app).frames_played());
        if was_playing && self.crosses && played == LOAD {
            self.cross();
        }
        self.ask();
        self.app.update();
        let now = player(&mut self.app).frames_played();
        let is_load = recorder(&mut self.app).loads().loading_input().is_some();
        let waits = self.steps_wait() || is_load;
        let read = read(&self.app);
        let since = std::mem::take(&mut self.since);
        let expected = if was_playing && (now > played || self.is_playing()) {
            self.played = Some(self.asked);
            (self.pads, self.used, self.free) = (<[Known; 2]>::default(), None, 0);
            self.waited = false;
            // What is held when a recording starts is let go of, also what another one holds.
            self.tape_is_up |= self.begins && played > PRESSED;
            self.check_tape(&read, (now > played).then_some(played))
        } else {
            self.follow(since, waits);
            // By the next step, so there are two right answers in the frame of a border.
            let (soon, late) = (self.known(false), self.known(true));
            (read == soon || read == late)
                .then_some(())
                .ok_or(format!("the machine gives {soon:?} or {late:?}"))
        };
        if let Err(what) = expected {
            let at = self.steps.len();
            self.wrong
                .get_or_insert(format!("{what}, read {read:?} after {at} steps"));
        }
        (self.begins, self.enters) = (false, false);
        if self.is_recording() && !waits {
            self.steps.push(read);
            self.ends_in_load = false;
        }
    }

    /// What the game reads while the tape plays, in its step or in a wait.
    fn check_tape(&self, read: &Read, step: Option<u64>) -> Result<(), String> {
        let Some(mut expected) = step.map(clean) else {
            let is_still = read
                .pads
                .iter()
                .all(|pad| pad.1 == 0.0 && !(pad.2 || pad.3 || pad.4));
            // In its load the gamepad of the recording is still there.
            let is_there = self.load_frames == 0 || read.in_hand == Some(IDS[0]);
            return (is_still && is_there)
                .then_some(())
                .ok_or("the steps wait".into());
        };
        expected.pads[0].2 &= !self.tape_is_up;
        if self.crosses && step == Some(LOAD) {
            // Nothing is held after a load, and no button tells that it went up.
            (expected.pads[0].1, expected.pads[0].2) = (0.0, false);
        }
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
        let mut count = 0;
        for (recording, live, ends_in_load) in std::mem::take(&mut self.made) {
            match InputRecording::from_json(&recording.to_json()) {
                Ok(recording) if !ends_in_load => {
                    self.play_again(&recording, &live, 0);
                    self.play_again(&recording, &live, 2);
                    count += 2;
                }
                Err(why) if ends_in_load && why.to_string().contains("no following step") => {}
                read => {
                    let wrong = format!("ends in a load: {ends_in_load}, its file: {read:?}");
                    self.wrong.get_or_insert(wrong);
                }
            }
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
