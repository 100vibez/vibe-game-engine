//! The look of a route that is driven from a pack: its sun and its sky are data of the pack
//! (`collision/route.json`), and the rest is set here, as the pack was judged with it.

use std::path::Path;
use std::sync::OnceLock;

use serde_json::Value;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{LocalExposureSettings, MeshLevels, QualityTier, Skybox};

use super::knob;
use crate::route::folder;

/// The numbers of the look that are not those of the first road, by the names of the
/// variables `COPPER_LOOK_<NAME>`: a clear dawn with thin mist, brighter than the morning
/// after the shower.
const NUMBERS: [(&str, f32); 14] = [
    ("EV", 12.02),
    ("SHADE", 590.0),
    ("KELVIN", 7650.0),
    ("CONTRAST", 1.02),
    ("SATURATION", 1.0),
    ("GLOW", 1.34),
    ("AIR", 1000.0),
    ("AIR_FALL", 0.06),
    ("AIR_FORWARD", 0.68),
    ("AIR_RED", 1.0),
    ("AIR_GREEN", 0.95),
    ("AIR_BLUE", 0.9),
    ("FOG_BASE", 35.0),
    ("CLEAR", 13.0),
];

/// The sun and the sky of a route.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RouteLook {
    /// The direction towards the sun, of length one.
    pub(super) towards_sun: Vec3,
    /// The colour of its light.
    pub(super) colour: Vec3,
    /// Its light on a surface that faces it, in lux.
    pub(super) lux: f32,
    /// The picture of the sky, with its brightness.
    pub(super) sky: Skybox,
}

impl RouteLook {
    /// Reads the sun and the sky of `route`, the content of `route.json` of the pack in
    /// `folder`.
    fn of(route: &Value, folder: &Path) -> Option<Self> {
        let number = |value: &Value| value.as_f64().map(|number| number as f32);
        let vector = |value: &Value| {
            let at = |index: usize| number(value.get(index)?);
            Some(Vec3::new(at(0)?, at(1)?, at(2)?))
        };
        let (sun, sky) = (&route["sun"], &route["sky"]);
        let picture = folder.join(sky["file"].as_str()?);
        Some(Self {
            towards_sun: vector(&sun["direction_to_sun"])?.try_normalize()?,
            colour: vector(&sun["colour"])?,
            lux: number(&sun["strength"])?,
            sky: Skybox {
                intensity: number(&sky["strength"])?,
                illuminance: number(&sky["illuminance"])?,
                rotation: number(&sky["turn"])?,
                ..Skybox::from_picture(picture.to_string_lossy())
            },
        })
    }

    /// Reads them from the pack in `folder`.
    fn read(folder: &Path) -> Result<Self, String> {
        let file = folder.join("collision/route.json");
        let said = |error: String| format!("{}: {error}", file.display());
        let text = std::fs::read_to_string(&file).map_err(|error| said(error.to_string()))?;
        let route = serde_json::from_str(&text).map_err(|error| said(error.to_string()))?;
        Self::of(&route, folder).ok_or_else(|| said("no sun or no sky".to_owned()))
    }
}

/// The look of the route that the environment names, read once, or `None` on the first road.
pub(super) fn chosen() -> Option<&'static RouteLook> {
    static CHOSEN: OnceLock<Option<RouteLook>> = OnceLock::new();
    let read = || {
        let look = RouteLook::read(&folder()?);
        look.map_err(|error| log::error!("the route keeps the light of the first road: {error}"))
            .ok()
    };
    CHOSEN.get_or_init(read).as_ref()
}

/// A number of the look of a route.
pub(super) fn number(name: &str) -> Option<f32> {
    chosen()?;
    let named = NUMBERS.iter().find(|(known, _)| *known == name);
    named.map(|(_, value)| *value)
}

/// The part of each stop that the light beside a bright spot stays darker by, inside a bright
/// region of the picture. The engine has 0.8. On this drive the sun on the edge of a wall is
/// such a spot and the mist of the gorge is what lies beside it: from the driver's seat at
/// 420 m a dark cloud stood in front of the viaduct. The stills of that seat, of 420 m and
/// 260 m from behind and of 600 m from the seat were drawn with 0.8, 0.5 and 0.2: the cloud
/// is gone only with 0.2, nothing burns out, and the sky over the gorge is a little paler.
const REGION_CONTRAST: f32 = 0.2;

/// How the bright regions of the picture are held down. `COPPER_LOOK_REGION` tries another
/// [`REGION_CONTRAST`].
pub(super) fn bright_regions() -> LocalExposureSettings {
    LocalExposureSettings {
        region_contrast: knob("REGION", REGION_CONTRAST),
        ..Default::default()
    }
}

/// How far the shadows of the sun reach on a route, in metres: it is seen farther ahead than
/// the first road.
pub(super) fn shadow_reach(level: QualityTier) -> f32 {
    match level {
        QualityTier::Low => 120.0,
        QualityTier::Medium => 200.0,
        _ => 260.0,
    }
}

/// The levels of detail of the models of a route. From the medium level on a model is as fine
/// as its size on the screen asks for: the plants of the pack were judged like that.
pub(super) fn mesh_levels(level: QualityTier) -> MeshLevels {
    MeshLevels::of(match level {
        QualityTier::Low => QualityTier::Low,
        QualityTier::Medium => QualityTier::High,
        finer => finer,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_sun_and_the_sky_of_a_route_come_from_its_pack() {
        let route = json!({
            "sun": {"direction_to_sun": [-3.0, 0.0, 4.0], "colour": [1, 0.5, 0.25], "strength": 40000},
            "sky": {"file": "dawn.hdr", "turn": 0, "strength": 3950, "illuminance": 0},
        });
        let look = RouteLook::of(&route, Path::new("/pack")).expect("it is whole");
        assert!(look
            .towards_sun
            .abs_diff_eq(Vec3::new(-0.6, 0.0, 0.8), 1e-6));
        assert_eq!(look.colour, Vec3::new(1.0, 0.5, 0.25));
        assert_eq!(look.lux, 40_000.0);
        assert_eq!(look.sky.picture.as_deref(), Some("/pack/dawn.hdr"));
        assert_eq!(look.sky.intensity, 3950.0);
        let mut without = route;
        without["sun"] = Value::Null;
        assert_eq!(RouteLook::of(&without, Path::new("/pack")), None);
    }

    #[test]
    fn a_number_of_a_route_is_not_that_of_the_first_road() {
        // No route is named in a test, so the first road keeps its look.
        assert_eq!(number("EV"), None);
        let twice = |(at, (name, _)): (usize, &(&str, f32))| {
            NUMBERS[at + 1..].iter().any(|(other, _)| other == name)
        };
        assert!(
            !NUMBERS.iter().enumerate().any(twice),
            "a name is there twice"
        );
    }
}
