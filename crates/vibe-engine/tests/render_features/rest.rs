//! Waiting until the probes of bounced light rest, for the tests of large scenes.

use vibe_engine::render::HeadlessRenderer;

/// More frames than the probes of any scene here need to rest.
const AT_MOST: u32 = 2400;
/// The size of the pictures that nobody looks at.
const UNSEEN: (u32, u32) = (160, 90);

/// Renders frames until the probes rest, and leaves pictures of `size`.
///
/// Nobody looks at these frames, so they are small: the probes measure the same at any size, and
/// drawing is most of the time on a computer without a GPU. More rounds in each frame, as before a
/// game shows a scene, would take longer there: the search for surfaces needs as many frames, and
/// each would send 12 times the rays.
pub(crate) fn settle(renderer: &mut HeadlessRenderer, size: (u32, u32)) {
    renderer.resize(UNSEEN.0, UNSEEN.1);
    renderer.run(2).expect("frames should render");
    let mut frames = 2;
    while renderer.probes_rest() == Some(false) {
        assert!(frames < AT_MOST, "the probes do not rest");
        renderer.run(4).expect("frames should render");
        frames += 4;
    }
    renderer.resize(size.0, size.1);
}
