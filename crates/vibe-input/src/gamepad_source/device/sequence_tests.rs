//! Every short sequence of what two gamepads, the window and the runs of a recording do, checked
//! in each frame against a model of the machine (REQ-INPUT-021, criteria 1, 4, 5 and 6), and
//! each recording that it makes played again.

mod game;
mod machine;
mod tape;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use game::Game;

/// What happens in a sequence. Any number of them can come between two frames.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    /// What the first gamepad of the machine does, or the second: the button South and the
    /// right trigger.
    Connect(usize),
    Remove(usize),
    Press(usize),
    Release(usize),
    Pull(usize),
    Rest(usize),
    /// A stick of the second gamepad gives no number, whether it is there or not.
    Nonsense,
    Focus(bool),
    /// The borders of a recording that is made.
    Start,
    StartWithLoads,
    Stop,
    Load,
    Ready,
    Fail,
    /// The borders of a recording that plays.
    Play,
    PlayWithLoads,
    /// As the one before, and it has a load.
    PlayAcrossLoad,
    StopPlaying,
    /// The first picture of a game is prepared, and is there.
    Wait,
    GoOn,
    Frame,
}
use Op::*;

#[rustfmt::skip]
const OPS: [Op; 28] = [
    Connect(0), Remove(0), Press(0), Release(0), Pull(0), Rest(0),
    Connect(1), Remove(1), Press(1), Release(1), Pull(1), Rest(1),
    Focus(false), Focus(true), Nonsense,
    Start, StartWithLoads, Stop, Load, Ready, Fail,
    Play, PlayWithLoads, PlayAcrossLoad, StopPlaying, Wait, GoOn, Frame,
];

/// What was before a sequence. The first gamepad is connected and the second is not.
#[rustfmt::skip]
const BEFORE: [&[Op]; 14] = [
    &[Frame],
    &[Press(0), Pull(0), Frame],
    &[Connect(1), Pull(1), Frame],
    &[Press(0), Pull(0), Frame, Focus(false), Frame],
    &[Connect(1), Press(0), Pull(0), Frame, Start, Frame, Press(1)],
    &[StartWithLoads, Press(0), Pull(0), Frame],
    &[StartWithLoads, Press(0), Pull(0), Frame, Load, Frame],
    &[Start, Press(0), Pull(0), Frame, Wait, Frame],
    &[Press(0), Pull(0), Frame, Wait, Frame],
    &[Play, Frame, Press(0), Pull(0)],
    &[PlayWithLoads, Frame, Pull(0)],
    &[Play, Frame, Frame, Frame],
    &[PlayAcrossLoad, Frame, Frame, Start, Frame],
    &[PlayAcrossLoad, Frame, Frame, Frame, Frame],
];

/// Longer ones, each of which was wrong once: what comes before the first frame of a run, what is
/// done between a run that ended and the next one, and the first picture during a recording.
#[rustfmt::skip]
const LONGER: [&[Op]; 22] = [
    &[Press(0), Pull(0), Frame, StartWithLoads, Load, Focus(false), Fail, Frame, Frame],
    &[Press(0), Pull(0), Frame, StartWithLoads, Load, Focus(false), Stop, Frame, Frame],
    &[Press(0), Pull(0), Frame, StartWithLoads, Load, Remove(0), Fail, Frame, Frame],
    &[Press(0), Pull(0), Frame, StartWithLoads, Load, Release(0), Rest(0), Stop, Frame],
    &[Press(0), Pull(0), Frame, Play, Remove(0), StopPlaying, Frame, Frame],
    &[Press(0), Pull(0), Frame, PlayWithLoads, Load, Remove(0), StopPlaying, Frame, Frame],
    &[StartWithLoads, Frame, Load, Frame, Stop, Remove(0), Connect(1), Press(1), Pull(1), Play],
    &[StartWithLoads, Frame, Load, Frame, Fail, Remove(0), Connect(1), Press(1), Pull(1), Play],
    &[StartWithLoads, Frame, Load, Frame, Stop, Pull(0), PlayWithLoads],
    &[Remove(0), Frame, StartWithLoads, Load, Frame, Connect(0), Stop, Remove(0), Play],
    &[Connect(1), Start, Frame, Press(0), Frame, Wait, Frame, Press(1), Frame, GoOn, Frame],
    &[Start, Frame, Press(0), Frame, Wait, Frame, Release(0), Frame, GoOn, Frame],
    &[StartWithLoads, Frame, Press(0), Pull(0), Frame, Wait, Frame, Frame, GoOn, Frame],
    &[StartWithLoads, Press(0), Frame, Load, Frame, Release(0), Ready, Frame, Press(0)],
    &[Play, Frame, Frame, Frame, Wait, StartWithLoads, Frame, GoOn, Frame, Frame, Pull(0)],
    &[PlayWithLoads, Frame, Frame, Start, Frame, Frame, Stop, Frame],
    &[StartWithLoads, Press(0), Frame, PlayWithLoads, Frame, Frame, StopPlaying, Load, Frame],
    &[Start, PlayAcrossLoad, Frame, Frame, Frame, Frame, Frame, Frame],
    &[StartWithLoads, PlayAcrossLoad, Frame, Frame, Frame, Frame, Frame, Frame],
    &[PlayAcrossLoad, Frame, Frame, Frame, Start, Frame, Frame, Frame],
    &[PlayAcrossLoad, Frame, Frame, Frame, Frame, Start, Frame, Frame, Frame],
    &[Start, PlayAcrossLoad, Frame, Frame, Frame, Wait, Frame, Frame, GoOn, Frame, Frame],
];

#[derive(Default)]
struct Outcome {
    sequences: usize,
    replays: usize,
    wrong: Vec<String>,
}

/// Runs what comes after `word` too, up to `more` further operations.
fn follow(before: &[Op], word: &mut Vec<Op>, more: usize, outcome: &mut Outcome) {
    let mut game = Game::new();
    for &op in before.iter().chain(word.iter()) {
        assert!(game.can(op), "{op:?} is none in {before:?} {word:?}");
        game.run(op);
    }
    let next: Vec<Op> = OPS.into_iter().filter(|&op| game.can(op)).collect();
    // Two frames in a row are at the end of every sequence.
    let is_frame = word.last() == Some(&Frame);
    let next = next.into_iter().filter(|&op| !is_frame || op != Frame);
    outcome.replays += game.finish();
    outcome.sequences += 1;
    if let Some(wrong) = game.wrong {
        outcome.wrong.push(format!("{before:?} {word:?}: {wrong}"));
    }
    if more == 0 {
        return;
    }
    for op in next {
        word.push(op);
        follow(before, word, more - 1, outcome);
        word.pop();
    }
}

/// Every sequence of up to `length` operations after each of the beginnings, but those with two
/// frames in a row, on up to four threads. They are dealt out to `parts` tests, and this is the
/// one with the number `part`.
///
/// What the model foresees is what a game reads of the gamepads. Whether a run goes on it takes
/// from the run itself, so a run that ended too early would only leave less to check. That is
/// why the sequences and the replays are counted, and `counts` is how many there have to be. By
/// hand, `req_input_021_a_load_of_the_recording_that_plays_is_in_the_one_that_is_made` in
/// `tests/gamepad_recording.rs` has a run that must not end.
fn check(length: usize, (part, parts): (usize, usize), counts: (usize, usize)) {
    let mut tasks = Vec::new();
    for before in BEFORE {
        tasks.push((before, Vec::new(), 0));
        let firsts = OPS.map(|op| (before, vec![op], length - 1));
        tasks.extend(firsts.into_iter().filter(|(_, word, _)| {
            let mut game = Game::new();
            for &op in before {
                game.run(op);
            }
            game.can(word[0])
        }));
    }
    let tasks: Vec<_> = tasks.into_iter().skip(part).step_by(parts).collect();
    let (next, all) = (AtomicUsize::new(0), Mutex::new(Outcome::default()));
    let work = || {
        let mut own = Outcome::default();
        while let Some((before, word, more)) = tasks.get(next.fetch_add(1, Ordering::Relaxed)) {
            follow(before, &mut word.clone(), *more, &mut own);
        }
        let mut all = all.lock().expect("no thread failed");
        all.sequences += own.sequences;
        all.replays += own.replays;
        all.wrong.append(&mut own.wrong);
    };
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get().min(4));
    std::thread::scope(|scope| (0..threads).for_each(|_| drop(scope.spawn(work))));
    let mut all = all.into_inner().expect("no thread failed");
    println!("{} sequences, {} replays", all.sequences, all.replays);
    all.wrong.sort_by_key(|wrong| (wrong.len(), wrong.clone()));
    assert!(
        all.wrong.is_empty(),
        "{} of {} wrong:\n{}",
        all.wrong.len(),
        all.sequences,
        all.wrong[..all.wrong.len().min(40)].join("\n")
    );
    let is = (all.sequences, all.replays);
    assert_eq!(is, counts, "the sequences and the replays of part {part}");
}

#[test]
fn req_input_021_nothing_is_lost_or_left_at_the_borders_of_a_run() {
    let mut outcome = Outcome::default();
    for sequence in LONGER {
        follow(sequence, &mut Vec::new(), 0, &mut outcome);
    }
    let wrong = outcome.wrong;
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A test for each part of the sequences of up to three operations, since one that takes 30
/// seconds in the checks of a pull request is stopped. How many parts there are is counted here,
/// so none of them can be without its test. Behind each is how many sequences and replays it has:
/// with an operation more or less, or another beginning, they are other numbers.
macro_rules! short_sequences {
    ($($name:ident: $part:literal => $counts:expr,)*) => {
        const PARTS: usize = [$($part),*].len();
        const _: () = {
            let (parts, mut at) = ([$($part),*], 0);
            while at < PARTS {
                assert!(parts[at] == at, "each part has one test, in order");
                at += 1;
            }
        };
        $(
            /// Each is as the machine and as its replay.
            #[test]
            fn $name() {
                check(3, ($part, PARTS), $counts);
            }
        )*
    };
}

short_sequences! {
    req_input_021_every_short_sequence_01: 0 => (1659, 1848),
    req_input_021_every_short_sequence_02: 1 => (1841, 1904),
    req_input_021_every_short_sequence_03: 2 => (1865, 2072),
    req_input_021_every_short_sequence_04: 3 => (1652, 1896),
    req_input_021_every_short_sequence_05: 4 => (1531, 1774),
    req_input_021_every_short_sequence_06: 5 => (1654, 1796),
    req_input_021_every_short_sequence_07: 6 => (1892, 1360),
    req_input_021_every_short_sequence_08: 7 => (2056, 2332),
    req_input_021_every_short_sequence_09: 8 => (1980, 2252),
    req_input_021_every_short_sequence_10: 9 => (1781, 1276),
    req_input_021_every_short_sequence_11: 10 => (1760, 1472),
    req_input_021_every_short_sequence_12: 11 => (1984, 2386),
    req_input_021_every_short_sequence_13: 12 => (1804, 2822),
    req_input_021_every_short_sequence_14: 13 => (2017, 3158),
    req_input_021_every_short_sequence_15: 14 => (1679, 2666),
    req_input_021_every_short_sequence_16: 15 => (1992, 2540),
    req_input_021_every_short_sequence_17: 16 => (2155, 2650),
    req_input_021_every_short_sequence_18: 17 => (2078, 2544),
    req_input_021_every_short_sequence_19: 18 => (2064, 2542),
    req_input_021_every_short_sequence_20: 19 => (1618, 1970),
    req_input_021_every_short_sequence_21: 20 => (1571, 2162),
    req_input_021_every_short_sequence_22: 21 => (1478, 2916),
    req_input_021_every_short_sequence_23: 22 => (1767, 2964),
    req_input_021_every_short_sequence_24: 23 => (1865, 2432),
}

#[test]
#[ignore = "a long check: the same with one operation more, 198 seconds"]
fn req_input_021_every_longer_sequence_is_as_the_machine_and_as_its_replay() {
    check(4, (0, 1), (642_092, 882_734));
}
