//! Each kind of asset that the first tests do not have, by its identity (REQ-ASSET-014).
//!
//! Every file is moved after its name was made, and the names have no hint, so a name tells
//! nothing of the place or of the kind of its file.

use vibe_engine::audio::{AudioOutputKind, SoundDescription};

use super::*;

const FONT: &[u8] = include_bytes!("../../../vibe-editor/assets/fonts/Inter-Regular.ttf");
const JUMP: &str = include_str!("../../../../assets/sounds/jump.vsound");
const WOOD_SURFACE: &str = include_str!("../../../../assets/surfaces/wood.vsurface");

/// Writes a file, moves it into the folder `moved`, and gives the name of its identity.
fn moved(root: &Path, name: &str, bytes: &[u8]) -> String {
    let named = write(root, name, bytes);
    move_asset(root, name, &format!("moved/{name}"));
    named.split('?').next().expect("a name").to_owned()
}

/// Checks that `name` gives a loaded asset, and the one that has the path `moved/<file>`.
#[track_caller]
fn is_loaded<T: Send + Sync + 'static>(app: &App, name: &str, file: &str) {
    let store = app.world().resource::<Assets<T>>();
    let asset = handle::<T>(app, name);
    assert_eq!(store.load_state(&asset), LoadState::Loaded, "{file}");
    let by_path = handle::<T>(app, &format!("moved/{file}"));
    assert!(asset == by_path, "{file} has two handles");
}

/// A WAV file of 0.1 s of a constant level: one channel of 16 bits at 48 kHz.
fn wav() -> Vec<u8> {
    let samples = 4_800u32;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + samples * 2).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    for value in [16u32, 1 | (1 << 16), 48_000, 96_000, 2 | (16 << 16)] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend(b"data");
    bytes.extend((samples * 2).to_le_bytes());
    bytes.extend((0..samples).flat_map(|_| 8_000i16.to_le_bytes()));
    bytes
}

/// A game on `root` that plays its sounds into memory.
fn game_that_is_heard(root: &Path) -> App {
    let settings = AudioSettings {
        output: AudioOutputKind::Offline {
            sample_rate: 48_000,
        },
        ..AudioSettings::default()
    };
    let game = Game::new().resource(AssetRoot::new(root));
    game.resource(settings).into_app()
}

/// Whether a source with this sound is heard in a game of its own.
fn is_heard(root: &Path, source: AudioSource) -> bool {
    let mut app = game_that_is_heard(root);
    app.world_mut().spawn(source);
    settle(&mut app);
    app.update();
    let mut output = app.world_mut().resource_mut::<AudioOutput>();
    let mixed = output.render(4_800).expect("an output in memory");
    mixed.iter().any(|frame| frame[0] != 0.0)
}

/// A sound from a file, loaded whole or streamed, and a computed one. Only the path that the
/// identity gives tells which kind it is.
#[test]
fn req_asset_014_sounds_are_loaded_and_heard_by_identity() {
    let folder = Folder::new("sounds");
    let root = folder.path();
    let step = moved(root, "step.wav", &wav());
    let song = moved(root, "song.wav", &wav());
    let jump = moved(root, "jump.vsound", JUMP.as_bytes());
    let sources = [
        AudioSource::new(&step),
        AudioSource::new(&song).streaming(),
        AudioSource::new(&jump),
    ];
    let mut app = game(root);
    for source in sources.clone() {
        app.world_mut().spawn(source);
    }
    settle(&mut app);

    is_loaded::<Sound>(&app, &step, "step.wav");
    is_loaded::<StreamedSound>(&app, &song, "song.wav");
    is_loaded::<SoundDescription>(&app, &jump, "jump.vsound");
    for source in sources {
        let name = source.sound.clone();
        assert!(is_heard(root, source.not_spatial()), "{name}");
    }
}

#[test]
fn req_asset_014_a_font_is_loaded_by_identity() {
    let folder = Folder::new("font");
    let font = moved(folder.path(), "label.ttf", FONT);
    let look = TextLook {
        font: Some(font.clone()),
        ..TextLook::default()
    };
    let mut app = game(folder.path());
    app.world_mut().spawn(TextInWorld {
        text: "Harbour".to_owned(),
        look,
        ..TextInWorld::default()
    });
    settle(&mut app);
    is_loaded::<FontFile>(&app, &font, "label.ttf");
}

/// A sprite plays a sheet that names its picture by identity, and a layer of tiles shows it.
#[test]
fn req_asset_014_a_sheet_its_picture_and_tiles_are_loaded_by_identity() {
    let folder = Folder::new("sheet");
    let root = folder.path();
    let picture = moved(root, "hero.png", &png());
    let sheet = format!(
        "picture = \"{picture}\"\n[grid]\ncell = [2, 2]\ncolumns = 2\nrows = 1\n\
         [lists.walk]\ntime = 0.1\nframes = [1]\n"
    );
    let sheet = moved(root, "hero.vsheet", sheet.as_bytes());
    let tiles = moved(root, "ground.vtiles", b"tiles = '''\n0 1\n'''\n");
    let mut app = game(root);
    let world = app.world_mut();
    let walker = (Sprite::default(), SpriteAnimation::new(&sheet, "walk"));
    let walker = world.spawn(walker);
    let layer = world.spawn(TileLayer::new(&tiles, &sheet));
    settle(&mut app);
    app.update();
    app.update();

    is_loaded::<Sheet>(&app, &sheet, "hero.vsheet");
    is_loaded::<EncodedImage>(&app, &picture, "hero.png");
    is_loaded::<TileGrid>(&app, &tiles, "ground.vtiles");
    let shown = app.world().get::<SpriteAssets>(walker);
    let shown = shown.map(SpriteAssets::picture);
    let expected = handle::<EncodedImage>(&app, "moved/hero.png");
    assert_eq!(shown, Some(expected), "the sprite shows the picture");
    for entity in [walker, layer] {
        assert!(!has::<WaitingForAssets>(&app, entity) && !has::<FailedAssets>(&app, entity));
    }
}

#[test]
fn req_asset_014_a_surface_is_loaded_by_identity() {
    let folder = Folder::new("surface");
    let wood = moved(folder.path(), "wood.vsurface", WOOD_SURFACE.as_bytes());
    let mut app = game(folder.path());
    app.world_mut().spawn(Surface::new(&wood));
    settle(&mut app);
    is_loaded::<SurfaceSounds>(&app, &wood, "wood.vsurface");
}
