# vibe-audio

Put an `AudioSource` on an entity to play a sound. For spatial audio, put an
`AudioListener` on the camera. The distance and direction to the listener affect
the volume and stereo balance. See [Audio](https://docs-next.vibe-engine.com/systems/audio)
for playback, groups and output settings.

## Set up a listener and two sources

A `vibe-engine` game loads sounds through `AssetPlugin` and plays them through
`AudioPlugin`. This example sets up the entities in a standalone app. For playback, add `CorePlugin`
for world transforms, supply the sound assets and run the app.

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
// Decode the music as it plays, at the same volume wherever the listener is.
world.spawn(
    AudioSource::new("music/menu.ogg")
        .in_group(AudioGroup::Music)
        .looping()
        .streaming()
        .not_spatial(),
);
```

For WAV and Ogg Vorbis files, `Sound` holds decoded samples. `StreamedSound` keeps
the file bytes in memory and decodes them during playback.

## Generate sounds

An `AudioSource` can also name a `.vsound` file. Its `SoundDescription` tells the
engine how to generate samples. A `.vsurface` file describes the sounds of impacts
on a surface. See [how to render a hit](https://docs-next.vibe-engine.com/systems/audio#sounds-of-surfaces-hits)
with `SurfaceSounds` and `ImpactDescription`.

## License

MIT License - see LICENSE file in repository root.
