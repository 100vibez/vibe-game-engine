//! A pack whose cell reads can fail, block or return damaged bytes.
use super::{town_pack, FIRST, SECOND};
use std::cell::Cell as Count;
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;
use town_pack::{
    game_reading, harbour::in_layer, point, scene, sources, yard::Gate, Pack, DISTANCES,
};
use vibe_engine::assets::AssetReader;
use vibe_engine::core::App;
use vibe_engine::prelude::WorldLoadSettings;

// The main thread of each game reports its failures. Keep parallel tests independent.
thread_local! { pub(super) static ERRORS: Count<usize> = const { Count::new(0) }; }
struct Errors;
impl log::Log for Errors {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        if record.level() == log::Level::Error
            && record.args().to_string().starts_with("The cell at level")
        {
            ERRORS.set(ERRORS.get() + 1);
        }
    }
    fn flush(&self) {}
}

#[derive(Clone, Copy)]
pub(super) enum Reply {
    Missing,
    Damaged,
    Original,
}

// Two separate units in one cell. The nearest edge from the left is x = 2.
pub(super) fn game(side: Option<&str>) -> (App, Gate, Arc<Mutex<Reply>>) {
    static LOGGER: Once = Once::new();
    LOGGER.call_once(|| {
        log::set_logger(&Errors).expect("only this test program sets a logger");
        log::set_max_level(log::LevelFilter::Error);
    });
    ERRORS.set(0);
    let pack = pack(side);
    let gate = Gate::default();
    let inner = gate.in_front_of(pack.reader());
    let reply = Arc::new(Mutex::new(Reply::Missing));
    let next = Arc::clone(&reply);
    let reader = AssetReader::new(move |file| {
        // Choose before waiting so a dropped read can return a stale error.
        let answer = *next.lock().expect("next answer");
        let bytes = inner.read(file)?;
        if !file.to_string_lossy().contains("/cells/") {
            return Ok(bytes);
        }
        match answer {
            Reply::Missing => Err(std::io::ErrorKind::NotFound.into()),
            Reply::Damaged => Ok(vec![0]),
            Reply::Original => Ok(bytes),
        }
    });
    let settings = WorldLoadSettings {
        budget: Duration::ZERO,
        ..DISTANCES
    };
    (game_reading(reader, settings), gate, reply)
}

fn pack(side: Option<&str>) -> Pack {
    let place = |n, name, x| {
        let entity = point(n, name, x, 2.0);
        match side {
            Some(layer) => in_layer(entity, layer),
            None => entity,
        }
    };
    let make = |n| {
        scene(
            "Place",
            vec![
                place(n, "One", 2.0),
                place(n + 1, "Two", 3.0),
                place(n + 2, "Far", 22.0),
            ],
        )
    };
    let source = sources(vec![(FIRST, make(10)), (SECOND, make(20))]);
    Pack::build(&[], town_pack::worlds(&[FIRST, SECOND]), &source).expect("packed")
}
