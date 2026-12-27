//! Finds jumps and flicker of the picture along walks of the camera (issue #1354).
//!
//! See the `README.md` of this tool.

pub mod compare;
mod film;
pub mod findings;
#[cfg(test)]
#[path = "../../../crates/vibe-engine/tests/gpu_driver/mod.rs"]
mod gpu_driver;
mod street;
mod walks;

use std::path::{Path, PathBuf};

use serde::Serialize;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::scene::SceneDocument;

use film::{film, Found};
use walks::{Walk, Walks};

/// Where the reports and the pictures are written.
const FOLDER: &str = "target/benchmark/stability";
/// Frames whose pictures are kept, for example `--pictures=88,89`.
const PICTURES: &str = "--pictures=";
/// Jumps that are printed for each walk. The report has all.
const PRINTED: usize = 8;

/// Prints warnings and errors, but not the many warnings of the graphics driver.
struct Messages;

impl log::Log for Messages {
    fn enabled(&self, about: &log::Metadata<'_>) -> bool {
        about.level() == log::Level::Error || !about.target().starts_with("wgpu")
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            eprintln!("{}: {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

/// What is asked for on the command line: a file with walks, the names of some of them, and
/// the frames whose pictures are kept.
#[derive(Debug, Default, PartialEq)]
struct Order {
    file: PathBuf,
    names: Vec<String>,
    pictures: Vec<usize>,
}

impl Order {
    fn read(arguments: &[String]) -> Result<Self, String> {
        let mut order = Self::default();
        for argument in arguments {
            if let Some(frames) = argument.strip_prefix(PICTURES) {
                let frames = frames.split(',').map(str::parse);
                order.pictures = frames
                    .collect::<Result<_, _>>()
                    .map_err(|err| format!("{argument}: {err}"))?;
            } else if argument.starts_with("--") {
                return Err(format!("unknown option {argument}"));
            } else if order.file.as_os_str().is_empty() {
                order.file = argument.into();
            } else {
                order.names.push(argument.clone());
            }
        }
        if order.file.as_os_str().is_empty() {
            return Err("name a file with walks".to_string());
        }
        Ok(order)
    }

    /// The walks that are asked for. A name that the file does not have is an error.
    fn choose<'a>(&self, walks: &'a [Walk]) -> Result<Vec<&'a Walk>, String> {
        if self.names.is_empty() {
            return Ok(walks.iter().collect());
        }
        let find = |name: &String| {
            let found = walks.iter().find(|walk| walk.name == *name);
            found.ok_or_else(|| format!("no walk has the name {name}"))
        };
        self.names.iter().map(find).collect()
    }
}

#[derive(Serialize)]
struct Report<'a> {
    walk: &'a str,
    gpu: String,
    size: (u32, u32),
    #[serde(flatten)]
    found: &'a Found,
}

/// Films the walks of a file, prints what was found and writes a report for each walk.
pub fn run(arguments: &[String]) -> Result<(), String> {
    // A model that cannot be loaded is only a message of the engine.
    log::set_logger(&Messages).map_err(|err| err.to_string())?;
    log::set_max_level(log::LevelFilter::Warn);
    let order = Order::read(arguments)?;
    let walks: Walks = parse(&order.file)?;
    let folder = order.file.parent().unwrap_or(Path::new(""));
    let render: serde_json::Value = parse(&folder.join(&walks.render))?;
    let stem = order.file.file_stem().unwrap_or_default();
    let out = Path::new(FOLDER).join(stem);
    std::fs::create_dir_all(&out).map_err(|err| err.to_string())?;
    for walk in order.choose(&walks.walks)? {
        let scene = scene(&walks.scene, folder)?;
        let config = walk.choices(&render)?.config();
        let mut renderer = HeadlessRenderer::new(scene, config, walks.size.0, walks.size.1)?;
        let found = film(
            &mut renderer,
            walk,
            |_, _| {},
            |frame, picture| {
                if !order.pictures.contains(&frame) {
                    return Ok(());
                }
                let path = out.join(format!("{}-{frame:04}.png", walk.name));
                picture.save(path).map_err(|err| err.to_string())
            },
        )?;
        print(&walk.name, &found);
        let report = Report {
            walk: &walk.name,
            gpu: renderer.gpu(),
            size: walks.size,
            found: &found,
        };
        let path = out.join(format!("{}.json", walk.name));
        let json = serde_json::to_string_pretty(&report).map_err(|err| err.to_string())?;
        std::fs::write(&path, json).map_err(|err| format!("{}: {err}", path.display()))?;
    }
    println!("Reports: {}", out.display());
    Ok(())
}

fn parse<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path);
    let text = text.map_err(|err| format!("{}: {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| format!("{}: {err}", path.display()))
}

fn scene(name: &str, folder: &Path) -> Result<SceneDocument, String> {
    match name {
        "street" => Ok(street::street()),
        file => parse(&folder.join(file)),
    }
}

fn print(name: &str, found: &Found) {
    let (plain, flicker) = (&found.plain, &found.flicker);
    let ((least_at, least), (all_at, all)) = (plain.least_compared, plain.largest_step_of_all);
    let one = plain.largest_step;
    println!("{name}:");
    println!(
        "  compared {:.1} % of the picture, in frame {least_at} only {:.1} %",
        plain.compared * 100.0,
        least * 100.0
    );
    if one.step == 0.0 {
        println!("  nothing changed");
    } else {
        println!(
            "  largest step of a part {:+.1} in frame {}, x {}, y {}; of the whole picture {all:+.2} in frame {all_at}",
            one.step, one.frame, one.place.0, one.place.1
        );
    }
    println!("  {} jumps", found.jumps.len());
    for jump in found.jumps.iter().take(PRINTED) {
        let [left, top, right, bottom] = jump.place;
        println!(
            "    frame {:4}: {:+6.1} over {:4} parts, x {left} to {right}, y {top} to {bottom}",
            jump.frame, jump.step, jump.parts
        );
    }
    println!(
        "  flicker: pixels {:.3}, parts {:.3}, worst 1 % {:.3}, {} parts above 0.5",
        flicker.pixels, flicker.parts, flicker.worst_percent, flicker.flickering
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
    fn an_order_names_a_file_walks_and_pictures() {
        let order = read(&["a/walks.json", "--pictures=88,89", "slow", "still"]);
        let expected = Order {
            file: "a/walks.json".into(),
            names: vec!["slow".to_string(), "still".to_string()],
            pictures: vec![88, 89],
        };
        assert_eq!(order, Ok(expected));
    }

    #[test]
    fn a_wrong_order_is_an_error() {
        for wrong in [
            &[][..],
            &["--pictures=1"],
            &["a", "--pictures=x"],
            &["a", "--fast"],
        ] {
            assert!(read(wrong).is_err(), "{wrong:?}");
        }
        let order = read(&["a", "gone"]).expect("an order");
        assert!(order.choose(&[]).is_err());
    }

    #[test]
    fn the_walks_of_this_repository_can_be_read() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("stability");
        let walks: Walks = parse(&folder.join("street.json")).expect("walks");
        let render = parse(&folder.join(&walks.render)).expect("render settings");
        assert!(!walks.walks.is_empty());
        for walk in &walks.walks {
            assert!(walk.choices(&render).is_ok(), "{}", walk.name);
        }
        assert!(scene(&walks.scene, &folder).is_ok());
    }
}
