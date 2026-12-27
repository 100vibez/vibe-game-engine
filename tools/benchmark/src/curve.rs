//! How long the light that bounces takes after a change: the distance of each picture from the
//! final one, frame by frame (issue #1580).
//!
//! See the `README.md` of this tool.

mod alone;
mod cases;
mod film;
mod numbers;
mod scenes;
mod torch;
mod traced;

use std::path::Path;

use serde::Serialize;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    IndirectLight, LampShadows, QualityTier, RenderConfig, SceneBouncedLight, Smoothing, SunShadows,
};

use film::Change;
use numbers::Curve;
use scenes::Place;

/// Where the curves are written.
const FOLDER: &str = "target/benchmark/light-curve";
const SIZE: (u32, u32) = (640, 360);
/// Leaves out the temporal smoothing.
const NO_SMOOTHING: &str = "--no-smoothing";
/// Shows at once what was measured.
const NO_STEPS: &str = "--no-steps";
/// Carries the lamp through the scene, in place of the changes.
const TORCH: &str = "--torch";
/// Measures only what the GPU needs while the lamp is carried.
const TORCH_TIMES: &str = "--torch-times";
/// The size at which the times of the GPU are taken.
const TIMED_SIZE: (u32, u32) = (2560, 1440);
/// Draws the path-traced pictures that are missing.
const PATH_TRACED: &str = "--path-traced";

/// What is asked for: some scenes, some changes, and what is switched off.
#[derive(Debug, Default, PartialEq)]
struct Order {
    names: Vec<String>,
    smoothing_off: bool,
    steps_off: bool,
    path_traced: bool,
    torch: bool,
    torch_times: bool,
}

impl Order {
    fn read(arguments: &[String]) -> Result<Self, String> {
        let mut order = Self::default();
        let scenes = scenes::all();
        for argument in arguments {
            let known = scenes.iter().any(|place| place.name == argument)
                || Change::ALL.iter().any(|change| change.name() == argument);
            match argument.as_str() {
                NO_SMOOTHING => order.smoothing_off = true,
                NO_STEPS => order.steps_off = true,
                PATH_TRACED => order.path_traced = true,
                TORCH => order.torch = true,
                TORCH_TIMES => order.torch_times = true,
                _ if known => order.names.push(argument.clone()),
                _ => return Err(format!("no scene, change or option {argument}")),
            }
        }
        Ok(order)
    }

    /// Whether `name` is asked for: it is named, or none of its kind, `all`, is.
    fn wants<'a>(&self, name: &str, mut all: impl Iterator<Item = &'a str>) -> bool {
        self.names.iter().any(|own| own == name)
            || !all.any(|other| self.names.iter().any(|own| own == other))
    }

    /// The changes in their order. The first pictures of the scene always come first: the others
    /// begin when the light rests.
    fn changes(&self, place: &Place) -> Vec<Change> {
        let names = || Change::ALL.iter().map(|change| change.name());
        let mut changes = Change::ALL.to_vec();
        changes.retain(|change| {
            let first = *change == Change::NewScene;
            change.is_in(place) && (first || self.wants(change.name(), names()))
        });
        changes
    }

    fn config(&self, place: &Place) -> RenderConfig {
        let mut config = RenderConfig {
            indirect_light: IndirectLight::Probes,
            sun_shadows: SunShadows::of(QualityTier::High),
            lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
            smoothing: if self.smoothing_off {
                Smoothing::None
            } else {
                Smoothing::Temporal
            },
            ..Default::default()
        };
        config.debug.uniform_sky = Some(place.sky);
        config
    }
}

#[derive(Serialize)]
struct Report<'a> {
    scene: &'a str,
    change: &'a str,
    gpu: &'a str,
    size: (u32, u32),
    smoothing: bool,
    steps: bool,
    #[serde(flatten)]
    curve: &'a Curve,
    /// The final light of the parts, row by row, 1 for white.
    light: &'a [f32],
}

/// Films the scenes, prints a line for each change and writes its curve.
pub fn run(arguments: &[String]) -> Result<(), String> {
    let order = Order::read(arguments)?;
    std::fs::create_dir_all(FOLDER).map_err(|err| err.to_string())?;
    let torch = order.torch || order.torch_times;
    let head = if torch {
        ""
    } else {
        "scene  change     seen most/mean | within 10 %   5 %   2 % | last change  rests | largest step | from path-traced"
    };
    println!("{head}");
    let mut places = scenes::all();
    places.iter_mut().for_each(cases::extend);
    for place in &places {
        if order.wants(place.name, places.iter().map(|place| place.name)) {
            if order.torch_times {
                torch::times(place, order.config(place), TIMED_SIZE)?;
            } else if order.torch {
                carry_lamp(place, &order)?;
            } else {
                film_place(place, &order)?;
            }
        }
    }
    println!("Curves: {FOLDER}");
    Ok(())
}

/// A renderer for a place, with the light that bounces or without it.
fn renderer(place: &Place, order: &Order, bounced: bool) -> Result<HeadlessRenderer, String> {
    let (width, height) = SIZE;
    let mut config = order.config(place);
    if !bounced {
        config.indirect_light = IndirectLight::SkyOnly;
        config.debug.uniform_sky = Some(0.0);
    }
    let mut renderer = HeadlessRenderer::new(place.document.clone(), config, width, height)?;
    if order.steps_off {
        renderer.world_mut().insert_resource(SceneBouncedLight {
            largest_step: 0.0,
            ..Default::default()
        });
    }
    Ok(renderer)
}

fn carry_lamp(place: &Place, order: &Order) -> Result<(), String> {
    if std::env::var("VX_DRIFT").is_ok() {
        let mut one = renderer(place, order, true)?;
        film::prepare(place, &mut one);
        return torch::drift(place, &mut one);
    }
    if std::env::var("VX_FOLD").is_ok() {
        let mut one = renderer(place, order, true)?;
        film::prepare(place, &mut one);
        return torch::fold(place, &mut one);
    }
    if std::env::var("VX_ALONE").is_ok() {
        let mut whole = renderer(place, order, true)?;
        let (width, height) = SIZE;
        let mut config = order.config(place);
        config.debug.uniform_sky = Some(0.0);
        let mut dark = HeadlessRenderer::new(place.document.clone(), config, width, height)?;
        dark.world_mut().insert_resource(SceneBouncedLight { largest_step: 0.0, ..Default::default() });
        film::prepare(place, &mut whole);
        film::prepare(place, &mut dark);
        for (name, curve, error) in alone::run(place, &mut whole, &mut dark)? {
            println!("{:6} {name:10} within 10/5/2 %: {:5} {:5} {:5} rests {:5} | the sum from the whole measured at once: {:.1} %", place.name, curve.within[0], curve.within[1], curve.within[2], curve.rests, 100.0 * error);
            std::fs::write(format!("{FOLDER}/{}-{name}-alone.json", place.name), serde_json::to_string(&curve).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let mut both = (
        renderer(place, order, true)?,
        renderer(place, order, false)?,
    );
    film::prepare(place, &mut both.0);
    film::prepare(place, &mut both.1);
    let layer = if std::env::var("VX_LAYER").is_ok() {
        let mut config = order.config(place);
        config.debug.uniform_sky = Some(0.0);
        let mut dark = HeadlessRenderer::new(place.document.clone(), config, SIZE.0, SIZE.1)?;
        film::prepare(place, &mut dark);
        alone::only_lamp(&mut dark)?;
        Some(dark)
    } else { None };
    let found = torch::film(place, both, layer)?;
    found.print(place.name);
    let path = Path::new(FOLDER).join(format!("{}-torch.json", place.name));
    let json = serde_json::to_string(&found).map_err(|err| err.to_string())?;
    std::fs::write(&path, json).map_err(|err| format!("{}: {err}", path.display()))
}

fn film_place(place: &Place, order: &Order) -> Result<(), String> {
    let mut renderer = renderer(place, order, true)?;
    let gpu = renderer.gpu();
    film::film(
        place,
        &mut renderer,
        &order.changes(place),
        |state| traced::light(place, state, (SIZE, Path::new(FOLDER), order.path_traced)),
        |change, curve, light| {
            print(place.name, change.name(), &curve);
            let report = Report {
                scene: place.name,
                change: change.name(),
                gpu: &gpu,
                size: SIZE,
                smoothing: !order.smoothing_off,
                steps: !order.steps_off,
                curve: &curve,
                light,
            };
            let path = Path::new(FOLDER).join(format!("{}-{}.json", place.name, change.name()));
            let json = serde_json::to_string(&report).map_err(|err| err.to_string())?;
            std::fs::write(&path, json).map_err(|err| format!("{}: {err}", path.display()))
        },
    )
}

fn print(scene: &str, change: &str, curve: &Curve) {
    let seen = match curve.seen {
        Some((most, mean)) => format!("{most:6.1} {mean:6.1}"),
        None => "     -      -".to_string(),
    };
    let traced = match curve.traced {
        Some((parts, mean)) => format!("{:.1} % {:.1} %", 100.0 * parts, 100.0 * mean),
        None => "-".to_string(),
    };
    let [ten, five, two] = curve.within;
    println!(
        "{scene:6} {change:10} {seen}  | {ten:9} {five:7} {two:5} | {:11} {:6} | {:12.2} | {traced}",
        curve.last_change, curve.rests, curve.largest_step
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(arguments: &[&str]) -> Result<Order, String> {
        let arguments: Vec<_> = arguments.iter().map(ToString::to_string).collect();
        Order::read(&arguments)
    }

    #[test]
    fn an_order_names_scenes_changes_and_what_is_off() {
        let places = scenes::all();
        let hall = &places[1];
        let all = read(&[]).expect("an order");
        assert_eq!(all.changes(hall), Change::ALL);
        let order = read(&["hall", "sun", NO_STEPS]).expect("an order");
        assert_eq!(order.changes(hall), [Change::NewScene, Change::Sun]);
        assert!(order.steps_off && !order.smoothing_off);
        let names = || places.iter().map(|place| place.name);
        assert!(order.wants("hall", names()) && !order.wants("room", names()));
        assert!(all.wants("room", names()));
        assert!(read(&["cellar"]).is_err());
    }

    #[test]
    fn a_small_room_has_no_place_far_away() {
        let changes = read(&[]).expect("an order").changes(&scenes::all()[0]);
        assert!(!changes.contains(&Change::Camera) && changes.contains(&Change::Door));
    }
}
