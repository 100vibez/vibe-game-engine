use bevy_ecs::prelude::*;
use glam::{Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// Material component defining surface appearance
#[derive(Component, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Material {
    /// Base color (RGBA)
    pub color: Vec4,
    /// Metallic factor (0.0 = dielectric, 1.0 = metallic)
    pub metallic: f32,
    /// Roughness factor (0.0 = smooth, 1.0 = rough)
    pub roughness: f32,
    /// Emissive color (RGB, HDR values allowed)
    pub emissive: Vec3,
}

impl Material {
    pub fn new(color: Vec4) -> Self {
        Self {
            color,
            ..Default::default()
        }
    }

    pub fn from_rgb(r: f32, g: f32, b: f32) -> Self {
        Self {
            color: Vec4::new(r, g, b, 1.0),
            ..Default::default()
        }
    }

    pub fn red() -> Self {
        Self::from_rgb(1.0, 0.2, 0.2)
    }

    pub fn green() -> Self {
        Self::from_rgb(0.2, 1.0, 0.2)
    }

    pub fn blue() -> Self {
        Self::from_rgb(0.2, 0.2, 1.0)
    }

    pub fn white() -> Self {
        Self::from_rgb(1.0, 1.0, 1.0)
    }
}

impl Default for Material {
    fn default() -> Self {
        Self {
            color: Vec4::new(1.0, 1.0, 1.0, 1.0),
            metallic: 0.0,
            roughness: 0.5,
            emissive: Vec3::ZERO,
        }
    }
}

/// Model uniform for GPU (model matrix + color)
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelUniform {
    pub model: [[f32; 4]; 4],
    pub color: [f32; 4],
}

impl ModelUniform {
    pub fn new() -> Self {
        Self {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }
}
