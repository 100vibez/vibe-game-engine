//! Replace instance rows without rebuilding mesh geometry or the software tree.

use glam::Mat4;
use wgpu::{CommandEncoder, Device};

#[cfg(not(target_arch = "wasm32"))]
use super::BackendScene;
use super::{bind, RayBackend, RayError, RayInstance, RayScene};
use crate::rays::Recording;

impl RayScene {
    /// Replace the rigid transforms before recording a consumer's rays in this encoder.
    /// Submit this encoder before, or with, any later rays that use the new snapshot.
    /// Hardware retains its BLASes. The software scene is static in this implementation.
    /// The caller can retain a bind group from an earlier snapshot until its GPU work completes.
    ///
    /// The scene takes what it records here as done. If the queue refuses the encoder, the
    /// caller has to call this again with the same transforms before it traces (REQ-RND-107).
    pub fn move_instances(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        transforms: &[Mat4],
    ) -> Result<(), RayError> {
        if transforms.len() != self.instances.len() {
            return Err(RayError::Scene(
                "transform count differs from instance count".into(),
            ));
        }
        if self.backend() == RayBackend::Software {
            return Err(RayError::Hardware(
                "moving exact ray scenes require hardware; use raster shadows".into(),
            ));
        }
        self.update(device, (encoder, None), transforms, None)
    }

    /// Update transforms and per-instance ray masks together before later queries.
    /// Both backends support changing masks; only hardware supports changing transforms.
    /// The encoder must be submitted before or with later queries using these rows.
    ///
    /// The scene takes what it records here as done. If the queue refuses the encoder, the
    /// caller has to call this again before it traces (REQ-RND-107).
    pub fn update_instances(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        transforms: &[Mat4],
        masks: &[u8],
    ) -> Result<(), RayError> {
        self.update(device, (encoder, None), transforms, Some(masks))
    }

    /// As [`Self::update_instances`], in a recording of the graph. The scene then counts
    /// what it records as done only once the queue took that recording (REQ-RND-107).
    pub(in crate::rays) fn update_in(
        &mut self,
        device: &Device,
        commands: (&mut CommandEncoder, Recording<'_>),
        transforms: &[Mat4],
        masks: &[u8],
    ) -> Result<(), RayError> {
        self.update(device, commands, transforms, Some(masks))
    }

    fn update(
        &mut self,
        device: &Device,
        (encoder, recording): (&mut CommandEncoder, Recording<'_>),
        transforms: &[Mat4],
        masks: Option<&[u8]>,
    ) -> Result<(), RayError> {
        if transforms.len() != self.instances.len()
            || masks.is_some_and(|masks| masks.len() != self.instances.len())
        {
            return Err(RayError::Scene(
                "transform or mask count differs from instance count".into(),
            ));
        }
        let same_transforms = unchanged_transforms(&self.instances, transforms);
        if self.backend() == RayBackend::Software && !same_transforms {
            return Err(RayError::Hardware(
                "moving exact ray scenes require hardware; use raster shadows".into(),
            ));
        }
        let same_masks = masks.is_none_or(|masks| {
            self.instances
                .iter()
                .zip(masks)
                .all(|(item, &mask)| item.mask == mask)
        });
        if same_transforms && same_masks {
            #[cfg(not(target_arch = "wasm32"))]
            if let BackendScene::Hardware(hardware) = &mut self.backend {
                hardware.build_pending(encoder, recording);
            }
            return Ok(());
        }
        let mut instances = self.instances.clone();
        for (index, (instance, transform)) in instances.iter_mut().zip(transforms).enumerate() {
            instance.transform = *transform;
            if let Some(masks) = masks {
                instance.mask = masks[index];
            }
        }
        self.replace_instances(device, (encoder, recording), instances)
    }

    fn replace_instances(
        &mut self,
        device: &Device,
        (encoder, recording): (&mut CommandEncoder, Recording<'_>),
        instances: Vec<RayInstance>,
    ) -> Result<(), RayError> {
        #[cfg(not(target_arch = "wasm32"))]
        let buffer = {
            let prepared = self
                .raster
                .as_mut()
                .map(|raster| raster.prepare(&instances))
                .transpose()?;
            let (metadata, hardware_instances) = prepared.as_ref().map_or(
                (instances.as_slice(), instances.as_slice()),
                |(metadata, hardware)| (metadata.as_slice(), hardware.as_slice()),
            );
            let buffer = self.buffers.geometry.instances(
                device,
                metadata,
                self.buffers.masked.len(),
                self.raster.is_some(),
            )?;
            if let BackendScene::Hardware(hardware) = &mut self.backend {
                let commands = (&mut *encoder, recording);
                hardware.moved(device, commands, hardware_instances, &self.buffers.masked)?;
            }
            buffer
        };
        #[cfg(target_arch = "wasm32")]
        let buffer = self.buffers.geometry.instances(
            device,
            &instances,
            self.buffers.masked.len(),
            false,
        )?;
        #[cfg(target_arch = "wasm32")]
        let _ = (encoder, recording);
        self.instances = instances;
        self.buffers.instance_buffer = buffer;
        self.group = bind(
            device,
            &self.pipelines.layout,
            &self.buffers.geometry,
            &self.buffers.instance_buffer,
            &self.buffers.materials,
            &self.backend,
        );
        Ok(())
    }

    pub(in crate::rays) fn instance_masks(&self) -> impl Iterator<Item = u8> + '_ {
        self.instances.iter().map(|instance| instance.mask)
    }
}

fn unchanged_transforms(instances: &[RayInstance], transforms: &[Mat4]) -> bool {
    instances
        .iter()
        .zip(transforms)
        .all(|(instance, transform)| {
            instance.transform.to_cols_array().map(f32::to_bits)
                == transform.to_cols_array().map(f32::to_bits)
        })
}
