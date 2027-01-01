//! The folder of the unpacked kits: which tier of a kit is drawn, and the list of its parts.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;
use vibe_engine::assets::AssetRoot;
use vibe_engine::prelude::*;

/// The variable of the environment that names the folder of the unpacked kits.
pub const FOLDER: &str = "COPPER_KITS";
/// The folder of the kits when the environment names none.
const OWN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/kits");

/// The tier that only the car has, and the one that stands in for it in every other kit.
const FINEST: (&str, &str) = ("high", "mid");

/// The folder of the unpacked kits and the tier that is drawn.
#[derive(Debug, Clone)]
pub struct Kits {
    pub(super) folder: PathBuf,
    pub(super) tier: String,
    /// The folder of the scenery, when it is that of another route.
    pub(super) route: Option<PathBuf>,
}

/// Where the unpacked kits are: the folder that the environment names, or the one beside the
/// program.
#[must_use]
pub fn place() -> PathBuf {
    std::env::var_os(FOLDER).map_or_else(|| PathBuf::from(OWN), PathBuf::from)
}

impl Kits {
    /// The folder that the environment names or the one beside the program, with the tier
    /// that `COPPER_TIER` names (`high`, `mid` or `low`) or `mid`. `None` when there is no
    /// such folder.
    #[must_use]
    pub fn find() -> Option<Self> {
        let folder = place();
        let tier = std::env::var("COPPER_TIER").unwrap_or_else(|_| "mid".to_owned());
        let route = crate::route::folder();
        folder.is_dir().then_some(Self {
            folder,
            tier,
            route,
        })
    }

    /// The same kits with another tier of the car and the scenery.
    #[must_use]
    pub fn with_tier(mut self, tier: &str) -> Self {
        tier.clone_into(&mut self.tier);
        self
    }

    /// The folder of the unpacked kits.
    #[must_use]
    pub fn folder(&self) -> &std::path::Path {
        &self.folder
    }

    /// The root that the names of the model files start from.
    #[must_use]
    pub fn root(&self) -> AssetRoot {
        AssetRoot::new(&self.folder)
    }

    /// The newest version of a kit: of the folders `<name>-<number>`, the highest number.
    fn newest(&self, name: &str) -> Result<String, String> {
        let version = |entry: std::fs::DirEntry| {
            let file = entry.file_name().into_string().ok()?;
            let number = file.strip_prefix(name)?.strip_prefix('-')?;
            Some((number.parse::<u32>().ok()?, file))
        };
        let entries = std::fs::read_dir(&self.folder).map_err(|error| error.to_string())?;
        let newest = entries.flatten().filter_map(version).max();
        newest
            .map(|(_, file)| file)
            .ok_or_else(|| format!("no kit {name}-<number> in {}", self.folder.display()))
    }

    /// The tiers that are tried, in their order: the one that is asked for, and for `high`
    /// also `mid`. The body and the wheels of the car have a tier `high`, its cabin and
    /// the scenery have none.
    fn tiers(&self) -> impl Iterator<Item = &str> {
        let stand_in = (self.tier == FINEST.0).then_some(FINEST.1);
        std::iter::once(self.tier.as_str()).chain(stand_in)
    }

    /// The tier of a kit that is drawn: the first of [`tiers`](Self::tiers) that the kit
    /// has a folder for.
    pub(super) fn tier_of(&self, kit: &str) -> &str {
        let has = |tier: &&str| self.folder.join(kit).join(tier).is_dir();
        self.tiers().find(has).unwrap_or(&self.tier)
    }

    /// The file of an entry of the manifest, of its files by their tiers: that of the
    /// first of [`tiers`](Self::tiers) that it has, or the light model when `light` says so.
    pub(super) fn file_of<'a>(&self, files: &'a Value, light: bool) -> Option<&'a str> {
        if light {
            return files["low"].as_str();
        }
        self.tiers().find_map(|tier| files[tier].as_str())
    }

    /// The name of a file of the scenery, from the folder of the kits. That of another route is
    /// a whole path, which the engine reads as it is.
    pub(super) fn of_the_scenery(&self, file: &str) -> String {
        match &self.route {
            Some(route) => route.join(file).to_string_lossy().into_owned(),
            None => file.to_owned(),
        }
    }

    /// Reads a file with a name from the folder of the kits, or with a whole path.
    pub(super) fn json(&self, file: &str) -> Result<Value, String> {
        let file = self.folder.join(file);
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", file.display()))
    }

    /// The parts of a kit in the tier that is drawn.
    pub(super) fn parts(&self, name: &str) -> Result<BTreeMap<String, Part>, String> {
        let kit = self.newest(name)?;
        let folder = format!("{kit}/{}", self.tier_of(&kit));
        let list = self.json(&format!("{folder}/parts.json"))?;
        // A newer list has the parts under a key of their own.
        let list = list.get("parts").unwrap_or(&list).as_object();
        let list = list.ok_or("a list of parts is not a list")?;
        let read = |(part, value): (&String, &Value)| {
            let missing = |field| format!("the part {part} of {name} has no {field}");
            let read = Part {
                file: format!(
                    "{folder}/{}",
                    value["file"].as_str().ok_or(missing("file"))?
                ),
                parent: value["parent"].as_str().unwrap_or("root").to_owned(),
                pivot: vector(&value["pivot"]).ok_or(missing("pivot"))?,
                axis: vector(&value["axis"]).ok_or(missing("axis"))?,
                wrist: vector(&value["wrist"]),
            };
            Ok((part.clone(), read))
        };
        list.iter().map(read).collect()
    }
}

/// A part of a kit.
#[derive(Debug, Clone)]
pub(super) struct Part {
    pub(super) file: String,
    pub(super) parent: String,
    /// Where its origin is at rest, from the origin of the kit.
    pub(super) pivot: Vec3,
    /// The axis that it turns about.
    pub(super) axis: Vec3,
    /// Where the hand begins, for a forearm.
    pub(super) wrist: Option<Vec3>,
}

/// Three numbers of a list.
pub(super) fn vector(value: &Value) -> Option<Vec3> {
    let number = |index: usize| Some(value.get(index)?.as_f64()? as f32);
    Some(Vec3::new(number(0)?, number(1)?, number(2)?))
}
