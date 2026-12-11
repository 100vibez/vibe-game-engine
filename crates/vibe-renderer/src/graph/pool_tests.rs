//! The pool on a real device. Skipped without a GPU.

use super::{BufferDesc, ResourcePool, TextureDesc, TextureHandle};

// REQ-RND-035: a pass keeps the bind groups of a texture only if it gets the texture again.
#[test]
fn a_frame_gets_the_resources_of_the_frame_before_in_the_same_order() {
    let Some(device) = crate::pass::test_device() else {
        return;
    };
    let mut pool = ResourcePool::new();
    let mut frame = |count| {
        let desc = TextureDesc::hdr_target(8, 8);
        let (lifetimes, handle) = (Default::default(), TextureHandle::new(0, 0));
        let mut texture = || {
            pool.acquire_texture(&device, &desc, &lifetimes, handle)
                .view
        };
        let textures: Vec<_> = (0..count).map(|_| texture()).collect();
        let mut buffer = || pool.acquire_buffer(&device, &BufferDesc::uniform(16));
        let buffers: Vec<_> = (0..count).map(|_| buffer()).collect();
        pool.recycle();
        (textures, buffers)
    };
    let first = frame(4);
    assert_eq!(frame(4), first);
    // Fewer are needed: the ones that are left over do not take turns with them.
    let (textures, buffers) = frame(2);
    assert_eq!(
        (&textures[..], &buffers[..]),
        (&first.0[..2], &first.1[..2])
    );
    assert_eq!(frame(2), (textures, buffers));
}
