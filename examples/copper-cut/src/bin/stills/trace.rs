//! What a view of the game saw, frame by frame: `... --bin stills -- <folder> trace <files>`.
//!
//! `tests/views.rs` writes the files with `COPPER_TRACE=<folder>`, a line for each step of a
//! sixtieth of a second: the place and the turn of the car, those of the camera, and its angle
//! of view. Each line is one picture, `<folder>/<file>/0000.png` and on. So a film shows the very
//! frames that the test judged. The wheels stand still in it: a trace does not keep them.

use std::path::Path;

use copper_cut::look;
use copper_cut::scenery::{self, CarView, Kits};
use vibe_engine::prelude::*;

/// The numbers of a line.
const NUMBERS: usize = 15;

/// Draws each of the `files` into a folder of its name in `folder`.
pub fn draw(kits: &Kits, size: (u32, u32), folder: &str, files: &[String]) -> Result<(), String> {
    let (mut renderer, car) = super::scene(kits, size)?;
    println!("{}, {} x {}", renderer.gpu(), size.0, size.1);
    renderer.set_frame_seconds(1.0 / 60.0);
    scenery::show_view(renderer.world_mut(), CarView::Outside);
    look::expose(renderer.world_mut(), false);
    for file in files {
        let text = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
        let name = Path::new(file).file_stem().ok_or("a file has a name")?;
        let to = Path::new(folder).join(name);
        std::fs::create_dir_all(&to).map_err(|error| error.to_string())?;
        for (number, line) in text.lines().enumerate() {
            let (body, eye, view) = read(line).ok_or(format!("{file}, line {}", number + 1))?;
            let world = renderer.world_mut();
            if let Some(mut place) = world.get_mut::<Transform>(car) {
                *place = super::model(&body);
            }
            for mut camera in world.query::<&mut Camera>().iter_mut(world) {
                *camera = Camera::perspective(view, 0.1, 4000.0);
            }
            renderer.move_camera(eye.position, eye.rotation);
            // The first picture waits for what gathers over several frames.
            let frames = if number == 0 { super::BEFORE } else { 1 };
            let picture = renderer.render(frames)?;
            let to = to.join(format!("{number:04}.png"));
            picture.save(&to).map_err(|error| error.to_string())?;
        }
        println!("{}: {} pictures", to.display(), text.lines().count());
    }
    Ok(())
}

/// The car, the camera and its angle of view of a line.
fn read(line: &str) -> Option<(Transform, Transform, f32)> {
    let numbers: Vec<f32> = line
        .split(' ')
        .map_while(|text| text.parse().ok())
        .collect();
    if numbers.len() != NUMBERS {
        return None;
    }
    let pose = |at: usize| {
        let turned = Quat::from_slice(&numbers[at + 3..at + 7]);
        Transform::from_position(Vec3::from_slice(&numbers[at..at + 3])).with_rotation(turned)
    };
    Some((pose(0), pose(7), numbers[14]))
}
