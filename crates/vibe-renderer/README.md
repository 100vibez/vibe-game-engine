# vibe-renderer

`vibe-renderer` draws a scene with `wgpu`. In a game, `vibe-engine` collects
cameras, meshes, materials and lights from the world and passes them to the
renderer. Start with the [rendering guide](https://docs-next.vibe-engine.com/rendering/overview)
to set up a scene.

## Trace a frame

`RenderConfig` selects the features of the frame. `FrameFeatures::update`
applies that configuration. Each feature adds passes to the frame graph and
declares which textures it reads and writes. See
[Renderer Design](https://dev-next.vibe-engine.com/rendering/design#frame-graph)
for the order of the passes. For tests without a window, use
`RenderContext::new_headless` and render into your own texture.

## Change a rendering feature

1. Add a test in `crates/vibe-engine/tests/render_features/` that fails without
   the change.
2. Update the feature in `src/pipeline_builder/`. For a new implementation of
   a slot, add its variant in `src/slots.rs` and select it in `FrameFeatures`.
3. Check the [feature matrix](https://dev-next.vibe-engine.com/rendering/feature-matrix)
   and update the rendering guide and `devlog/status/rendering.md` as needed.

## License

MIT License - see the LICENSE file in the repository root.
