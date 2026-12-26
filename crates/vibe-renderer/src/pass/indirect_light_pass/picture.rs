//! What happens to the light of the probes until it is in the picture.

use crate::gi::Picture;
use crate::pass::node::PassResources;
use crate::slots::Exposure;

/// What the frame does with the light of the probes until it is in the picture.
pub(super) fn picture_of(resources: &PassResources) -> Picture {
    /// The least contrast that the steps are counted with. With none, every light is grey.
    const LEAST_CONTRAST: f32 = 0.25;
    let config = &resources.settings.config;
    let brightest = match config.exposure {
        Exposure::Adapting(limits) => limits.highest.max(limits.lowest),
        Exposure::Fixed => 0.0,
    };
    let contrast = resources.reflection_probes.even_light.grade;
    let contrast = contrast.map_or(1.0, |grade| grade.contrast());
    Picture {
        exposure: resources.reflection_probes.exposure,
        after: config.output.exposure.exp2(),
        brightest: brightest.exp2(),
        contrast: contrast.max(LEAST_CONTRAST),
    }
}
