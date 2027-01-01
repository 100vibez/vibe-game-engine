//! The one way of a gamepad into the game (REQ-INPUT-021).
//!
//! What the gamepads do, and that the window gets or loses the focus, goes into one line when it
//! arrives. Nothing is decided then: whether a recording plays, begins, or ended in between is
//! known only in the frame. In the frame one system walks the line in order and makes the list
//! of what counts in this step. A border is in that list too, as the changes that it means: a
//! gamepad that is let go of, or is gone. The state of the game is made of that list, and a
//! recording keeps the same list, so a game that plays it reads the same.

use std::collections::BTreeSet;

use vibe_core::ecs::{EventReader, OptionalRes, Res, ResMut};
use vibe_core::{GamepadChange, WindowReport, World};

use crate::gamepad::is_valid;
use crate::recorder::StepsWait;
use crate::{Gamepads, InputPlayer, InputRecorder};

/// A gamepad by its number, and what happened to it.
type Change = (u32, GamepadChange);

#[derive(Debug, Clone, Copy)]
enum Said {
    Gamepad(Change),
    Focused(bool),
}

#[derive(Debug, Default)]
pub(crate) struct GamepadLine {
    /// What came since the last frame, each with the playing during which it came.
    line: Vec<(Option<u64>, Said)>,
    /// The gamepads of the machine, whatever plays.
    there: BTreeSet<u32>,
    /// The playing that the last frame was one of.
    played: Option<u64>,
    /// The steps waited in the last frame.
    waits: bool,
    /// What counts of the wait. It is part of the next step.
    waited: Vec<Change>,
    /// What counts in this step.
    step: Vec<WindowReport>,
}
vibe_core::resource!(GamepadLine);

impl GamepadLine {
    /// What a recording keeps of this step.
    pub(crate) fn step(&self) -> &[WindowReport] {
        &self.step
    }

    /// What a gamepad of the machine or of a recording does gets into the game here alone.
    pub(crate) fn apply(&mut self, pads: &mut Gamepads, (pad, change): Change) {
        // Being told again that one is connected, or gone, is nothing new.
        let is_new = match change {
            GamepadChange::Connected => pads.get(pad).is_none(),
            GamepadChange::Removed => pads.get(pad).is_some(),
            _ => is_valid(&change),
        };
        if is_new {
            self.put(pads, (pad, change));
        }
    }

    fn put(&mut self, pads: &mut Gamepads, (pad, change): Change) {
        pads.process(pad, change);
        self.step.push(WindowReport::Gamepad { pad, change });
    }

    fn note(&mut self, said: Said) {
        match said {
            Said::Gamepad((id, GamepadChange::Removed)) => self.there.remove(&id),
            Said::Gamepad((id, _)) => self.there.insert(id),
            Said::Focused(_) => false,
        };
    }

    /// What counts in this frame, in order: first what a border means that lies before it, then
    /// what came. `begins` is a recording.
    fn sort(
        &mut self,
        pads: &mut Gamepads,
        all: Vec<(Option<u64>, Said)>,
        playing: Option<u64>,
        begins: bool,
    ) -> Vec<Said> {
        let before = std::mem::replace(&mut self.played, playing);
        let is_other = before != playing;
        let mut said = Vec::new();
        if begins {
            // Its file knows nothing of what was before. Nobody can be asked how the sticks of a
            // recording that plays on stand.
            if playing.is_some() && !is_other {
                said.extend(pads.standing().into_iter().map(Said::Gamepad));
            }
            pads.forget();
            self.waited.clear();
        } else if is_other {
            // The gamepads of a recording are not those of the machine.
            let gone = GamepadChange::Removed;
            said.extend(pads.iter().map(|pad| Said::Gamepad((pad.id(), gone))));
            pads.ask();
        }
        if playing.is_some() {
            return said;
        }
        if begins || is_other {
            let change = GamepadChange::Connected;
            said.extend(self.there.iter().map(|&id| Said::Gamepad((id, change))));
        }
        // What came while the recording played was not for this game.
        let own = all
            .into_iter()
            .filter(|(during, _)| before.is_none() || *during != before);
        said.extend(own.map(|(_, said)| said));
        said
    }

    /// The game does not run in this frame, and reads nothing of a gamepad but which ones are
    /// connected. What is pressed is not told.
    fn wait(&mut self, pads: &mut Gamepads, said: Vec<Said>, plays: bool) {
        for said in said {
            let Said::Gamepad((id, change)) = said else {
                continue;
            };
            let change = match change {
                GamepadChange::Connected | GamepadChange::Removed => change,
                GamepadChange::Stands { .. } if plays => change,
                _ if pads.get(id).is_none() => GamepadChange::Connected,
                _ => continue,
            };
            pads.process(id, change);
            self.waited.push((id, change));
        }
        pads.take_all();
    }

    fn let_go(&mut self, pads: &mut Gamepads) {
        for change in pads.releases() {
            self.apply(pads, change);
        }
    }

    fn take_step(&mut self, pads: &mut Gamepads, said: Vec<Said>) {
        // Which ones are connected is known since the wait, but no step has it yet.
        for change in std::mem::take(&mut self.waited) {
            self.put(pads, change);
        }
        for said in said {
            match said {
                Said::Gamepad(change) => self.apply(pads, change),
                Said::Focused(false) => self.let_go(pads),
                // What was held without the focus counts again, as far as the reader knows it.
                Said::Focused(true) => pads.ask(),
            }
        }
    }
}

/// What a report says of a gamepad or of the focus. A value that is no number says nothing, also
/// not that its gamepad is there.
fn said(report: WindowReport) -> Option<Said> {
    match report {
        WindowReport::Gamepad { pad, change } => {
            is_valid(&change).then_some(Said::Gamepad((pad, change)))
        }
        WindowReport::Focused(focused) => Some(Said::Focused(focused)),
        _ => None,
    }
}

/// Puts a report into the line, if it is one of a gamepad or of the focus.
pub(crate) fn enter(world: &mut World, report: WindowReport) {
    let Some(said) = said(report) else {
        return;
    };
    let playing = world.resource::<InputPlayer>().playing();
    let mut line = world.resource_mut::<GamepadLine>();
    line.line.push((playing, said));
}

/// Walks the line, and makes the step of this frame of it. A recording that plays adds its own
/// after it.
pub(crate) fn walk(
    mut line: ResMut<GamepadLine>,
    mut pads: ResMut<Gamepads>,
    player: Res<InputPlayer>,
    recorder: Res<InputRecorder>,
    wait: OptionalRes<StepsWait>,
    mut reports: EventReader<WindowReport>,
) {
    pads.start_frame();
    line.step.clear();
    let playing = player.playing();
    let mut all = std::mem::take(&mut line.line);
    // A test can say what a gamepad does without a window.
    let sent = reports.read().copied();
    let sent = sent.filter(|report| matches!(report, WindowReport::Gamepad { .. }));
    all.extend(sent.filter_map(said).map(|said| (playing, said)));
    for (_, said) in &all {
        line.note(*said);
    }

    // At a load everything is let go of, in the game that plays a recording too (REQ-INPUT-020).
    let (enters, loads) = if player.steps() {
        (player.enters_load(), player.waits())
    } else {
        (recorder.enters_load(), recorder.waits())
    };
    if enters {
        // A recording that is made has to have it from a load that is not its own.
        if player.steps() {
            let let_go = pads.iter().map(|pad| (pad.id(), GamepadChange::LetGo));
            line.waited.extend(let_go);
        }
        pads.clear();
    }
    let counts = line.sort(&mut pads, all, playing, recorder.is_starting());

    let waits = wait.get().is_some() || loads;
    let waited = std::mem::replace(&mut line.waits, waits);
    if !waits {
        if waited || enters {
            pads.ask();
        }
        line.take_step(&mut pads, counts);
        return;
    }
    // What is held is let go of. In a recording that plays, that is in its next step already.
    if !waited && playing.is_none() {
        let releases = pads.releases();
        line.waited.extend(releases);
    }
    line.wait(&mut pads, counts, playing.is_some());
    // The load of the recording that plays is no wait for the one that is made.
    if player.steps() && wait.get().is_none() {
        line.take_step(&mut pads, Vec::new());
    }
}
