//! The descriptions of registered component types, which a game writes for the editor
//! (ADR-0028).

use vibe_renderer::{ScreenPlace, SpriteFacing, TextAlign, TextFacing, TextUnits};

use super::ComponentRegistry;
use crate::component_types::{ComponentType, ComponentTypes, FieldKind};

/// The units of the fields, as the editor shows them (ADR-0040).
const LUX: &str = "lux";
const CANDELA: &str = "cd";
const NITS: &str = "cd/m²";
const EV100: &str = "EV100";
const METRES: &str = "m";
const METRES_PER_SECOND: &str = "m/s";
/// The unit of a part of a whole, as the strength of bloom.
const PERCENT: &str = "%";
/// The unit of the temperature of light.
const KELVIN: &str = "K";
/// The unit of a rate along a distance, as the density of fog.
const PER_METRE: &str = "/m";
const RADIANS: &str = "rad";
const DEGREES: &str = "°";
/// The factor of a sky: of the light of the sky of a clear day without a picture, and from
/// the values of a picture to cd/m² with one (`docs/rendering/light-units.md`).
const SKY: &str = "×";

/// The endings of the pictures that a material reads.
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "tga"];

/// The box of a body, whose place and size are vectors in metres.
fn body_shade() -> ComponentType {
    ComponentType::of::<vibe_renderer::BodyShade>("BodyShade")
        .field("middle", FieldKind::Vector)
        .field("half_size", FieldKind::Vector)
        .unit("middle", METRES)
        .unit("half_size", METRES)
}

impl ComponentRegistry {
    /// Describes a component type for the editor: the data of a new component and the kinds
    /// of the fields that the editor cannot tell from their values. A later description of
    /// the same name takes the place of the first.
    ///
    /// The name has to be registered too, or [`ComponentRegistry::component_types`] leaves
    /// the description out. [`ComponentRegistry::register_with_defaults`] describes its type
    /// from `T::default()` already.
    ///
    /// ```
    /// use serde::{Deserialize, Serialize};
    /// use vibe_scene::{ComponentRegistry, ComponentType, EntityRef, FieldKind};
    ///
    /// #[derive(Default, Serialize, Deserialize)]
    /// struct Door {
    ///     opened_by: Option<EntityRef>,
    ///     speed: f32,
    /// }
    /// vibe_core::component!(Door);
    ///
    /// let mut registry = ComponentRegistry::new();
    /// registry.register::<Door>("Door");
    /// registry.describe(ComponentType::of::<Door>("Door").field("opened_by", FieldKind::Entity));
    /// assert!(registry.component_types().get("Door").is_some());
    /// ```
    pub fn describe(&mut self, description: ComponentType) {
        self.descriptions
            .insert(description.name.clone(), description);
    }

    /// The description of the type registered as `name`, if it has one.
    #[must_use]
    pub fn description(&self, name: &str) -> Option<&ComponentType> {
        self.descriptions.get(name)
    }

    /// The descriptions of the registered types and of the settings of a scene
    /// ([`ComponentRegistry::register_setting`]), which a game writes into the file
    /// [`COMPONENT_TYPES_FILE`](crate::COMPONENT_TYPES_FILE) of its project.
    #[must_use]
    pub fn component_types(&self) -> ComponentTypes {
        let registered = self.descriptions.values().filter(|description| {
            self.is_registered(&description.name) || self.is_setting(&description.name)
        });
        ComponentTypes::new(registered.cloned())
    }

    /// Describes the type `T` from its default, unless it is described already.
    pub(super) fn describe_default<T: Default + serde::Serialize>(&mut self, name: &str) {
        if !self.descriptions.contains_key(name) {
            self.describe(ComponentType::of::<T>(name));
        }
    }

    /// Describes the built-in components of [`ComponentRegistry::register_builtins`].
    pub(super) fn describe_builtins(&mut self) {
        use vibe_renderer::{
            Camera, CameraExposure, DirectionalLight, PixelArtView, PointLight, ProbeVolume,
            ReflectionProbe, Skybox, SpotLight, Sprite, TextInWorld, TextOnScreen, Tint,
        };
        let light = |kind: ComponentType| kind.field("color", FieldKind::Colour);
        let aimed = |kind: ComponentType| light(kind).field("direction", FieldKind::Vector);
        self.describe(body_shade());
        self.describe(ComponentType::of::<Camera>("Camera"));
        let exposure = ComponentType::of::<CameraExposure>("CameraExposure");
        self.describe(exposure.unit("ev100", EV100));
        let sun = aimed(ComponentType::of::<DirectionalLight>("DirectionalLight"));
        self.describe(sun.unit("intensity", LUX).unit("shadow_distance", METRES));
        self.describe(ComponentType::of::<PixelArtView>("PixelArtView"));
        let point = light(ComponentType::of::<PointLight>("PointLight"));
        self.describe(lamp(point));
        let spot = lamp(aimed(ComponentType::of::<SpotLight>("SpotLight")));
        self.describe(
            spot.unit("inner_angle", RADIANS)
                .unit("outer_angle", RADIANS),
        );
        self.describe(material());
        self.describe(mesh());
        let probe = ComponentType::of::<ReflectionProbe>("ReflectionProbe");
        self.describe(
            probe
                .field("half_size", FieldKind::Vector)
                .unit("half_size", METRES)
                .unit("border", METRES),
        );
        let volume = ComponentType::of::<ProbeVolume>("ProbeVolume");
        self.describe(
            volume
                .field("half_size", FieldKind::Vector)
                .unit("half_size", METRES)
                .unit("spacing", METRES),
        );
        self.describe(sky(ComponentType::of::<Skybox>("Skybox")));
        self.describe(sprite(ComponentType::of::<Sprite>("Sprite")));
        self.describe(water_depth());
        self.describe(water_wind());
        let on_screen = text(ComponentType::of::<TextOnScreen>("TextOnScreen"));
        self.describe(
            on_screen
                .field("place", places())
                .field("offset", FieldKind::Vector),
        );
        self.describe(in_world(ComponentType::of::<TextInWorld>("TextInWorld")));
        let tint = ComponentType::of::<Tint>("Tint");
        self.describe(tint.field("color", FieldKind::Colour));
    }

    /// Describes the settings of a scene ([`SCENE_SETTINGS`](crate::SCENE_SETTINGS)), which
    /// the editor shows in its Environment pane (REQ-EDITOR-270).
    pub(super) fn describe_settings(&mut self) {
        let ambient = ComponentType::of::<vibe_renderer::AmbientLight>("AmbientLight");
        self.describe(
            ambient
                .field("color", FieldKind::Colour)
                .unit("intensity", NITS),
        );
        self.describe(fog());
        let bloom = ComponentType::of::<vibe_renderer::SceneBloom>("SceneBloom");
        self.describe(
            bloom
                .unit("strength", PERCENT)
                .unit("width", PERCENT)
                .unit("edge", PERCENT),
        );
        let grade = ComponentType::of::<vibe_renderer::SceneGrade>("SceneGrade");
        let curves = FieldKind::choice_of(&vibe_renderer::SceneToneCurve::ALL);
        self.describe(
            grade
                .field("tone_curve", curves)
                .unit("temperature", KELVIN)
                .field("shadows", FieldKind::Colour)
                .field("midtones", FieldKind::Colour)
                .field("highlights", FieldKind::Colour),
        );
        let film = ComponentType::of::<vibe_renderer::SceneFilm>("SceneFilm");
        let noises = FieldKind::choice_of(&vibe_renderer::SceneDithering::ALL);
        let sharpening = FieldKind::choice_of(&vibe_renderer::SceneSharpening::ALL);
        self.describe(
            film.field("dithering", noises)
                .field("sharpening", sharpening),
        );
        let bounced = ComponentType::of::<vibe_renderer::SceneBouncedLight>("SceneBouncedLight");
        self.describe(bounced.unit("largest_step", "of 255"));
        let smoothing = ComponentType::of::<vibe_renderer::SceneSmoothing>("SceneSmoothing");
        self.describe(smoothing);
    }
}

/// The fog of a scene: its colour, its kind of falloff and its distances.
fn fog() -> ComponentType {
    use vibe_renderer::{FogMode, FogSettings};
    let modes = [
        FogMode::Linear,
        FogMode::Exponential,
        FogMode::ExponentialSquared,
        FogMode::Curve,
    ];
    ComponentType::of::<FogSettings>("FogSettings")
        .field("color", FieldKind::Colour)
        .field("mode", FieldKind::choice_of(&modes))
        .unit("density", PER_METRE)
        .unit("height_falloff", PER_METRE)
        .unit("start", METRES)
        .unit("end", METRES)
        .unit("base_height", METRES)
        .unit("clear_distance", METRES)
}

/// A point or a spot light: its luminous intensity and its reach.
fn lamp(kind: ComponentType) -> ComponentType {
    kind.unit("intensity", CANDELA)
        .unit("range", METRES)
        .unit("radius", METRES)
}

/// A mesh: its model.
fn mesh() -> ComponentType {
    let mesh = ComponentType::of::<vibe_renderer::Mesh>("Mesh");
    mesh.field("source.Asset", FieldKind::asset(&["glb", "gltf"]))
}

/// A material: its colours and its pictures.
fn material() -> ComponentType {
    use vibe_renderer::TextureMapping;
    let mappings = [
        TextureMapping::Mesh,
        TextureMapping::Box,
        TextureMapping::Ground,
    ];
    let mut material = ComponentType::of::<vibe_renderer::Material>("Material")
        .field("base_color", FieldKind::Colour)
        .field("emissive", FieldKind::Colour)
        .field("texture_mapping", FieldKind::choice_of(&mappings))
        .unit("emissive_intensity", NITS);
    for picture in [
        "base_color_texture",
        "metallic_roughness_texture",
        "normal_texture",
        "emissive_texture",
        "ao_texture",
    ] {
        material = material.field(picture, FieldKind::asset(&PICTURES));
    }
    material
}

/// The depth of water: what it takes from light, and its map.
fn water_depth() -> ComponentType {
    ComponentType::of::<vibe_renderer::WaterDepth>("WaterDepth")
        .field("loss", FieldKind::Vector)
        .unit("loss", PER_METRE)
        .unit("deepest", METRES)
        .unit("highest", METRES)
        .field("map", FieldKind::asset(&PICTURES))
}

/// The wind over water: how strong it is, and how far it has gone over the water.
fn water_wind() -> ComponentType {
    ComponentType::of::<vibe_renderer::WaterWind>("WaterWind")
        .unit("speed", METRES_PER_SECOND)
        .unit("open_water", METRES)
}

/// A sky: its picture, how it is turned and how bright it is.
fn sky(kind: ComponentType) -> ComponentType {
    kind.field("picture", FieldKind::asset(&["hdr"]))
        .unit("intensity", SKY)
        .unit("illuminance", LUX)
        .unit("rotation", DEGREES)
}

/// A sprite: its picture, its colour and where it is turned to.
fn sprite(kind: ComponentType) -> ComponentType {
    let facings = [
        SpriteFacing::Entity,
        SpriteFacing::Camera,
        SpriteFacing::CameraUpright,
    ];
    kind.field("picture", FieldKind::asset(&PICTURES))
        .field("color", FieldKind::Colour)
        .field("facing", FieldKind::choice_of(&facings))
}

/// The fields of the look of a text, which both text components have.
fn text(kind: ComponentType) -> ComponentType {
    let aligns = [
        TextAlign::Left,
        TextAlign::Center,
        TextAlign::Right,
        TextAlign::Justified,
    ];
    kind.field("look.color", FieldKind::Colour)
        .field("look.align", FieldKind::choice_of(&aligns))
        .field("look.font", FieldKind::asset(&["ttf", "otf"]))
}

/// A text in the world: the look of a text, and where it is put and how it faces.
fn in_world(kind: ComponentType) -> ComponentType {
    let facings = [TextFacing::Entity, TextFacing::Camera];
    let units = [TextUnits::World, TextUnits::Screen];
    text(kind)
        .field("anchor", places())
        .field("facing", FieldKind::choice_of(&facings))
        .field("units", FieldKind::choice_of(&units))
}

/// The places on the screen, or in a box, that a text is put at.
fn places() -> FieldKind {
    FieldKind::choice_of(&[
        ScreenPlace::TopLeft,
        ScreenPlace::Top,
        ScreenPlace::TopRight,
        ScreenPlace::Left,
        ScreenPlace::Center,
        ScreenPlace::Right,
        ScreenPlace::BottomLeft,
        ScreenPlace::Bottom,
        ScreenPlace::BottomRight,
    ])
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use serde_json::json;

    use super::*;

    #[derive(Default, Serialize, Deserialize)]
    struct Speed {
        metres: f32,
    }
    vibe_core::component!(Speed);

    #[test]
    fn a_type_registered_with_defaults_is_described_by_its_default() {
        let mut registry = ComponentRegistry::new();
        registry.register_with_defaults::<Speed>("Speed");
        let types = registry.component_types();
        let speed = types.get("Speed").expect("described");
        assert_eq!(speed.default, json!({ "metres": 0.0 }));
    }

    #[test]
    fn a_description_of_a_name_that_is_not_registered_is_not_written() {
        let mut registry = ComponentRegistry::new();
        registry.describe(ComponentType::new("Ghost", json!({})));
        assert!(registry.component_types().components.is_empty());
        assert!(registry.description("Ghost").is_some());
    }

    #[test]
    fn every_built_in_component_and_setting_is_described() {
        let registry = ComponentRegistry::with_builtins();
        let types = registry.component_types();
        let names: Vec<&str> = types.components.iter().map(|c| c.name.as_str()).collect();
        let mut registered: Vec<&str> = registry.registered_names().collect();
        registered.extend(crate::SCENE_SETTINGS);
        registered.sort_unstable();
        assert_eq!(names, registered);
        let text = types.get("TextOnScreen").expect("text");
        assert_eq!(text.kind_of("look.color"), Some(&FieldKind::Colour));
        let sprite = types.get("Sprite").expect("sprite");
        assert_eq!(sprite.kind_of("color"), Some(&FieldKind::Colour));
        let tint = types.get("Tint").expect("tint");
        assert_eq!(tint.kind_of("color"), Some(&FieldKind::Colour));
        let picture = FieldKind::asset(&PICTURES);
        assert_eq!(sprite.kind_of("picture"), Some(&picture));
        // So that the map of a pond gets into a pack and keeps its place when it is renamed.
        let water = types.get("WaterDepth").expect("water");
        assert_eq!(water.kind_of("map"), Some(&picture));
        let facings = [
            SpriteFacing::Entity,
            SpriteFacing::Camera,
            SpriteFacing::CameraUpright,
        ];
        assert_eq!(
            sprite.kind_of("facing"),
            Some(&FieldKind::choice_of(&facings))
        );
    }

    #[test]
    fn req_editor_088_built_in_types_give_the_units_of_light() {
        let types = ComponentRegistry::with_builtins().component_types();
        let unit = |name: &str, field: &str| {
            let kind = types.get(name).expect("described");
            kind.unit_of(field).map(str::to_owned)
        };
        assert_eq!(
            unit("DirectionalLight", "intensity").as_deref(),
            Some("lux")
        );
        assert_eq!(unit("PointLight", "intensity").as_deref(), Some("cd"));
        assert_eq!(unit("SpotLight", "intensity").as_deref(), Some("cd"));
        assert_eq!(unit("SpotLight", "outer_angle").as_deref(), Some("rad"));
        assert_eq!(
            unit("Material", "emissive_intensity").as_deref(),
            Some("cd/m²")
        );
        assert_eq!(unit("CameraExposure", "ev100").as_deref(), Some("EV100"));
        assert!(unit("Skybox", "intensity").is_some());
        assert_eq!(unit("Skybox", "illuminance").as_deref(), Some("lux"));
        assert_eq!(unit("AmbientLight", "intensity").as_deref(), Some("cd/m²"));
        assert_eq!(unit("FogSettings", "density").as_deref(), Some("/m"));
        assert_eq!(unit("FogSettings", "base_height").as_deref(), Some("m"));
        // The file of component types keeps them.
        let read = ComponentTypes::from_text(&types.to_text()).expect("read back");
        assert_eq!(read, types);
    }

    // REQ-EDITOR-270, criterion 5
    #[test]
    fn req_editor_270_the_settings_of_a_scene_are_described_with_colours_and_choices() {
        let types = ComponentRegistry::with_builtins().component_types();
        let ambient = types.get("AmbientLight").expect("the ambient light");
        assert_eq!(ambient.kind_of("color"), Some(&FieldKind::Colour));
        let fog = types.get("FogSettings").expect("the fog");
        assert_eq!(fog.kind_of("color"), Some(&FieldKind::Colour));
        let modes = ["Linear", "Exponential", "ExponentialSquared", "Curve"].map(str::to_owned);
        let choices = FieldKind::Choice {
            choices: modes.to_vec(),
        };
        assert_eq!(fog.kind_of("mode"), Some(&choices));
        assert_eq!(fog.default["enabled"], json!(false));
        // REQ-RND-097, criterion 6
        let bloom = types.get("SceneBloom").expect("the bloom");
        let default = json!({ "strength": 20.0, "width": 4.5, "edge": 6.0 });
        assert_eq!(bloom.default, default);
        assert_eq!(bloom.unit_of("width"), Some("%"));
        // REQ-RND-106, criterion 6
        assert_eq!(bloom.unit_of("edge"), Some("%"));
        // REQ-RND-098, criterion 7
        let grade = types.get("SceneGrade").expect("the grading");
        assert_eq!(grade.unit_of("temperature"), Some("K"));
        assert_eq!(grade.kind_of("shadows"), Some(&FieldKind::Colour));
        // REQ-RND-119, criterion 5
        let curves = ["AsProject", "None", "Reinhard", "ACES", "Filmic", "AgX"].map(str::to_owned);
        let curves = FieldKind::Choice {
            choices: curves.to_vec(),
        };
        assert_eq!(grade.kind_of("tone_curve"), Some(&curves));
        // REQ-RND-101, criterion 8
        let film = types.get("SceneFilm").expect("the film");
        // REQ-RND-108, criterion 6
        let choices = ["AsProject", "Off", "Still", "NewEachFrame"].map(str::to_owned);
        let choices = FieldKind::Choice {
            choices: choices.to_vec(),
        };
        assert_eq!(film.kind_of("dithering"), Some(&choices));
        let bounced = types.get("SceneBouncedLight").expect("the bounced light");
        assert_eq!(
            bounced.default,
            json!({ "largest_step": 2.0, "rounds_before_picture": 40 })
        );
        // REQ-RND-021, criterion 12
        let smoothing = types.get("SceneSmoothing").expect("the smoothing");
        assert_eq!(smoothing.default, json!({ "keep_thin_things": true }));
    }

    // REQ-RND-046, criterion 7
    #[test]
    fn req_rnd_046_the_editor_offers_the_texture_mapping_as_a_choice() {
        let types = ComponentRegistry::with_builtins().component_types();
        let material = types.get("Material").expect("material");
        let choices = vec!["Mesh".to_owned(), "Box".to_owned(), "Ground".to_owned()];
        let kind = material.kind_of("texture_mapping");
        assert_eq!(kind, Some(&FieldKind::Choice { choices }));
        assert_eq!(material.default["texture_mapping"], json!("Mesh"));
        assert_eq!(material.default["uv_scale"], json!([1.0, 1.0]));
    }
}
