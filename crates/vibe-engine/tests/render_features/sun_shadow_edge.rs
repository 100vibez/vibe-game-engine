//! The edge of the shadow of the sun is as wide as its half degree makes it, by the distance of
//! what casts it (REQ-RND-173).

mod border;
mod steps;

use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::csm::CsmConfig;
use vibe_engine::renderer::{
    DebugSettings, DirectionalLight, QualityTier, RenderConfig, Smoothing, SunShadows, Tonemapping,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::before_rounding::BeforeRounding;
use crate::common::*;

/// The radius of the sun over its distance.
const SUN_RADIUS: f32 = 0.00465;

/// A picture in linear light, with no other light than that of the sun.
fn config(cascades: CsmConfig) -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::Cascades(cascades),
        tonemapping: Tonemapping::None,
        debug: DebugSettings {
            uniform_sky: Some(0.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A flat thing over the floor.
#[derive(Clone, Copy)]
struct Slab {
    /// The height of its lower side.
    height: f32,
    thickness: f32,
    /// The direction on the floor from which its edge is seen, in radians from X to Z.
    angle: f32,
    /// How far along that direction its edge is.
    edge: f32,
    /// How far it reaches from there, against the direction.
    width: f32,
}

impl Slab {
    /// A wide one 0.1 m thick with its edge across X.
    fn at(height: f32, edge: f32) -> Self {
        Self {
            height,
            thickness: 0.1,
            angle: 0.0,
            edge,
            width: 10.0,
        }
    }

    fn towards(&self) -> Vec3 {
        Vec3::new(self.angle.cos(), 0.0, self.angle.sin())
    }

    /// The part of the sun that it leaves open for a place on the floor.
    fn leaves_open(&self, place: Vec3) -> f32 {
        let radius = self.height * SUN_RADIUS;
        let beside = place.dot(self.towards()) - self.edge;
        1.0 - open_part((beside + self.width) / radius) + open_part(beside / radius)
    }
}

/// The part of a disc that a straight edge leaves open, `x` radii beside its middle.
fn open_part(x: f32) -> f32 {
    let x = x.clamp(-1.0, 1.0);
    0.5 + (x * (1.0 - x * x).sqrt() + x.asin()) / std::f32::consts::PI
}

/// A floor at 0 under a sun straight above, seen from a place.
struct Floor {
    eye: Vec3,
    target: Vec3,
    config: RenderConfig,
    frames: u32,
    /// The light of each pixel without a slab, and without the sun.
    open: Vec<f32>,
    dark: Vec<f32>,
}

/// The part of the light of the sun that arrives at each pixel.
struct Shares {
    scene: TestScene,
    parts: Vec<f32>,
}

impl Floor {
    /// `None` if there is no GPU to test on.
    fn seen_from(eye: Vec3, target: Vec3, config: RenderConfig) -> Option<Self> {
        let frames = if config.smoothing == Smoothing::Temporal {
            16
        } else {
            3
        };
        let mut floor = Self {
            eye,
            target,
            config,
            frames,
            open: Vec::new(),
            dark: Vec::new(),
        };
        floor.open = floor.light("sun_edge_open", &[], 2.0)?;
        floor.dark = floor.light("sun_edge_dark", &[], 0.0)?;
        let sun = floor.open.iter().zip(&floor.dark);
        let (least, most) = sun.fold((f32::INFINITY, 0.0_f32), |(least, most), (open, dark)| {
            (least.min(open - dark), most.max(*open))
        });
        assert!(
            least > 0.1 && most < 0.99,
            "the sun gives {least} or more, {most} at most"
        );
        Some(floor)
    }

    /// The same from so near above that a pixel is 2 mm wide.
    fn from_near(config: RenderConfig) -> Option<Self> {
        Self::seen_from(Vec3::new(0.0, 0.45, 0.001), Vec3::ZERO, config)
    }

    fn scene(&self, slabs: &[Slab], sun: f32) -> TestScene {
        let mut scene = TestScene::new(self.eye, self.target);
        let light = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(sun);
        // Without a slab there is no map: what a map does to an open floor is a part of its error.
        scene.sun(light.with_shadows(!slabs.is_empty()));
        let floor = Vec3::new(200.0, 0.1, 200.0);
        scene.cube(Vec3::Y * -0.05, floor, matte(0.5, 0.5, 0.5));
        for slab in slabs {
            let up = Vec3::Y * (slab.height + slab.thickness / 2.0);
            let middle = slab.towards() * (slab.edge - slab.width / 2.0) + up;
            let cube = scene.doc.spawn("Slab").position_vec(middle);
            cube.rotation(Quat::from_rotation_y(-slab.angle))
                .scale(slab.width, slab.thickness, 20.0)
                .mesh_cube()
                .material(matte(0.5, 0.5, 0.5))
                .build();
        }
        scene
    }

    fn light(&self, name: &str, slabs: &[Slab], sun: f32) -> Option<Vec<f32>> {
        let kept = BeforeRounding::new();
        let config = kept.added_to(&self.config);
        self.scene(slabs, sun).shoot(name, &config, self.frames)?;
        Some(kept.light().chunks(4).map(|pixel| pixel[1]).collect())
    }

    fn under(&self, name: &str, slabs: &[Slab]) -> Shares {
        let light = self.light(name, slabs, 2.0).expect("there is a GPU");
        let full = self.open.iter().zip(&self.dark);
        let parts = light.iter().zip(full);
        Shares {
            scene: self.scene(slabs, 2.0),
            parts: parts
                .map(|(light, (open, dark))| (light - dark) / (open - dark))
                .collect(),
        }
    }
}

impl Shares {
    fn at(&self, place: Vec3) -> f32 {
        let (x, y) = self.scene.pixel(place, WIDTH, HEIGHT);
        self.parts[(y * WIDTH + x) as usize]
    }

    /// Every pixel: its place on the floor and its part of the light.
    fn all(&self) -> impl Iterator<Item = (Vec3, f32)> + '_ {
        (0..HEIGHT * WIDTH).map(|i| {
            let place = self.scene.ground_at(i % WIDTH, i / WIDTH);
            (place, self.parts[i as usize])
        })
    }

    /// The largest step between two pixels beside or above each other.
    fn largest_step(&self) -> f32 {
        let part = |x: u32, y: u32| self.parts[(y * WIDTH + x) as usize];
        let pixels = (0..HEIGHT - 1).flat_map(|y| (0..WIDTH - 1).map(move |x| (x, y)));
        pixels
            .flat_map(|(x, y)| {
                [part(x + 1, y), part(x, y + 1)].map(|other| (other - part(x, y)).abs())
            })
            .fold(0.0, f32::max)
    }

    /// The largest error against what the slab leaves open.
    fn largest_error(&self, slab: &Slab) -> f32 {
        self.all()
            .map(|(place, part)| (part - slab.leaves_open(place)).abs())
            .fold(0.0, f32::max)
    }
}

fn high() -> RenderConfig {
    config(QualityTier::High.csm_config())
}

/// Seen from the side, so that a slab near the floor does not hide the floor under it.
fn from_the_side() -> Option<Floor> {
    Floor::seen_from(Vec3::new(0.6, 0.8, 0.0), Vec3::ZERO, high())
}

// REQ-RND-173, criterion 1
#[test]
fn req_rnd_173_an_edge_is_as_wide_as_the_sun_makes_it() {
    let floor = require_gpu!(from_the_side());
    let mut wrong = Vec::new();
    for height in [10.0, 40.0] {
        let slab = Slab::at(height, 0.0);
        let shares = floor.under(&format!("sun_edge_{height}"), &[slab]);
        for x in [-0.5_f32, 0.0, 0.5] {
            let place = Vec3::X * (x * height * SUN_RADIUS);
            let (part, right) = (shares.at(place), open_part(x));
            println!("{height} m, {x} radii: {part:.3} of the sun, right is {right:.3}");
            if (part - right).abs() > 0.08 {
                wrong.push(format!("{height} m, {x} radii"));
            }
        }
    }
    assert!(wrong.is_empty(), "not as the sun makes it: {wrong:?}");
}

// REQ-RND-173, criterion 2
#[test]
fn req_rnd_173_an_edge_is_sharp_where_the_thing_touches() {
    let floor = require_gpu!(from_the_side());
    let shares = floor.under("sun_edge_touch", &[Slab::at(0.0, 0.0)]);
    let part = shares.at(Vec3::X * 0.03);
    println!("3 cm beside the slab: {part:.4} of the sun");
    assert!(part > 0.98, "{part} of the sun 3 cm beside the slab");
}

// REQ-RND-173, criterion 3
#[test]
fn req_rnd_173_a_thing_near_the_ground_keeps_its_shadow_under_a_far_one() {
    let floor = require_gpu!(from_the_side());
    // The far slab ends 5 cm before the near one. Where it covers the near one, the map does not
    // hold that.
    let (low, high) = (Slab::at(0.1, 0.0), Slab::at(30.0, -0.05));
    let part = |name: &str, slabs: &[Slab]| floor.under(name, slabs).at(Vec3::X * -0.03);
    let near = part("sun_edge_near", &[low]);
    let far = part("sun_edge_far", &[high]);
    let both = part("sun_edge_near_and_far", &[low, high]);
    println!("under the near slab {near:.3} of the sun, the far one {far:.3}, both {both:.3}");
    assert!(near < 0.02, "the near slab lets {near} of the sun through");
    assert!(far > near + 0.3, "the far slab alone is as dark: {far}");
    assert!((both - near).abs() < 0.02, "{both} under both, {near} near");
}

// REQ-RND-173, criterion 4
#[test]
fn req_rnd_173_low_has_the_edge_that_it_had() {
    let low = QualityTier::Low.csm_config();
    assert_eq!((low.edge_taps, low.pcf_kernel_size), (0, 3));
}
