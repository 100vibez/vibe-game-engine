# vibe-audio

Sound for the Vibe game engine: sounds and music from WAV and Ogg Vorbis files, played once or in a loop, with a volume and a pitch, in groups (music, effects) that a game turns up and down, and placed in the world, quieter with distance and from their side. It is built on [rodio](https://github.com/RustAudio/rodio), which stays inside this crate ([ADR-0027](../../docs/decisions/ADR-0027-sound.md)).

A game puts an `AudioSource` on an entity that makes a sound and an `AudioListener` on the camera. `AudioPlugin`, which `DefaultPlugins` of `vibe-engine` includes, plays them. Without a sound device the engine runs, plays nothing and says so once in the log.

The files of the sounds are assets ([ADR-0013](../../docs/decisions/ADR-0013-assets.md)): the `AssetPlugin` of `vibe-engine` reads and decodes them on its loading threads into the stores `Assets<Sound>` and `Assets<StreamedSound>`, and a source plays once its sound is there. This crate reads no file; an app with `AudioPlugin` and without `AssetPlugin` puts the sounds into the stores itself.

```rust
use vibe_audio::{AudioGroup, AudioListener, AudioPlugin, AudioSource};
use vibe_core::{App, GlobalTransform, Transform};

let mut app = App::new();
app.add_plugin(AudioPlugin);
let world = app.world_mut();
world.spawn((AudioListener::default(), Transform::default(), GlobalTransform::default()));
// A machine that hums, 3 m to the left.
world.spawn((
    AudioSource::new("sounds/hum.ogg").looping(),
    Transform::from_xyz(-3.0, 0.0, 0.0),
));
// Music, not placed in the world, read from its file while it plays.
world.spawn(
    AudioSource::new("music/menu.ogg")
        .in_group(AudioGroup::Music)
        .looping()
        .streaming()
        .not_spatial(),
);
```

How loud a sound placed in the world is, and from which side, is computed by pure functions that a game can call too: `distance_gain`, `pan_of`, `heard` and `channel_gains`.

## Documentation

[Audio](../../docs/systems/audio.md) in the book describes the components, the volumes, sound in the world and the output. [Features](../../docs/getting-started/features.md) lists what the engine can do today.

## License

MIT License - see LICENSE file in repository root.
