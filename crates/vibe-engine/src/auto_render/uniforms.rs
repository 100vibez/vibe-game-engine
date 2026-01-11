//! GPU-compatible uniform buffer structures for PBR rendering.
//!
//! This module contains all the uniform structures that are passed to shaders,
//! including camera, lighting, and model uniforms.

use glam::{Mat4, Vec3};
use vibe_renderer::Material;

/// GPU-compatible camera uniform matching PBR shader layout.
///
/// Layout matches `pbr_forward.wgsl` `CameraUniform`:
/// - `view_proj`: mat4x4<f32>
/// - `camera_position`: vec3<f32>
/// - _padding: f32
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PbrCameraUniform {
    pub view_proj: [[f32; 4]; 4],
    pub camera_position: [f32; 4], // xyz = position, w = padding
}

impl PbrCameraUniform {
    pub fn new() -> Self {
        Self {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_position: [0.0, 0.0, 0.0, 0.0],
        }
    }

    pub fn update(&mut self, view: Mat4, projection: Mat4, camera_pos: Vec3) {
        self.view_proj = (projection * view).to_cols_array_2d();
        self.camera_position = [camera_pos.x, camera_pos.y, camera_pos.z, 0.0];
    }
}

/// GPU-compatible lighting uniform matching PBR shader layout.
///
/// Layout matches `pbr_forward.wgsl` `LightingUniform`:
/// - `ambient_color`: vec3<f32>
/// - `ambient_intensity`: f32
/// - `num_directional_lights`: u32
/// - `num_point_lights`: u32
/// - `num_spot_lights`: u32
/// - _padding: u32
/// - `directional_lights`: array<`DirectionalLight`, 4>
/// - `point_lights`: array<`PointLight`, 64>
/// - `spot_lights`: array<`SpotLight`, 32>
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PbrLightingUniform {
    // Ambient light
    pub ambient_color: [f32; 3],
    pub ambient_intensity: f32,
    // Light counts
    pub num_directional: u32,
    pub num_point: u32,
    pub num_spot: u32,
    pub _padding: u32,
    // Light arrays
    pub directional_lights: [PbrDirectionalLight; 4],
    pub point_lights: [PbrPointLight; 64],
    pub spot_lights: [PbrSpotLight; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PbrDirectionalLight {
    pub direction: [f32; 3],
    pub _padding0: f32,
    pub color: [f32; 3],
    pub intensity: f32,
}

impl Default for PbrDirectionalLight {
    fn default() -> Self {
        Self {
            direction: [0.0, -1.0, 0.0],
            _padding0: 0.0,
            color: [0.0, 0.0, 0.0],
            intensity: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PbrPointLight {
    pub position: [f32; 3],
    pub range: f32,
    pub color: [f32; 3],
    pub intensity: f32,
}

impl Default for PbrPointLight {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            range: 10.0,
            color: [0.0, 0.0, 0.0],
            intensity: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PbrSpotLight {
    pub position: [f32; 3],
    pub range: f32,
    pub direction: [f32; 3],
    pub inner_cone_cos: f32,
    pub color: [f32; 3],
    pub outer_cone_cos: f32,
    pub intensity: f32,
    pub _padding0: f32,
    pub _padding1: f32,
    pub _padding2: f32,
}

impl Default for PbrSpotLight {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            range: 10.0,
            direction: [0.0, -1.0, 0.0],
            inner_cone_cos: 0.9,
            color: [0.0, 0.0, 0.0],
            outer_cone_cos: 0.7,
            intensity: 0.0,
            _padding0: 0.0,
            _padding1: 0.0,
            _padding2: 0.0,
        }
    }
}

impl PbrLightingUniform {
    pub fn new() -> Self {
        Self {
            ambient_color: [0.1, 0.1, 0.1],
            ambient_intensity: 1.0,
            num_directional: 0,
            num_point: 0,
            num_spot: 0,
            _padding: 0,
            directional_lights: [PbrDirectionalLight::default(); 4],
            point_lights: [PbrPointLight::default(); 64],
            spot_lights: [PbrSpotLight::default(); 32],
        }
    }

    pub fn set_ambient(&mut self, color: Vec3, intensity: f32) {
        self.ambient_color = [color.x, color.y, color.z];
        self.ambient_intensity = intensity;
    }

    pub fn add_directional(&mut self, direction: Vec3, color: Vec3, intensity: f32) {
        let idx = self.num_directional as usize;
        if idx < 4 {
            let dir = direction.normalize_or_zero();
            self.directional_lights[idx] = PbrDirectionalLight {
                direction: [dir.x, dir.y, dir.z],
                _padding0: 0.0,
                color: [color.x, color.y, color.z],
                intensity,
            };
            self.num_directional += 1;
        }
    }

    pub fn add_point(&mut self, position: Vec3, color: Vec3, intensity: f32, range: f32) {
        let idx = self.num_point as usize;
        if idx < 64 {
            self.point_lights[idx] = PbrPointLight {
                position: [position.x, position.y, position.z],
                range,
                color: [color.x, color.y, color.z],
                intensity,
            };
            self.num_point += 1;
        }
    }

    pub fn add_spot(
        &mut self,
        position: Vec3,
        direction: Vec3,
        color: Vec3,
        intensity: f32,
        range: f32,
        inner_angle: f32,
        outer_angle: f32,
    ) {
        let idx = self.num_spot as usize;
        if idx < 32 {
            let dir = direction.normalize_or_zero();
            self.spot_lights[idx] = PbrSpotLight {
                position: [position.x, position.y, position.z],
                range,
                direction: [dir.x, dir.y, dir.z],
                inner_cone_cos: inner_angle.cos(),
                color: [color.x, color.y, color.z],
                outer_cone_cos: outer_angle.cos(),
                intensity,
                _padding0: 0.0,
                _padding1: 0.0,
                _padding2: 0.0,
            };
            self.num_spot += 1;
        }
    }
}

/// GPU-compatible model uniform matching PBR shader layout.
///
/// Layout matches `pbr_forward.wgsl` `ModelUniform`:
/// - model: mat4x4<f32>
/// - `normal_matrix`: mat4x4<f32>
/// - `base_color`: vec4<f32>
/// - `metallic_roughness`: vec4<f32> (metallic, roughness, `emissive_strength`, `normal_scale`)
/// - `emissive_color`: vec3<f32> + _padding: f32
/// - `texture_params`: vec4<f32> (`texture_flags`, `ao_strength`, padding, padding)
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PbrModelUniform {
    pub model: [[f32; 4]; 4],
    pub normal_matrix: [[f32; 4]; 4],
    pub base_color: [f32; 4],
    pub metallic_roughness: [f32; 4], // x=metallic, y=roughness, z=emissive_strength, w=normal_scale
    pub emissive_color: [f32; 4],     // xyz=color, w=padding
    pub texture_params: [f32; 4],     // x=texture_flags (as f32), y=ao_strength, z,w=padding
}

impl PbrModelUniform {
    pub fn new() -> Self {
        Self {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            normal_matrix: Mat4::IDENTITY.to_cols_array_2d(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            metallic_roughness: [0.0, 0.5, 0.0, 1.0], // metallic=0, roughness=0.5, emissive=0, normal_scale=1
            emissive_color: [0.0, 0.0, 0.0, 0.0],
            texture_params: [0.0, 1.0, 0.0, 0.0], // no textures, ao_strength=1
        }
    }

    pub fn from_material(material: &Material) -> Self {
        // Calculate texture flags based on which textures are present
        use vibe_renderer::material::TextureFlags;
        let mut texture_flags: u32 = 0;
        if material.base_color_texture.is_some() {
            texture_flags |= TextureFlags::HAS_BASE_COLOR;
        }
        if material.metallic_roughness_texture.is_some() {
            texture_flags |= TextureFlags::HAS_METALLIC_ROUGHNESS;
        }
        if material.normal_texture.is_some() {
            texture_flags |= TextureFlags::HAS_NORMAL;
        }
        if material.emissive_texture.is_some() {
            texture_flags |= TextureFlags::HAS_EMISSIVE;
        }
        if material.ao_texture.is_some() {
            texture_flags |= TextureFlags::HAS_OCCLUSION;
        }

        Self {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            normal_matrix: Mat4::IDENTITY.to_cols_array_2d(),
            base_color: material.base_color.to_array(),
            metallic_roughness: [
                material.metallic,
                material.roughness,
                material.emissive_intensity,
                material.normal_scale,
            ],
            emissive_color: [
                material.emissive.x,
                material.emissive.y,
                material.emissive.z,
                0.0, // padding
            ],
            texture_params: [
                f32::from_bits(texture_flags),
                material.ao_strength,
                0.0,
                0.0,
            ],
        }
    }

    pub fn with_transform(mut self, transform: Mat4) -> Self {
        self.model = transform.to_cols_array_2d();
        self.normal_matrix = transform.inverse().transpose().to_cols_array_2d();
        self
    }
}
