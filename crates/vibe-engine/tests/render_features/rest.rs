//! Waiting until the probes of bounced light rest, for the tests of large scenes.

use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::SceneBouncedLight;

/// More frames than the probes of any scene here need to rest.
const AT_MOST: u32 = 2400;
/// The size of the pictures that nobody looks at.
const UNSEEN: (u32, u32) = (160, 90);

/// Renders frames until the probes rest, and leaves pictures of `size`.
///
/// Nobody looks at these frames. So the probes measure up to 12 times in each, as before a game shows
/// a scene (REQ-RND-105), and the pictures are small. The probes measure the same at any size.
pub(crate) fn settle(renderer: &mut HeadlessRenderer, size: (u32, u32)) {
    renderer.resize(UNSEEN.0, UNSEEN.1);
    let world = renderer.world_mut();
    let light = world.get_resource::<SceneBouncedLight>().copied();
    let light = light.unwrap_or_default();
    world.insert_resource(SceneBouncedLight {
        rounds_before_picture: u32::MAX,
        ..light
    });
    renderer.measure_light().expect("the light is measured");
    renderer.world_mut().insert_resource(light);
    // Probes that came last may still measure.
    renderer.run(2).expect("frames should render");
    let mut frames = 2;
    while renderer.probes_rest() == Some(false) {
        assert!(frames < AT_MOST, "the probes do not rest");
        renderer.run(4).expect("frames should render");
        frames += 4;
    }
    renderer.resize(size.0, size.1);
}
