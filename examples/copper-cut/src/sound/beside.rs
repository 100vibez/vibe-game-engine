//! What stands on a road and beside it that is heard as the car goes by. The first road has
//! its iron grate, its slate and its pools. A pack says in `sound.json` what its route has.

use std::path::Path;
use std::sync::Arc;

use serde_json::Value;
use vibe_engine::prelude::*;

use super::bed::Bed;

/// The file of a pack with what is heard beside its route.
pub const FILE: &str = "sound.json";
/// The version of the form that is read.
const VERSION: u64 = 1;
/// A fall is as loud as it gets up to this far from it, in metres, and from there on it is
/// half as loud at twice the distance.
const NEAR: f32 = 20.0;
/// Farther than this it is not heard, in metres.
const FAR: f32 = 300.0;

/// Water that falls over an edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    /// Its middle in the world, in metres.
    pub at: Vec3,
    /// How loud it is, 1 for a weir of 2 m.
    pub level: f32,
}

/// How a fall is heard from a place.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FallHeard {
    /// How loud, from 0 to its level.
    pub level: f32,
    /// How far it is, in metres.
    pub away: f32,
    /// From -1 at the left to 1 at the right.
    pub side: f32,
}

impl Fall {
    /// How it is heard at `place` by an ear whose right is towards `right`.
    #[must_use]
    pub fn heard(&self, place: Vec3, right: Vec3) -> FallHeard {
        let to = self.at - place;
        let away = to.length();
        // The last part of the way takes it to nothing, so that it does not break off.
        let fades = ((FAR - away) / (FAR / 2.0)).clamp(0.0, 1.0);
        FallHeard {
            level: self.level * (NEAR / away.max(NEAR)) * fades,
            away,
            side: to.normalize_or_zero().dot(right).clamp(-1.0, 1.0),
        }
    }
}

/// What a pack names.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OnRoute {
    /// The water that falls beside the route.
    pub falls: Vec<Fall>,
    /// What is heard everywhere along it.
    pub bed: Option<Arc<Bed>>,
}

/// What stands beside the road.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Beside {
    /// The iron grate, the slate and the pools of the first road, at its stations.
    #[default]
    FirstRoad,
    /// What the pack of a route names. Its stations are its own, so nothing of the first
    /// road is heard there.
    Route(OnRoute),
}

impl Beside {
    /// What the pack in `folder` names. A pack without the file names nothing.
    #[must_use]
    pub fn of_pack(folder: &Path) -> Self {
        let file = folder.join(FILE);
        if !file.exists() {
            return Self::Route(OnRoute::default());
        }
        let text = std::fs::read_to_string(&file).map_err(|error| error.to_string());
        let read = text.and_then(|text| read(&text, folder));
        Self::Route(read.unwrap_or_else(|error| {
            log::error!(
                "nothing is heard beside the route: {}: {error}",
                file.display()
            );
            OnRoute::default()
        }))
    }

    /// What is heard everywhere along the road.
    #[must_use]
    pub fn bed(&self) -> Option<Arc<Bed>> {
        match self {
            Self::FirstRoad => None,
            Self::Route(on_route) => on_route.bed.clone(),
        }
    }

    /// The loudest fall at a place.
    #[must_use]
    pub fn fall(&self, place: Vec3, right: Vec3) -> FallHeard {
        let Self::Route(OnRoute { falls, .. }) = self else {
            return FallHeard::default();
        };
        let heard = falls.iter().map(|fall| fall.heard(place, right));
        heard
            .max_by(|a, b| a.level.total_cmp(&b.level))
            .unwrap_or_default()
    }
}

/// What the text of the file of a pack in `folder` names.
///
/// # Errors
///
/// When it is of another version, when a fall has no place or no level, or when the recording
/// cannot be read.
pub fn read(text: &str, folder: &Path) -> Result<OnRoute, String> {
    let file: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if file["version"].as_u64() != Some(VERSION) {
        return Err(format!("not version {VERSION} of the form"));
    }
    let number = |value: &Value| value.as_f64().map(|number| number as f32);
    let fall = |fall: &Value| {
        let at = |axis: usize| number(&fall["at"][axis]);
        let level = number(&fall["level"]).filter(|level| (0.0..=2.0).contains(level))?;
        Some(Fall {
            at: Vec3::new(at(0)?, at(1)?, at(2)?),
            level,
        })
    };
    let falls = file["falls"].as_array().ok_or("no falls")?;
    let falls = falls.iter().map(fall).collect::<Option<Vec<_>>>();
    let falls = falls.ok_or("a fall has no place or no level from 0 to 2")?;
    let bed = match file.get("bed") {
        None => None,
        Some(bed) => {
            let name = bed["file"].as_str().ok_or("the bed names no file")?;
            let level = number(&bed["level"]).ok_or("the bed has no level")?;
            let bed = Bed::read(&folder.join(name), level.clamp(0.0, 4.0));
            Some(Arc::new(bed.map_err(|error| format!("{name}: {error}"))?))
        }
    };
    Ok(OnRoute { falls, bed })
}
