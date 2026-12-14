//! The bindings of the drawings of the sky, kept from one drawing to the next.
//!
//! Each drawing reads the same buffer of numbers, written once before it. The bindings change
//! only with the picture of the sky and with the size of its cube map, so drawing the sky
//! again for another sun or another exposure creates no buffer and no binding.

use wgpu::{BindGroup, Buffer, Device};

use super::pipelines::{Inputs, Pipelines};
use super::SkyMaps;

/// The bindings of the drawings, and what they were made for.
pub(super) struct Groups {
    /// The picture, by its number, and the cube map of the sky, by its number.
    made_for: (u64, u64),
    /// Draws the sky.
    pub sky: BindGroup,
    /// Draws each smaller level of the sky from the one before it, from the second level on.
    pub halves: Vec<BindGroup>,
    /// Draws the maps for matt surfaces and for mirrors from the sky.
    pub filters: BindGroup,
}

impl Groups {
    /// Whether they were made for the picture `picture` and the cube map `sky`.
    pub fn fit(&self, picture: u64, sky: u64) -> bool {
        self.made_for == (picture, sky)
    }

    /// Makes the bindings of the maps `maps` for the picture with the number `picture`.
    pub fn new(
        device: &Device,
        maps: &SkyMaps,
        (picture, picture_view): (u64, &wgpu::TextureView),
        params: &Buffer,
    ) -> Self {
        let pipelines: &Pipelines = &maps.pipelines;
        let inputs = |sky, sampler| inputs_of(maps, picture_view, sky, sampler);
        // The sky is drawn without reading it, so another map stands in for it.
        let sky_inputs = inputs(&maps.matt.view, &maps.picture_sampler);
        let halves = (1..maps.sky.texture.mip_level_count())
            .map(|level| {
                let above = maps.sky.level(level - 1);
                let inputs = inputs_of(maps, picture_view, &above, &maps.sampler);
                pipelines.bind_group(device, params, &inputs)
            })
            .collect();
        Self {
            made_for: (picture, maps.sky_number),
            sky: pipelines.bind_group(device, params, &sky_inputs),
            halves,
            filters: pipelines.bind_group(device, params, &inputs(&maps.sky.view, &maps.sampler)),
        }
    }
}

/// What a drawing of the maps reads: the picture, a map of the sky and the tables of the air.
fn inputs_of<'a>(
    maps: &'a SkyMaps,
    picture: &'a wgpu::TextureView,
    sky: &'a wgpu::TextureView,
    sampler: &'a wgpu::Sampler,
) -> Inputs<'a> {
    Inputs {
        picture,
        sky,
        sampler,
        tables: maps.air.views(),
        table_sampler: maps.air.sampler(),
    }
}
