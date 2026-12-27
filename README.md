<h1 align="center">
  <img src="tools/docs-site/visuals/vibe.svg" width="48" alt=""><br>
  Vibe Game Engine
</h1>

<p align="center">
  Build 3D and 2D games in Rust. Edit a scene while your game runs in the viewport.
</p>

<p align="center">
  <a href="https://docs-next.vibe-engine.com/"><strong>Manual</strong></a> ·
  <a href="https://docs-next.vibe-engine.com/getting-started/first-project.html">Your first project</a> ·
  <a href="https://docs-next.vibe-engine.com/rendering/overview.html">Rendering</a> ·
  <a href="https://docs-next.vibe-engine.com/reference/api.html">API</a> ·
  <a href="https://dev-next.vibe-engine.com/">Contributor handbook</a>
</p>

[![Relay, a glowing ring reflected in a lake between rocky cliffs](tools/docs-site/visuals/relay.png)](https://docs-next.vibe-engine.com/rendering/overview.html#explore-relay)

*Relay, rendered in Vibe.* [Explore the scene](#fly-through-relay) or [see how it was built](examples/game-from-scene/src/bin/relay/scene.rs).

**In development.** We’re preparing the first release. The manual and handbook follow `develop`. APIs and file formats may change. See [current features](https://docs-next.vibe-engine.com/getting-started/features.html) and [platform support](https://docs-next.vibe-engine.com/getting-started/specs.html#platforms).

## Quick start

Install [stable Rust](https://rustup.rs/) and Git. [Git LFS](https://git-lfs.com/) is needed only for the models of the games under `games/`. You need a desktop display and a GPU driver with Vulkan, Metal or DirectX 12. On Ubuntu, install `libasound2-dev` and `libudev-dev` too.

```sh
git clone https://github.com/100vibez/vibe-game-engine.git
cd vibe-game-engine
cargo run --locked -p simple-scene
```

Look for a red cube and a green sphere on a plane. The first build can take several minutes. No asset download is needed. [Build a scene in Rust](https://docs-next.vibe-engine.com/getting-started/quick-start.html#a-scene-in-code).

To [start in the editor](https://docs-next.vibe-engine.com/getting-started/first-project.html), run `cargo run --locked -p vibe-editor`. **Open only projects you trust.** Opening a project can run code before you press Play.

### Fly through Relay

Install Node.js 24 to generate the terrain on first launch. Run this from the repository root.

```sh
cargo run --locked -p game-from-scene --bin relay
```

Hold the right mouse button and drag to look around. Fly with **W A S D**. Press **B** to switch the ring’s bloom on and off, or **F** to compare reflections on the lake. [All controls and editor instructions](https://docs-next.vibe-engine.com/rendering/overview.html#explore-relay)

## Try a different scene

<table>
<tr>
<td width="50%"><a href="https://docs-next.vibe-engine.com/getting-started/a-small-2d-game.html#try-a-platformer"><img src="tools/docs-site/visuals/mid-jump.png" width="100%" alt="A jump between platforms in a pixel art level"></a></td>
<td width="50%"><a href="https://docs-next.vibe-engine.com/rendering/materials.html"><img src="tools/docs-site/visuals/study.png" width="100%" alt="A studio lighting study with metallic surfaces"></a></td>
</tr>
<tr>
<td><strong><a href="https://docs-next.vibe-engine.com/getting-started/a-small-2d-game.html#try-a-platformer">2D platformer</a></strong> · Build a level from tiles and follow the player with a pixel camera.</td>
<td><strong><a href="https://docs-next.vibe-engine.com/rendering/materials.html">Materials</a></strong> · See how roughness changes the highlights on metal.</td>
</tr>
</table>

Browse [all examples](examples/) or [build Sun Sort](https://docs-next.vibe-engine.com/getting-started/sun-sort.html), a keyboard game with a score and a replay loop.

## Contributing

Start with the [contributor guide](CONTRIBUTING.md) and [Git workflow](GIT_WORKFLOW.md). The [subsystem map](devlog/architecture/README.md) connects crates to their responsibilities. See [open issues](https://github.com/100vibez/vibe-game-engine/issues) for work in progress.

[MIT license](LICENSE)
