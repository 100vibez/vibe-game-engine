//! The route of the whole game, as the runs of REQ-DEMO-018 expect it: the checkpoints in
//! order, and the credits that the End shows on the way, compared with the manifest of the
//! content read on its own (REQ-DEMO-017, criterion 2). The runs in the test process and the
//! runs of a built program are held to the same route.

use super::common::manifest::{check, expected as manifest_entries, presented};
use vibe_demo::credits::{demo_pages, MANIFEST, NEXT};
use vibe_demo::menus::{MAIN_MENU, START};
use vibe_demo::replay::Milestone;

/// A checkpoint as the list expects it: its scene and milestone.
pub type Expected = (&'static str, Milestone);

/// The checkpoints of the whole game, in order.
pub fn expected() -> Vec<Expected> {
    use Milestone::*;
    let s = String::from;
    let mut list = vec![
        ("Menu", Arrived),
        ("Menu", Pressed(s(START))),
        ("Menu", Left(s("Courtyard"))),
        ("Courtyard", Arrived),
        ("Courtyard", Carried(s("Box"))),
        ("Courtyard", Plate(s("Plate"))),
        ("Courtyard", Opened(s("Gate"))),
        ("Courtyard", Touched(s("Exit"))),
        ("Courtyard", Left(s("Archive"))),
        ("Archive", Arrived),
        ("Archive", Carried(s("BoxLeft"))),
        ("Archive", Plate(s("PlateLeft"))),
        ("Archive", Carried(s("BoxRight"))),
        ("Archive", Plate(s("PlateRight"))),
        ("Archive", Opened(s("Gate"))),
        ("Archive", Lever(s("Lever"))),
    ];
    let lamp = |i: usize| ("Archive", Lamp(format!("ReadingLamp{i:02}")));
    list.extend((0..5).map(lamp));
    list.push(("Archive", Opened(s("PowerDoor"))));
    list.extend((5..14).map(lamp));
    list.extend([
        ("Archive", Touched(s("Exit"))),
        ("Archive", Left(s("Tower"))),
        ("Tower", Arrived),
        ("Tower", Carried(s("Crate1"))),
        ("Tower", Carried(s("Crate2"))),
        ("Tower", StoodOn(s("Crate3"))),
        ("Tower", StoodOn(s("Crate2"))),
        ("Tower", StoodOn(s("Lift"))),
        ("Tower", Departed(s("Board"))),
        ("Tower", Departed(s("Crown"))),
        ("Tower", Switch),
        ("Tower", Left(s("End"))),
        ("End", Arrived),
    ]);
    let turns = demo_pages().len() - 1;
    list.extend((0..turns).map(|_| ("End", Pressed(s(NEXT)))));
    list.extend([
        ("End", Pressed(s(MAIN_MENU))),
        ("End", Left(s("Menu"))),
        ("Menu", Arrived),
    ]);
    list
}

/// Whether the pages of the credits that a run showed, in order, are every entry of the
/// manifest, each once and in its order.
pub fn check_pages(pages: &[String]) -> Result<(), String> {
    let wanted = manifest_entries(MANIFEST);
    check(&presented(pages), &wanted).map_err(|error| format!("the credits shown: {error}"))
}
