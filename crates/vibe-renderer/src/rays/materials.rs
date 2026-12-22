//! The cut-out part of raster materials. The alpha planes are packed in one storage buffer
//! so that a ray can test a material without binding all of the textures of a scene.

use std::collections::HashMap;
use wgpu::{AddressMode, Buffer, BufferUsages, Device, FilterMode};

use super::geometry::storage;
use super::RayError;
use crate::{Material, TextureMapping};

/// The base colour's alpha channel, at mip level zero, and its raster sampling settings.
/// Its texels run from left to right, then top to bottom, with one byte per texel.
#[derive(Clone, Copy)]
pub struct Coverage<'a> {
    pub size: [u32; 2],
    pub alpha: &'a [u8],
    pub filter: FilterMode,
    pub edges: AddressMode,
}

/// The raster material and, for a textured cut-out, its base-colour coverage.
/// Blended and transmissive surfaces are left out by the scene's caller.
#[derive(Clone, Copy)]
pub struct RayMaterial<'a> {
    pub material: &'a Material,
    pub coverage: Option<Coverage<'a>>,
}

impl<'a> RayMaterial<'a> {
    /// Associate a raster material with the alpha plane for its textured cut-out, if any.
    #[must_use]
    pub fn new(material: &'a Material, coverage: Option<Coverage<'a>>) -> Self {
        Self { material, coverage }
    }

    pub(super) fn masked(self) -> bool {
        self.material.alpha_cutoff.is_some_and(|c| c > 0.0)
    }
}

/// Each record has nine words; alpha planes follow the records in the same buffer.
pub(super) const WORDS: usize = 9;
pub(super) const NO_COVERAGE: u32 = u32::MAX;

type Planes<'a> = HashMap<([u32; 2], &'a [u8]), u32>;

pub(super) fn buffer(device: &Device, materials: &[RayMaterial<'_>]) -> Result<Buffer, RayError> {
    let words = words(materials)?;
    storage(
        device,
        "Ray materials and coverage",
        &words,
        BufferUsages::empty(),
    )
}

fn words(materials: &[RayMaterial<'_>]) -> Result<Vec<u32>, RayError> {
    let mut result = vec![
        0;
        materials
            .len()
            .checked_mul(WORDS)
            .ok_or_else(|| RayError::Limit("material count".into()))?
    ];
    let mut planes = HashMap::new();
    for (index, ray) in materials.iter().enumerate() {
        let record = record(&mut result, &mut planes, *ray)?;
        result[index * WORDS..(index + 1) * WORDS].copy_from_slice(&record);
    }
    Ok(result)
}

fn record<'a>(
    result: &mut Vec<u32>,
    planes: &mut Planes<'a>,
    ray: RayMaterial<'a>,
) -> Result<[u32; WORDS], RayError> {
    let material = ray.material;
    validate_parameters(material)?;
    if ray.masked() && material.base_color_texture.is_some() && ray.coverage.is_none() {
        return Err(RayError::Scene(
            "textured cut-out has no alpha coverage".into(),
        ));
    }
    let (offset, size, flags) = match ray.coverage.filter(|_| ray.masked()) {
        Some(coverage) => (
            plane(result, planes, coverage)?,
            coverage.size,
            sampling_flags(coverage.filter, coverage.edges)?,
        ),
        None => (NO_COVERAGE, [0; 2], 0),
    };
    Ok(header(material, offset, size, flags))
}

pub(super) fn validate_parameters(material: &Material) -> Result<(), RayError> {
    let cutoff = material.alpha_cutoff.unwrap_or(0.0);
    if !cutoff.is_finite() || !material.base_color.w.is_finite() || !material.uv_scale.is_finite() {
        return Err(RayError::Scene(
            "invalid material coverage parameters".into(),
        ));
    }
    Ok(())
}

pub(super) fn header(material: &Material, offset: u32, size: [u32; 2], flags: u32) -> [u32; WORDS] {
    let mapping = match material.texture_mapping {
        TextureMapping::Mesh => 0.0_f32,
        TextureMapping::Box => 1.0,
        TextureMapping::Ground => 2.0,
    };
    [
        material.base_color.w.to_bits(),
        material.alpha_cutoff.unwrap_or(0.0).to_bits(),
        offset,
        size[0],
        size[1],
        flags,
        material.uv_scale.x.to_bits(),
        material.uv_scale.y.to_bits(),
        mapping.to_bits(),
    ]
}

pub(super) fn sampling_flags(filter: FilterMode, address: AddressMode) -> Result<u32, RayError> {
    let edges = match address {
        AddressMode::Repeat => 0,
        AddressMode::ClampToEdge => 1,
        AddressMode::MirrorRepeat => 2,
        _ => {
            return Err(RayError::Scene(
                "unsupported alpha coverage address mode".into(),
            ))
        }
    };
    Ok(edges | if filter == FilterMode::Linear { 4 } else { 0 })
}

fn plane<'a>(
    result: &mut Vec<u32>,
    planes: &mut Planes<'a>,
    coverage: Coverage<'a>,
) -> Result<u32, RayError> {
    let [width, height] = coverage.size;
    let len = (width as usize).checked_mul(height as usize);
    if width == 0
        || height == 0
        || width > i32::MAX as u32 / 2
        || height > i32::MAX as u32 / 2
        || len != Some(coverage.alpha.len())
        || coverage.alpha.len() > u32::MAX as usize
    {
        return Err(RayError::Scene("invalid alpha coverage dimensions".into()));
    }
    let key = (coverage.size, coverage.alpha);
    if let Some(&offset) = planes.get(&key) {
        return Ok(offset);
    }
    let offset =
        u32::try_from(result.len()).map_err(|_| RayError::Limit("alpha coverage words".into()))?;
    let end = result
        .len()
        .checked_add(coverage.alpha.len().div_ceil(4))
        .ok_or_else(|| RayError::Limit("alpha coverage words".into()))?;
    if end >= u32::MAX as usize {
        return Err(RayError::Limit("alpha coverage words".into()));
    }
    for bytes in coverage.alpha.chunks(4) {
        let mut word = [0; 4];
        word[..bytes.len()].copy_from_slice(bytes);
        result.push(u32::from_le_bytes(word));
    }
    planes.insert(key, offset);
    Ok(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_rnd_027_coverage_planes_are_shared_and_packed() {
        let material = Material::default().with_alpha_cutoff(0.5);
        let coverage = Coverage {
            size: [3, 1],
            alpha: &[0, 100, 255],
            filter: FilterMode::Linear,
            edges: AddressMode::Repeat,
        };
        let ray = RayMaterial::new(&material, Some(coverage));
        let data = words(&[ray, ray]).expect("valid coverage");
        assert_eq!(data.len(), 2 * WORDS + 1);
        assert_eq!(data[2], (2 * WORDS) as u32);
        assert_eq!(data[2 + WORDS], data[2]);
        assert_eq!(data[2 * WORDS], u32::from_le_bytes([0, 100, 255, 0]));
    }
}
