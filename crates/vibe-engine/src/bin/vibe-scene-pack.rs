//! Builds a pack of runtime scenes from text scenes, with the component types of the
//! engine (REQ-SCENE-026, criterion 9).
//!
//! ```text
//! vibe-scene-pack --pack scenes.vpack levels/one.vscene levels/two.vscene
//! ```
//!
//! A scene is named by its path from the working directory, as a game names it. A game
//! that has component types of its own calls [`vibe_engine::build_scene_pack_files`] with
//! its registry in place of this program.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;

use vibe_engine::scene::SceneSources;
use vibe_engine::{
    build_scene_pack_files, component_registry, PartUnits, ScenePackError, ScenePackReport,
    ScenePackSettings, UnitEntity,
};

const USAGE: &str = "\
Usage: vibe-scene-pack --pack <file> [options] <scene>...

Builds a pack of runtime scenes from text scenes, with the component types of the
engine. A scene is named by its path from the working directory, as the game names it.

  --pack <file>           The pack file that is written.
  --index <file>          The index file. Without it: the pack file with the ending .vidx.
  --kept <folder>         Keep what was built in this folder, and build again only the
                          scenes that changed.
  --every-scene           Build every scene, also one that the folder of --kept has.
  --warnings-are-errors   Stop for a warning, and write nothing.
  --units                 Also print the units of each scene: how many, how many
                          entities, and the trees and references of the largest.
  -h, --help              Print this text.

The program ends with 0 when the pack is built, with 1 when a scene cannot be built or
the pack cannot be written, and with 2 when the arguments are wrong.";

/// The code of a build that failed.
const FAILED: u8 = 1;
/// The code of arguments that are wrong.
const WRONG_ARGUMENTS: u8 = 2;

/// What the program was asked to build.
struct Build {
    scenes: Vec<String>,
    pack: PathBuf,
    index: PathBuf,
    settings: ScenePackSettings,
    units: bool,
}

/// What the arguments ask for.
enum Asked {
    Help,
    Build(Build),
}

/// The arguments as they are read, before they are checked together.
#[derive(Default)]
struct Given {
    scenes: Vec<String>,
    pack: Option<PathBuf>,
    index: Option<PathBuf>,
    settings: ScenePackSettings,
    units: bool,
    help: bool,
}

/// Takes the next argument as the file of `option`, which can be given once.
fn file_of(
    option: &str,
    arguments: &mut impl Iterator<Item = String>,
    place: &mut Option<PathBuf>,
) -> Result<(), String> {
    let Some(value) = arguments.next() else {
        return Err(format!("{option} needs a value."));
    };
    match place.replace(PathBuf::from(value)) {
        Some(_) => Err(format!("{option} is given twice.")),
        None => Ok(()),
    }
}

impl Given {
    /// Reads the arguments of the program, without its name.
    fn read(mut arguments: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut given = Self::default();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--pack" => file_of(&argument, &mut arguments, &mut given.pack)?,
                "--index" => file_of(&argument, &mut arguments, &mut given.index)?,
                "--kept" => file_of(&argument, &mut arguments, &mut given.settings.kept_in)?,
                "--every-scene" => given.settings.build_every_scene = true,
                "--warnings-are-errors" => given.settings.warnings_are_errors = true,
                "--units" => given.units = true,
                "-h" | "--help" => given.help = true,
                option if option.starts_with('-') => {
                    return Err(format!("There is no option {option}."));
                }
                _ => given.scenes.push(argument),
            }
        }
        Ok(given)
    }

    /// Checks the arguments together.
    fn asked(self) -> Result<Asked, String> {
        if self.help {
            return Ok(Asked::Help);
        }
        let Some(pack) = self.pack else {
            return Err("The pack file is not given: --pack <file>.".to_owned());
        };
        if self.scenes.is_empty() {
            return Err("No scene is given.".to_owned());
        }
        if self.settings.build_every_scene && self.settings.kept_in.is_none() {
            return Err("--every-scene needs the folder of --kept.".to_owned());
        }
        Ok(Asked::Build(Build {
            scenes: self.scenes,
            index: self.index.unwrap_or_else(|| pack.with_extension("vidx")),
            pack,
            settings: self.settings,
            units: self.units,
        }))
    }
}

impl Build {
    /// Builds the pack with the component types of the engine.
    fn run(&self) -> Result<ScenePackReport, ScenePackError> {
        build_scene_pack_files(
            &self.scenes,
            &SceneSources::files(),
            &component_registry(),
            self.settings.clone(),
            &self.pack,
            &self.index,
        )
    }

    /// Prints the warnings of the scenes as errors of the program, and what was built.
    fn print(&self, report: &ScenePackReport) {
        for scene in &report.scenes {
            for warning in &scene.warnings {
                eprintln!("warning: scene '{}': {warning}", scene.name);
            }
        }
        for scene in &report.scenes {
            let how = if scene.built { "built" } else { "kept" };
            println!("{}: {how}", scene.name);
        }
        let count = match report.scenes.len() {
            1 => "1 scene".to_owned(),
            many => format!("{many} scenes"),
        };
        let how = if report.pack.written {
            "written"
        } else {
            "as it was"
        };
        println!("{}: {count}, {how}", self.pack.display());
        if self.units {
            report.units.iter().for_each(print_units);
        }
    }
}

/// A number with the word for one or for many.
fn counted(number: usize, one: &str, many: &str) -> String {
    match number {
        1 => format!("1 {one}"),
        number => format!("{number} {many}"),
    }
}

/// An entity as the units name it: its name and id, and for an entity of an instance the
/// ids on the way to it.
fn named(entity: &UnitEntity) -> String {
    let named = format!("{} ({})", entity.name, entity.id);
    if entity.source_ids.is_empty() {
        return named;
    }
    let way: Vec<String> = entity.source_ids.iter().map(ToString::to_string).collect();
    format!("{named}, from the instance {}", way.join(" / "))
}

/// Prints the units of a part (REQ-SCENE-055): their number, the entities, and the trees
/// and references of the largest unit.
fn print_units(part: &PartUnits) {
    let units = counted(part.units, "unit", "units");
    let entities = counted(part.entities, "entity", "entities");
    println!(
        "units of {}: {units}, {entities}, the largest has {}",
        part.entry, part.largest
    );
    let Some(largest) = &part.largest_unit else {
        return;
    };
    for root in &largest.roots {
        let tree = counted(root.tree, "entity", "entities");
        println!("  tree {}: {tree}", named(&root.entity));
    }
    let roots: HashMap<uuid::Uuid, String> = largest
        .roots
        .iter()
        .map(|root| (root.entity.id, named(&root.entity)))
        .collect();
    let root_name = |id: uuid::Uuid| roots.get(&id).cloned().unwrap_or_else(|| id.to_string());
    for join in &largest.joins {
        println!(
            "  reference from {} to {} joins the trees {} and {}",
            named(&join.from),
            named(&join.to),
            root_name(join.from_root),
            root_name(join.to_root)
        );
    }
}

fn main() -> ExitCode {
    let asked = Given::read(std::env::args().skip(1)).and_then(Given::asked);
    let build = match asked {
        Ok(Asked::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Asked::Build(build)) => build,
        Err(wrong) => {
            eprintln!("{wrong}\n\n{USAGE}");
            return ExitCode::from(WRONG_ARGUMENTS);
        }
    };
    match build.run() {
        Ok(report) => {
            build.print(&report);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(FAILED)
        }
    }
}
