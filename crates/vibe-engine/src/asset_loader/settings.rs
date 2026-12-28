//! What the import settings beside a file say about the asset in it.

use vibe_assets::{AssetReader, ImportSettings};

/// The import settings beside a file, such as how textures are made from its pictures
/// (REQ-RND-038, REQ-RND-041). Settings that cannot be read do not keep the asset from being
/// loaded.
pub(super) fn import_settings(reader: &AssetReader, file: &str) -> ImportSettings {
    let settings = ImportSettings::beside(reader, file).unwrap_or_else(|err| {
        log::error!("The import settings of '{file}' are not used: {err}");
        None
    });
    settings.unwrap_or_default()
}

/// The sizes at which the levels of detail of a model change, from its import settings. Sizes
/// that cannot be used are reported and left out (REQ-RND-155, criterion 2).
pub(super) fn level_sizes(settings: ImportSettings, file: &str) -> Vec<f32> {
    let sizes = settings.lod_sizes.unwrap_or_default();
    if vibe_assets::are_level_sizes(&sizes) {
        return sizes;
    }
    log::warn!(
        "The import settings of '{file}' ask for the level sizes {sizes:?}. They must be above 0 \
         and get smaller, so the sizes of the engine are used."
    );
    Vec::new()
}

/// The luminance of an emissive value of 1 in a model, if its settings give one that can be
/// used (REQ-RND-059).
pub(super) fn emissive_luminance(settings: &ImportSettings, file: &str) -> Option<f32> {
    let luminance = settings.emissive_luminance?;
    if luminance.is_finite() && luminance >= 0.0 {
        return Some(luminance);
    }
    log::error!(
        "The emissive luminance {luminance} of '{file}' is not used: it is not a luminance"
    );
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-059, criterion 4
    #[test]
    fn only_a_luminance_is_taken_from_the_settings() {
        let with = |luminance| ImportSettings {
            emissive_luminance: luminance,
            ..Default::default()
        };
        let taken = |luminance| emissive_luminance(&with(luminance), "lamp.gltf");
        assert_eq!(taken(Some(250.0)), Some(250.0));
        assert_eq!(taken(Some(0.0)), Some(0.0));
        assert_eq!(taken(None), None);
        assert_eq!(taken(Some(-1.0)), None);
        assert_eq!(taken(Some(f32::NAN)), None);
        assert_eq!(taken(Some(f32::INFINITY)), None);
    }

    // REQ-RND-155, criterion 2
    #[test]
    fn req_rnd_155_only_sizes_that_get_smaller_are_taken_from_the_settings() {
        let taken = |sizes: Option<Vec<f32>>| {
            let settings = ImportSettings {
                lod_sizes: sizes,
                ..Default::default()
            };
            level_sizes(settings, "tree.glb")
        };
        assert_eq!(taken(Some(vec![0.4, 0.1])), [0.4, 0.1]);
        assert!(taken(None).is_empty());
        assert!(taken(Some(vec![0.1, 0.4])).is_empty());
    }
}
