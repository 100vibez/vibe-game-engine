//! The scenes. Each is described once, and drawn by the engine and by the path
//! tracer from this description.

mod occlusion;

use serde::Serialize;
use sponza_viewer::SUN_DIRECTION;
use vibe_engine::renderer::{MeshData, PrimitiveType};

/// Everything that both renderers have to agree on. Y points up, distances are
/// in metres.
#[derive(Clone, Debug, Serialize)]
pub struct Scene {
    pub name: &'static str,
    /// What the scene tests.
    pub purpose: &'static str,
    pub size: [u32; 2],
    pub camera: Camera,
    /// Brightness of a sky that is the same in all directions.
    pub sky: f32,
    pub sun: Option<Sun>,
    pub points: Vec<Point>,
    pub objects: Vec<Object>,
    /// How often light may be reflected from surface to surface.
    pub bounces: u32,
    /// Paths for each pixel of the reference.
    pub samples: u32,
    /// Places with an answer that can be calculated by hand.
    pub known: Vec<Known>,
    /// Whether lights cast shadows.
    pub shadows: bool,
    pub part: Part,
}

/// What is compared.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// The light of the picture.
    Light,
    /// Ambient occlusion alone: the part of the surroundings that is free within
    /// a distance, weighted by the cosine. 1 is open, and 0 is closed.
    Occlusion { radius: f32 },
}

#[derive(Clone, Debug, Serialize)]
pub struct Camera {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    /// Vertical angle of view.
    pub fov_degrees: f32,
}

/// Light from one direction.
#[derive(Clone, Debug, Serialize)]
pub struct Sun {
    /// Where the light goes.
    pub direction: [f32; 3],
    /// Light that arrives on a surface facing the sun (irradiance).
    pub irradiance: f32,
}

/// Light from a point, equal in all directions.
#[derive(Clone, Debug, Serialize)]
pub struct Point {
    pub position: [f32; 3],
    /// Irradiance at a distance of one metre.
    pub intensity: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Object {
    pub shape: Shape,
    pub position: [f32; 3],
    pub scale: [f32; 3],
    /// `None` for a model with its own materials.
    pub material: Option<Surface>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// The triangles that the engine draws, so that both have the same.
    Mesh {
        #[serde(skip)]
        primitive: PrimitiveType,
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        indices: Vec<u32>,
    },
    /// Path of a glTF file.
    Model(String),
}

impl Shape {
    pub fn of(primitive: PrimitiveType) -> Self {
        let data = MeshData::from_primitive(&primitive);
        Self::Mesh {
            positions: data.vertices.iter().map(|v| v.position).collect(),
            normals: data.vertices.iter().map(|v| v.normal).collect(),
            indices: data.indices,
            primitive,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Surface {
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    /// A clear layer over the surface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coat: Option<Coat>,
}

/// A clear layer of a refractive index of 1.5 (REQ-RND-152).
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Coat {
    /// How much of the surface it covers, from 0 to 1.
    pub amount: f32,
    pub roughness: f32,
}

/// The light that has to arrive from a place.
#[derive(Clone, Debug, Serialize)]
pub struct Known {
    pub place: [f32; 3],
    pub light: f32,
    pub reason: &'static str,
}

/// The strength of the sun in the scenes with Sponza. These scenes compare light before the
/// exposure and have an even sky, so they need no lux, and their references stay valid.
const SPONZA_SUN: f32 = 4.0;

const ROUGHNESS: [f32; 5] = [0.1, 0.3, 0.5, 0.75, 1.0];
/// The clear coats of the scenes that have them. The paint of a car has the first.
const COAT_ROUGHNESS: [f32; 5] = [0.05, 0.1, 0.2, 0.4, 0.8];

impl Scene {
    fn new(name: &'static str, purpose: &'static str) -> Self {
        Self {
            name,
            purpose,
            size: [640, 160],
            camera: Camera {
                eye: [0.0, 0.0, 20.0],
                target: [0.0, 0.0, 0.0],
                fov_degrees: 9.0,
            },
            sky: 0.0,
            sun: None,
            points: Vec::new(),
            objects: Vec::new(),
            bounces: 0,
            samples: 1024,
            known: Vec::new(),
            shadows: false,
            part: Part::Light,
        }
    }

    /// Adds a row of spheres with rising roughness.
    fn with_spheres(mut self, base_color: [f32; 3], metallic: f32) -> Self {
        let sphere = Shape::of(PrimitiveType::Sphere { subdivisions: 128 });
        for (i, roughness) in ROUGHNESS.into_iter().enumerate() {
            self.objects.push(Object {
                shape: sphere.clone(),
                position: [(i as f32 - 2.0) * 2.4, 0.0, 0.0],
                scale: [2.2; 3],
                material: Some(Surface {
                    base_color,
                    metallic,
                    roughness,
                    coat: None,
                }),
            });
        }
        self
    }

    /// Puts a full clear coat over the spheres, whose roughness rises, and gives what lies
    /// under it one roughness.
    fn under_coats(mut self) -> Self {
        for (object, roughness) in self.objects.iter_mut().zip(COAT_ROUGHNESS) {
            if let Some(surface) = &mut object.material {
                surface.roughness = 0.5;
                surface.coat = Some(Coat {
                    amount: 1.0,
                    roughness,
                });
            }
        }
        self
    }

    /// A white object in an evenly bright world cannot be seen.
    fn furnace(name: &'static str, purpose: &'static str, metallic: f32) -> Self {
        let mut scene = Self::new(name, purpose).with_spheres([1.0; 3], metallic);
        scene.sky = 1.0;
        // The spheres reflect each other, and no light may get lost on the way.
        scene.bounces = 16;
        scene.known = scene
            .objects
            .iter()
            .map(|sphere| Known {
                place: sphere.position,
                light: 1.0,
                reason: "a white surface gives back all light",
            })
            .collect();
        scene
    }

    fn sunlit(name: &'static str, purpose: &'static str, color: [f32; 3], metallic: f32) -> Self {
        let mut scene = Self::new(name, purpose).with_spheres(color, metallic);
        scene.sun = Some(Sun {
            direction: [-0.5, -0.6, -0.8],
            irradiance: 3.0,
        });
        scene
    }

    fn sponza(name: &'static str, purpose: &'static str, model: String) -> Self {
        let mut scene = Self::new(name, purpose);
        scene.size = [960, 540];
        // The first camera of the file, rounded. The pictures of the path tracer were made
        // with these numbers.
        scene.camera = Camera {
            eye: [-8.81, 1.59, -0.86],
            target: [-7.84, 1.8, -0.75],
            fov_degrees: 58.5,
        };
        scene.sun = Some(Sun {
            direction: SUN_DIRECTION.to_array(),
            irradiance: SPONZA_SUN,
        });
        scene.objects.push(Object {
            shape: Shape::Model(model),
            position: [0.0; 3],
            scale: [1.0; 3],
            material: None,
        });
        scene.samples = 512;
        scene.shadows = true;
        scene
    }
}

/// All scenes. The ones with Sponza need the path of its glTF file.
pub fn all(sponza: Option<String>) -> Vec<Scene> {
    let mut scenes = vec![
        Scene::furnace(
            "furnace-metal",
            "Whether rough metals keep the energy of the light",
            1.0,
        ),
        Scene::furnace(
            "furnace-plastic",
            "Whether reflection and diffuse light share the energy",
            0.0,
        ),
        Scene::sunlit(
            "sun-metal",
            "Shape and colour of highlights on metal",
            [1.0, 0.71, 0.29],
            1.0,
        ),
        Scene::sunlit(
            "sun-plastic",
            "Highlights and diffuse light on plastic",
            [0.1, 0.3, 0.7],
            0.0,
        ),
        Scene::furnace(
            "furnace-coat",
            "Whether a clear coat takes from the surface what it reflects",
            1.0,
        )
        .under_coats(),
        Scene::sunlit(
            "sun-coat",
            "The sharp highlight of a clear coat on the wide one of a metal",
            [1.0, 0.71, 0.29],
            1.0,
        )
        .under_coats(),
        point_light(),
        occlusion::corner(),
        occlusion::thin(),
        occlusion::objects(),
    ];
    if let Some(model) = sponza {
        scenes.extend(sponza_scenes(model));
    }
    scenes
}

fn point_light() -> Scene {
    let mut scene = Scene::new("point-light", "Light that gets weaker with the distance")
        .with_spheres([0.6; 3], 0.0);
    scene.points.push(Point {
        position: [1.5, 2.0, 3.0],
        intensity: 12.0,
    });
    scene
}

fn sponza_scenes(model: String) -> [Scene; 4] {
    let sun = Scene::sponza(
        "sponza-sun",
        "Materials, textures and shadows, with light from the sun only",
        model.clone(),
    );
    let mut full = Scene::sponza(
        "sponza-full",
        "Everything together, with light that bounces",
        model.clone(),
    );
    full.sky = 1.0;
    full.bounces = 8;
    let occlusion = occlusion::alone(Scene::sponza(
        "occlusion-sponza",
        "Ambient occlusion in a real scene",
        model.clone(),
    ));
    // The third camera of the file. No setting was chosen with it.
    let mut unseen = occlusion::alone(Scene::sponza(
        "occlusion-unseen",
        "Ambient occlusion at a place that was not used for choosing the settings",
        model,
    ));
    unseen.camera = Camera {
        eye: [2.7, 1.35, 2.11],
        target: [1.76, 1.44, 1.78],
        fov_degrees: 36.3,
    };
    [sun, full, occlusion, unseen]
}
