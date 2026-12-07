# vibe-audio

Audio playback for the Vibe game engine.

## Status: Planned

This crate is currently a placeholder. Audio implementation is planned for Phase 6 of development.

## Planned Features

### Audio Sources

```rust
#[derive(Asset)]
pub struct AudioSource {
    pub data: Vec<u8>,
    pub format: AudioFormat,
    pub sample_rate: u32,
    pub channels: u8,
}

pub enum AudioFormat {
    Wav,
    Ogg,
    Mp3,
}
```

### Audio Player Component

```rust
pub struct AudioPlayer {
    pub source: Handle<AudioSource>,
    pub volume: f32,
    pub pitch: f32,
    pub looping: bool,
    pub state: PlaybackState,
}
component!(AudioPlayer);

pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}
```

### Audio Context Resource

```rust
pub struct AudioContext {
    // Platform-specific audio backend
}
resource!(AudioContext);

impl AudioContext {
    pub fn play(&mut self, source: &AudioSource) -> AudioHandle;
    pub fn play_looped(&mut self, source: &AudioSource) -> AudioHandle;
    pub fn stop(&mut self, handle: AudioHandle);
    pub fn set_volume(&mut self, handle: AudioHandle, volume: f32);
    pub fn set_master_volume(&mut self, volume: f32);
}
```

## Planned Usage

```rust
use vibe_audio::prelude::*;

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    // Load audio assets
    let jump_sound = asset_server.load("sounds/jump.ogg");
    let music = asset_server.load("music/theme.ogg");

    // Background music entity
    commands.spawn((
        Name::new("Background Music"),
        AudioPlayer {
            source: music,
            volume: 0.5,
            looping: true,
            ..default()
        },
    ));
}

fn play_jump_sound(
    keyboard: Res<Keyboard>,
    audio: Res<AudioContext>,
    sounds: Res<GameSounds>,
) {
    if keyboard.just_pressed(KeyCode::Space) {
        audio.play(&sounds.jump);
    }
}
```

## Implementation Plan

### Phase 6.1: Native Backend
- Integrate `rodio` for desktop platforms
- Audio device initialization
- Basic playback (play, stop, pause)

### Phase 6.2: Web Backend
- Web Audio API via `web-sys`
- AudioContext management
- Cross-browser compatibility

### Phase 6.3: Asset Loading
- WAV file loading
- OGG Vorbis decoding
- Async loading support

### Phase 6.4: Playback Features
- Volume control
- Pitch adjustment
- Looping
- Fade in/out

### Phase 6.5: Spatial Audio (Optional)
- 3D positioned sounds
- Distance attenuation
- Panning

## Platform Support

| Platform | Backend |
|----------|---------|
| Windows | rodio (WASAPI) |
| macOS | rodio (CoreAudio) |
| Linux | rodio (ALSA/PulseAudio) |
| Web | Web Audio API |
| iOS | rodio (CoreAudio) |
| Android | rodio (OpenSL ES) |

## Audio Format Support

| Format | Status |
|--------|--------|
| WAV | Planned |
| OGG Vorbis | Planned |
| MP3 | Planned |
| FLAC | Planned |

## Dependencies

- `rodio` - Native audio playback
- `web-sys` - Web Audio API bindings
- `vibe-core` - Core ECS
- `vibe-assets` - Asset loading

## Best Practices

### 1. Preload Common Sounds

```rust
struct GameSounds {
    jump: Handle<AudioSource>,
    coin: Handle<AudioSource>,
    explosion: Handle<AudioSource>,
}
resource!(GameSounds);
```

### 2. Pool One-Shot Sounds

For sounds that play frequently, use a pool to avoid allocation.

### 3. Compress Music

Use OGG for background music to reduce file size and memory usage.

### 4. Adjust Volume Levels

Provide separate controls for music, SFX, and master volume.

## License

MIT License - see LICENSE file in repository root.
