//! Material rows and mip-zero coverage share one storage buffer. The growing prefix is
//! rewritten when its layout changes; alpha planes are packed only on view cache misses.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Weak};

use wgpu::{Buffer, BufferUsages, CommandEncoder, Device, TextureView};

use crate::{work::CountedDevice, Material};

use super::super::{
    materials::{header, sampling_flags, validate_parameters, NO_COVERAGE, WORDS},
    pipeline::RayPipelines,
    raster_materials::{PackJob, RasterCoverage},
    RayError,
};
use super::{arena::Arena, CachedRasterCoverage};

struct Plane {
    source: Weak<TextureView>,
    words: Range<u32>,
}

pub(super) struct Materials {
    arena: Arena,
    planes: HashMap<usize, Plane>,
    headers: Vec<u32>,
    previous: Option<Buffer>,
    pub packs: u64,
    dirty: bool,
}

impl Materials {
    pub fn new(device: &Device) -> Self {
        Self {
            arena: Arena::new(device, "Ray coverage", 4),
            planes: HashMap::new(),
            headers: Vec::new(),
            previous: None,
            packs: 0,
            dirty: false,
        }
    }

    pub fn prune(&mut self) -> bool {
        let before = self.planes.len();
        self.planes.retain(|_, plane| {
            if plane.source.strong_count() != 0 {
                return true;
            }
            self.arena.release(plane.words.clone());
            false
        });
        self.planes.len() != before
    }

    pub fn reserve(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        count: usize,
        reclaim: bool,
    ) -> Result<usize, RayError> {
        let count = count.min(self.arena.max_prefix() as usize / WORDS);
        self.arena
            .reserve_prefix(device, encoder, (count * WORDS) as u32, reclaim)?;
        Ok(count)
    }

    pub fn record(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        pipelines: &RayPipelines,
        material: &Material,
        coverage: Option<CachedRasterCoverage<'_>>,
    ) -> Result<[u32; WORDS], RayError> {
        validate_parameters(material)?;
        let masked = material.alpha_cutoff.is_some_and(|cutoff| cutoff > 0.0);
        let (offset, size, flags) = if let Some(coverage) = coverage.filter(|_| masked) {
            let flags = sampling_flags(coverage.filter, coverage.edges)?;
            let offset = self.plane(device, encoder, pipelines, coverage)?;
            (offset, coverage.size, flags)
        } else {
            (NO_COVERAGE, [0; 2], 0)
        };
        Ok(header(material, offset, size, flags))
    }

    fn plane(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        pipelines: &RayPipelines,
        coverage: CachedRasterCoverage<'_>,
    ) -> Result<u32, RayError> {
        let key = Arc::as_ptr(coverage.view) as usize;
        if let Some(plane) = self.planes.get(&key) {
            return Ok(self.arena.prefix() + plane.words.start);
        }
        let [width, height] = coverage.size;
        let texels = width
            .checked_mul(height)
            .filter(|n| *n != 0)
            .ok_or_else(|| RayError::Scene("invalid raster alpha coverage dimensions".into()))?;
        let words = self.arena.allocate(device, encoder, texels.div_ceil(4))?;
        let offset = self.arena.prefix() + words.start;
        let job = PackJob {
            coverage: RasterCoverage {
                view: coverage.view,
                size: coverage.size,
                filter: coverage.filter,
                edges: coverage.edges,
            },
            offset,
        };
        if let Err(error) =
            pipelines
                .alpha_pack(device)
                .encode(device, encoder, self.arena.buffer(), &job)
        {
            self.arena.release(words);
            return Err(error);
        }
        self.planes.insert(
            key,
            Plane {
                source: Arc::downgrade(coverage.view),
                words,
            },
        );
        self.packs += 1;
        self.dirty = true;
        Ok(offset)
    }

    /// Write changed material records, or every active record after an arena replacement.
    /// A coverage growth copies only the old data region so its header reservation must be
    /// initialized again even if the corresponding records have identical contents.
    pub fn write(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        records: Vec<u32>,
    ) -> Buffer {
        let buffer = self.arena.buffer();
        let changed_buffer = self.previous.as_ref() != Some(buffer);
        let mut start = None;
        for (row, record) in records.as_chunks::<WORDS>().0.iter().enumerate() {
            let offset = row * WORDS;
            let changed = changed_buffer
                || self.headers.get(offset..offset + WORDS) != Some(record.as_slice());
            match (start, changed) {
                (None, true) => start = Some(offset),
                (Some(first), false) => {
                    upload(device, encoder, buffer, first, &records[first..offset]);
                    self.dirty = true;
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(first) = start {
            upload(device, encoder, buffer, first, &records[first..]);
            self.dirty = true;
        }
        self.headers = records;
        self.previous = Some(buffer.clone());
        buffer.clone()
    }

    pub fn take_dirty(&mut self) -> bool {
        let grew = self.arena.take_grew();
        let dirty = std::mem::take(&mut self.dirty);
        grew || dirty
    }

    #[cfg(test)]
    pub fn limit_for_test(&mut self, words: u32) {
        self.arena.limit_for_test(words);
    }

    pub fn bytes(&self) -> u64 {
        self.arena.bytes()
    }
    pub fn len(&self) -> usize {
        self.planes.len()
    }
}

fn upload(
    device: &Device,
    encoder: &mut CommandEncoder,
    buffer: &Buffer,
    first: usize,
    words: &[u32],
) {
    let source = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Updated ray material rows"),
        contents: bytemuck::cast_slice(words),
        usage: BufferUsages::COPY_SRC,
    });
    encoder.copy_buffer_to_buffer(&source, 0, buffer, first as u64 * 4, source.size());
}
