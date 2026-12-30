//! The look of the first drive: early morning after a shower. A low warm sun through the
//! trees, a cool shade, blue-grey air towards the far ridges, a wet road that mirrors the sky
//! and the tail lamps, and copper paint.
//!
//! Everything here is a setting of the engine as it is. The numbers of the light and of the
//! air are the designer's ("Light" of the first drive); those of the wet road are of the
//! wet-road board and of the pavement kit.

mod route;
mod sky;

use crate::chase::Chase;

use vibe_engine::core::Parent;
use vibe_engine::ecs::{Entity, Query, Res, ResMut, World};
use vibe_engine::prelude::*;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{
    AerialPerspective, AmbientLight, Bloom, CameraExposure, CsmConfig, LitAir, LocalExposure,
    Occlusion, QualityTier, ReflectionProbe, Reflections, SceneBloom, SceneGrade, Skybox,
    Smoothing, SsrSettings, SunShadows, Tonemapping,
};

/// The sun stands 16 degrees over the ground, 28 degrees to the left of where the road
/// leaves.
const SUN_HIGH: f32 = 16.0;
const SUN_ASIDE: f32 = 28.0;
/// The air at the height of the start of the road hides 1 − e^(−distance ÷ this many metres)
/// of what is far away, and thins by half for every 3.8 m above it: mist that lies in the
/// valley and between the trunks of the grove, where the low sun draws shafts in it, and
/// clear air on the terraces above. The designer's first number was a third at 800 m
/// without mist; from the seat at 304 m, 21 m up, this is thinner than that.
const AIR_REACH: f32 = 82.0;

/// The light of the sun on a surface that faces it, in lux: an hour after sunrise, through
/// the thin veil that the shower left. The scene is in the units of real light, so that the lamps of the car, which
/// their file gives in candela a square metre, have the brightness beside the sun that real
/// lamps have.
const SUN_LUX: f32 = 14_000.0;
/// The light of the sky on level ground, without the sun, in lux: a sky with lit clouds
/// gives more than a clear one.
const SKY_LUX: f32 = 2600.0;
/// The farthest that the shadows of the sun reach on any level, in metres.
const SHADOWS_END: f32 = 300.0;
/// The exposure of the cameras, as a photographer sets it (EV at ISO 100), fixed for the
/// whole road. It is on the cameras and not a number of stops at the end of the frame: the
/// passes between, the smoothing over time first of all, expect light that is exposed.
const EV100: f32 = 11.2;
/// The driver's seat is exposed this many stops brighter than the road from outside, as a
/// camera in a dark cabin is: the dash and the console are then as light as in the
/// designer's picture from the seat. The sky through the screen keeps its clouds and
/// turns paler. `COPPER_LOOK_SEAT_STOPS=0` turns it off.
const SEAT_STOPS: f32 = 0.9;
/// The seconds in which the exposure follows a change of view, so that it does not jump.
const SEAT_EASE: f32 = 0.5;
/// The light of the shade from everywhere, in candela a square metre: cool, and enough to
/// read the rock and the tread of the tyres.
const SHADE: f32 = 400.0;

/// A number of the look, which `COPPER_LOOK_<NAME>` replaces while the look is tuned. A route
/// has some numbers of its own.
fn knob(name: &str, value: f32) -> f32 {
    std::env::var(format!("COPPER_LOOK_{name}"))
        .ok()
        .and_then(|text| text.parse().ok())
        .or_else(|| route::number(name))
        .unwrap_or(value)
}

/// The direction towards the sun. The road leaves along +Z and its left is +X.
pub fn towards_sun() -> Vec3 {
    if let Some(route) = route::chosen() {
        return route.towards_sun;
    }
    let high = knob("SUN_HIGH", SUN_HIGH).to_radians();
    let aside = knob("SUN_ASIDE", SUN_ASIDE).to_radians();
    Vec3::new(
        high.cos() * aside.sin(),
        high.sin(),
        high.cos() * aside.cos(),
    )
}

/// The sun of the morning: one warm key that throws shadows. The shade gets its cool
/// colour from the sky.
pub fn sun() -> DirectionalLight {
    let warm = knob("WARM", 0.64);
    let own = (Vec3::new(1.0, warm, warm * warm * 0.88), SUN_LUX);
    let (colour, lux) = route::chosen().map_or(own, |route| (route.colour, route.lux));
    DirectionalLight::new(-towards_sun(), colour)
        .with_intensity(knob("SUN", lux))
        .with_shadows(true)
        .with_shadow_distance(SHADOWS_END)
}

/// Gives the scene its sun, its sky, its air and its grade, and the cameras that it has
/// their exposure. Call it after the cameras are in the scene.
pub fn dress(scene: &mut SceneDocument) {
    expose_cameras(scene);
    mirror_the_grove(scene);
    scene
        .spawn("Sun")
        .position(0.0, 80.0, 0.0)
        .component("DirectionalLight", &sun())
        .build();
    // Warm where the sun is, cool in the shade, and not grey.
    let grade = SceneGrade {
        temperature: knob("KELVIN", 8400.0),
        contrast: knob("CONTRAST", 1.10),
        saturation: knob("SATURATION", 1.0),
        shadows: [0.97, 1.0, 1.05],
        highlights: [1.05, 1.0, 0.93],
        ..Default::default()
    };
    // `COPPER_LOOK_GRADE=0` shows the picture without the grade, to see what it does.
    let grade = if knob("GRADE", 1.0) > 0.0 {
        grade
    } else {
        SceneGrade::default()
    };
    // The glow of the lamps stays close to them, so that their shape is kept.
    let glow = SceneBloom {
        strength: knob("GLOW", 2.0),
        width: 2.5,
        ..Default::default()
    };
    // The shade is cool and stays readable: the rock and the tread of the tyres.
    let shade = AmbientLight {
        color: Vec3::new(0.85, 0.90, 1.0),
        intensity: knob("SHADE", SHADE),
    };
    scene
        .spawn("Look")
        .component("Skybox", &the_sky())
        .component("FogSettings", &air())
        .component("SceneGrade", &grade)
        .component("SceneBloom", &glow)
        .component("AmbientLight", &shade)
        .build();
}

/// Gives every camera of the scene the exposure of the look.
fn expose_cameras(scene: &mut SceneDocument) {
    let exposure = CameraExposure::new(knob("EV", EV100));
    let cameras: Vec<_> = scene
        .entities
        .iter()
        .filter(|entity| entity.components.contains_key("Camera"))
        .map(|entity| entity.id)
        .collect();
    for camera in cameras {
        if let Err(error) = scene.set_component(camera, "CameraExposure", &exposure) {
            log::warn!("a camera keeps the exposure it had: {error}");
        }
    }
}

/// The exposure of a view that is `stops` brighter than the road from outside.
fn exposed(stops: f32) -> CameraExposure {
    CameraExposure::new(knob("EV", EV100) - stops)
}

/// How many stops brighter the driver's seat is exposed.
fn seat_stops() -> f32 {
    knob("SEAT_STOPS", SEAT_STOPS).max(0.0)
}

/// Exposes every camera for a view at once: for a picture that stands still.
pub fn expose(world: &mut World, from_the_seat: bool) {
    let exposure = exposed(if from_the_seat { seat_stops() } else { 0.0 });
    let mut cameras = world.query::<&mut CameraExposure>();
    for mut camera in cameras.iter_mut(world) {
        *camera = exposure;
    }
}

/// What the exposure of the seat is by now.
#[derive(Debug, Clone, Copy)]
pub struct SeatExposure {
    /// The stops of the seat, read once.
    stops: f32,
    /// The stops that the cameras have. `None` before the first frame.
    now: Option<f32>,
}
resource!(SeatExposure);

/// Adds what the look does while the game runs: the exposure follows the view.
pub fn set_up(app: &mut App) {
    app.insert_resource(SeatExposure {
        stops: seat_stops(),
        now: None,
    });
    app.add_system(expose_view);
}

/// The stops after `seconds` on the way from `was` to `aim`, at the pace that covers
/// `whole` stops in `SEAT_EASE` seconds. Even in stops is even to the eye.
fn eased(was: f32, aim: f32, whole: f32, seconds: f32) -> f32 {
    let step = whole / SEAT_EASE * seconds;
    was + (aim - was).clamp(-step, step)
}

/// Follows the choice of the camera: the seat is exposed brighter than the road from
/// outside, and a change of view takes `SEAT_EASE` seconds.
// A system takes its parameters by value.
#[allow(clippy::needless_pass_by_value)]
pub fn expose_view(
    chase: Res<Chase>,
    time: Res<Time>,
    mut seat: ResMut<SeatExposure>,
    mut cameras: Query<&mut CameraExposure>,
) {
    let aim = if chase.from_the_seat() {
        seat.stops
    } else {
        0.0
    };
    let stops = seat
        .now
        .map_or(aim, |was| eased(was, aim, seat.stops, time.delta_secs()));
    if seat.now == Some(stops) {
        return;
    }
    seat.now = Some(stops);
    for mut camera in &mut cameras {
        *camera = exposed(stops);
    }
}

/// Blue-grey air, thicker below the road, where the mist lies in the valley.
fn air() -> FogSettings {
    FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        // Cool, so that toward the low sun the mist is pale cream and not a sheet of gold.
        color: [
            knob("AIR_RED", 0.78),
            knob("AIR_GREEN", 0.87),
            knob("AIR_BLUE", 1.0),
        ],
        density: 1.0 / knob("AIR", AIR_REACH),
        height_falloff: knob("AIR_FALL", 0.182),
        base_height: knob("FOG_BASE", 0.0),
        clear_distance: knob("CLEAR", 0.0),
        lit: true,
        anisotropy: knob("AIR_FORWARD", 0.7),
        ..Default::default()
    }
}

/// The sky: the picture of [`sky`], with the light that the sky of such a morning gives
/// the ground, or the clear sky of the engine where the picture cannot be written.
fn the_sky() -> Skybox {
    if let Some(route) = route::chosen() {
        return route.sky.clone();
    }
    let picture = if knob("SKY_PICTURE", 1.0) > 0.0 {
        sky::picture(towards_sun())
    } else {
        None
    };
    match picture {
        Some(path) => Skybox {
            illuminance: knob("SKY_LUX", SKY_LUX),
            ..Skybox::from_picture(path.to_string_lossy())
        },
        None => Skybox::procedural(),
    }
}

/// The level of hardware that `COPPER_LEVEL` names (`low`, `medium`, `high`), or medium.
pub fn level() -> QualityTier {
    match std::env::var("COPPER_LEVEL").as_deref() {
        Ok("low") => QualityTier::Low,
        Ok("high") => QualityTier::High,
        _ => QualityTier::Medium,
    }
}

/// The settings of the renderer for this look. The exposure is fixed, so that it is the
/// same from the first bend to the valley.
pub fn render_config() -> RenderConfig {
    render_config_at(level())
}

/// The same settings at a level of hardware.
pub fn render_config_at(level: QualityTier) -> RenderConfig {
    let low = level == QualityTier::Low;
    let mut config = RenderConfig {
        sun_shadows: SunShadows::Cascades(shadows(level)),
        reflections: Reflections::ScreenSpace(wet_reflections(level)),
        occlusion: Occlusion::ScreenSpace(level.ssao_settings()),
        aerial_perspective: AerialPerspective::Volume(Default::default()),
        // Shafts of the sun in the air are the first thing to leave out.
        lit_air: if low { LitAir::None } else { LitAir::Volume },
        smoothing: Smoothing::Temporal,
        bloom: Bloom::Glow(Default::default()),
        // This curve keeps the copper and the red of the lamps in the bright parts.
        tonemapping: Tonemapping::ACES,
        ..Default::default()
    };
    if !low && knob("LOCAL", 1.0) > 0.0 {
        // The shade is shown a stop brighter than a light meter would; this holds the
        // bright parts where they were.
        config.local_exposure = LocalExposure::BilateralGrid(Default::default());
    }
    if knob("SSR", 1.0) <= 0.0 {
        config.reflections = Reflections::SkyOnly;
    }
    if knob("SSAO", 1.0) <= 0.0 {
        config.occlusion = Occlusion::None;
    }
    if knob("HAZE", 1.0) <= 0.0 {
        config.aerial_perspective = AerialPerspective::None;
    }
    if knob("SHAFTS", 1.0) <= 0.0 {
        config.lit_air = LitAir::None;
    }
    if route::chosen().is_some() {
        config.mesh_levels = route::mesh_levels(level);
    }
    config
}

/// The shadows of the sun. The road is seen far ahead and the sun is low, so they reach
/// farther than the levels of the engine have them: where they end, the lane under the
/// trees would lie in full sun.
fn shadows(level: QualityTier) -> CsmConfig {
    // The maps are smaller than the levels of the engine have them: the cutout leaves of
    // the crowns fill every pixel of a map several times, and a map of 2,048 made every
    // fourth frame takes three times as long as the frames between. At 1,024 the shadows
    // of the leaves on the lane look the same from the fixed eyes.
    let (cascades, reach, size) = match level {
        QualityTier::Low => (2.0, 90.0, 1024.0),
        QualityTier::Medium => (2.0, 120.0, 1024.0),
        _ => (4.0, 260.0, 1536.0),
    };
    let reach = route::chosen().map_or(reach, |_| route::shadow_reach(level));
    CsmConfig {
        cascade_count: knob("CASCADES", cascades) as u32,
        shadow_distance: knob("SHADOW_REACH", reach).min(SHADOWS_END),
        cascade_resolution: knob("SHADOW_SIZE", size) as u32,
        edge_taps: knob("EDGE_TAPS", level.csm_config().edge_taps as f32) as u32,
        ..level.csm_config()
    }
}

/// The middles of the boxes that mirror the grove, in metres along the road.
const GROVE: [f64; 5] = [8.0, 32.0, 56.0, 80.0, 104.0];

/// Under the chestnuts the wet lane and the paint of the car mirror the crowns, the trunks
/// and the gaps of sky between them, not the open sky: a box over each stretch of the grove
/// sees what stands around it, and what is inside the box reflects that.
fn mirror_the_grove(scene: &mut SceneDocument) {
    // Not on the low level, which keeps to the reflection of the sky, and not on a route,
    // which has no such grove.
    if route::chosen().is_some() || level() == QualityTier::Low || knob("BOXES", 1.0) <= 0.0 {
        return;
    }
    for (number, station) in GROVE.iter().enumerate() {
        let road = crate::road::recovery(*station).position;
        let size = ReflectionProbe::new(26.0, 14.0, 30.0).with_border(4.0);
        scene
            .spawn(format!("Mirror of the grove {number}"))
            .position(road.x, road.y + knob("PROBE_UP", 3.0), road.z)
            .component("ReflectionProbe", &size)
            .build();
    }
}

/// Reflections on the screen for the water alone: the film (roughness about 0.22) and the
/// pools. The search ends at a roughness of 0.30, under the paint of the car (0.33) and the
/// damp lane (0.43): a hit is as sharp as in a mirror whatever the roughness, so on the
/// paint the crowns showed as hard blotches and the door carried the outline of what it
/// mirrored. On the high level they stay at half the size of the picture, with more steps
/// than on medium: at the full size they alone take more than a third of a frame.
fn wet_reflections(level: QualityTier) -> SsrSettings {
    let size = if level == QualityTier::High && knob("SSR_FULL", 0.0) <= 0.0 {
        SsrSettings {
            half_resolution: true,
            max_steps: 80,
            ..level.ssr_settings()
        }
    } else {
        level.ssr_settings()
    };
    // The pavement of a route is rougher than that film, so there the level says where to end.
    let rough = route::chosen().map_or(0.30, |_| size.roughness_threshold);
    SsrSettings {
        roughness_threshold: knob("SSR_ROUGH", rough),
        max_distance: knob("SSR_REACH", 60.0),
        ..size
    }
}

/// Standing water in a pool: level, dark and smooth (roughness 0.12). It mirrors the sky
/// and what is on the screen.
pub fn pool() -> Material {
    Material {
        base_color: Vec4::new(0.015, 0.017, 0.018, 1.0),
        metallic: 0.0,
        roughness: 0.12,
        ..Default::default()
    }
}

/// The thin coat of water across the road between the stations 108 and 129, by `amount`
/// from 0 to 1: the damp pavement of the kit, darker (0.90 more at the full coat) and
/// smoother (0.17 against 0.43).
pub fn coated(pavement: Material, amount: f32) -> Material {
    let amount = amount.clamp(0.0, 1.0);
    let darker = 1.0 - 0.10 * amount;
    let smoother = 1.0 - amount * (1.0 - 0.17 / 0.43);
    Material {
        base_color: (pavement.base_color.truncate() * darker).extend(pavement.base_color.w),
        roughness: pavement.roughness * smoother,
        ..pavement
    }
}

/// How much of the coat a station of the road has: up over 108 to 113 m, full to 123 m,
/// down to 129 m.
pub fn coat_at(station: f32) -> f32 {
    let step = |from: f32, to: f32| {
        let part = ((station - from) / (to - from)).clamp(0.0, 1.0);
        part * part * (3.0 - 2.0 * part)
    };
    step(108.0, 113.0) * (1.0 - step(123.0, 129.0))
}

/// The copper paint, for a part whose material is set here and not by its file: a metal,
/// smooth enough to mirror the trees.
pub fn copper_paint() -> Material {
    Material {
        base_color: Vec4::new(0.617, 0.127, 0.019, 1.0),
        metallic: 1.0,
        roughness: 0.33,
        ..Default::default()
    }
}

/// Where the two tail lamps are, from the root of the drawn car, whose nose is along +Z:
/// a hand behind the rear face, so that the light falls on the road and not into the body.
const TAIL_LAMPS: [Vec3; 2] = [Vec3::new(-0.74, 0.65, -2.02), Vec3::new(0.74, 0.65, -2.02)];

/// Hangs a red light at each tail lamp of the car `car`, the root that the scenery made,
/// when `COPPER_LOOK_TAIL_LIGHTS=1` asks for them. They are left out otherwise: a light that
/// moves in every frame makes the engine draw the boxes of `mirror_the_grove` again for
/// the whole drive, which cost 0.4 to 1 ms a frame. The red return on the wet film is the
/// mirror image of the glowing lamps, and that stays.
pub fn light_tail_lamps(world: &mut World, car: Entity) {
    if knob("TAIL_LIGHTS", 0.0) <= 0.0 {
        return;
    }
    for place in TAIL_LAMPS {
        world.spawn((
            Name::new("Tail lamp light"),
            Parent(car),
            Transform::from_position(place),
            tail_light(knob("BRAKE", 0.0)),
            // Not from the seat: there they would only glint in the inside mirror.
            crate::scenery::CarView::Outside,
        ));
    }
}

/// The light of a tail lamp on the road behind the car, in candela, for its red return on
/// the wet surface. It sits at the lamp. `brake` from 0 (running) to 1.
pub fn tail_light(brake: f32) -> PointLight {
    PointLight::new(Vec3::new(1.0, 0.07, 0.03), 5.0)
        .with_intensity(knob("LAMP", 40.0) + 120.0 * brake.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_of_view_takes_half_a_second_and_ends_at_the_aim() {
        let frame = 1.0 / 60.0;
        let mut stops = 0.0;
        let mut frames = 0;
        while stops < SEAT_STOPS {
            let next = eased(stops, SEAT_STOPS, SEAT_STOPS, frame);
            assert!(next - stops <= SEAT_STOPS / 30.0 + 1e-6, "no frame jumps");
            stops = next;
            frames += 1;
        }
        assert!((29..=31).contains(&frames), "{frames} frames");
        assert_eq!(eased(stops, SEAT_STOPS, SEAT_STOPS, frame), SEAT_STOPS);
        // Back again, and a change half way turns round without a jump.
        let back = eased(0.45, 0.0, SEAT_STOPS, frame);
        assert!((0.45 - back - SEAT_STOPS / 30.0).abs() < 1e-6);
    }

    #[test]
    fn without_stops_the_seat_is_exposed_as_the_road() {
        assert_eq!(eased(0.0, 0.0, 0.0, 1.0 / 60.0), 0.0);
        assert_eq!(exposed(0.0), CameraExposure::new(knob("EV", EV100)));
    }
}
