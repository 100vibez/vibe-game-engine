//! Which shader of surfaces a frame is drawn with: the one that reads looks only where a look
//! says something (REQ-RND-160, criterion 5).

use vibe_core::ecs::Entity;
use vibe_renderer::fog::{FogCurve, FogKnot, FogMode};
use vibe_renderer::{LookAir, SurfaceLook, SurfaceLooks};

use super::*;

/// A look without bands that stands for more air.
fn airy() -> SurfaceLook {
    SurfaceLook {
        bands: false,
        air: Some(LookAir {
            depth: [0.3; 3],
            away: None,
        }),
        ..SurfaceLook::named("deep")
    }
}

fn put_looks(stage: &mut Stage, looks: Vec<SurfaceLook>) -> Entity {
    stage.world.spawn((SurfaceLooks {
        looks,
        default_look: None,
    },))
}

fn put_fog(stage: &mut Stage, enabled: bool, depth: f32) {
    let knots = vec![FogKnot::new(10.0, [depth; 3])];
    stage.world.insert_resource(FogSettings {
        enabled,
        mode: FogMode::Curve,
        curve: FogCurve { knots, away: None },
        ..FogSettings::default()
    });
}

/// Draws a frame and says whether its surfaces were drawn with the shader that reads looks.
fn reads_looks(stage: &mut Stage) -> bool {
    stage.draw(PictureUse::Shown);
    // To say what is so already changes nothing.
    let was_without = !stage.state.features.set_looks(false);
    stage.state.features.set_looks(!was_without);
    !was_without
}

// REQ-RND-160, criterion 5: a look without bands lights as no look does because it is the same
// shader, not because two shaders do the same sums: those can differ in the last bit.
#[test]
fn req_rnd_160_a_frame_in_which_no_look_says_anything_has_the_shader_of_no_look() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    assert!(!reads_looks(&mut stage), "no looks");
    let looks = put_looks(&mut stage, vec![airy()]);
    assert!(!reads_looks(&mut stage), "air, and no fog");
    put_fog(&mut stage, true, 0.1);
    assert!(reads_looks(&mut stage), "air in fog");
    put_fog(&mut stage, true, 0.0);
    assert!(reads_looks(&mut stage), "fog that has no depth yet");
    put_fog(&mut stage, false, 0.1);
    assert!(!reads_looks(&mut stage), "the fog is off again");
    stage.world.despawn(looks);
    put_looks(&mut stage, vec![airy(), SurfaceLook::named("wood")]);
    assert!(reads_looks(&mut stage), "a look with bands beside it");
}

// REQ-RND-160: fog that comes on over looks of which none has bands makes the shader of
// surfaces again. The author of the game hears of it.
// Before that nothing is told, although the sun of the scene may need a shader for its glow at
// the edge of the picture one day: what a scene may need is not what a frame waits for.
#[test]
fn req_rnd_160_fog_that_comes_on_in_play_is_told_to_the_author() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    put_looks(&mut stage, vec![airy()]);
    for _ in 0..70 {
        stage.draw(PictureUse::Shown);
    }
    let told = &stage.state.making.told;
    assert!(told.is_empty(), "nothing is made in play, but {told:?}");
    put_fog(&mut stage, true, 0.1);
    stage.draw(PictureUse::Shown);
    let told = &stage.state.making.told;
    assert!(told.contains("opaque"), "{told:?}");
}
