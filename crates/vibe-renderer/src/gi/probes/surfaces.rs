//! The probes at surfaces on the GPU: their tables, and the looks around that place them
//! (ADR-0191).

use glam::Vec3;
use wgpu::{CommandEncoder, Device, Queue};

use super::super::grid::MAX_PROBES;
use super::super::surfaces::{Header, LiveSurfaces, HEADER_AT, PLACES_AT, SURFACE_PROBES};
use super::super::volumes::VolumeLayout;
use super::look::LookAround;
use super::{ProbeResources, Probes};
use crate::pass::KeptBindGroups;
use crate::work::CountedQueue;

/// Probes that the buffers hold in a scene with probes at its surfaces.
const WITH_SURFACES: u32 = MAX_PROBES + SURFACE_PROBES;

/// What the shaders have of the probes at surfaces, and the pass that looks for them.
#[derive(Default)]
pub(super) struct OnSurfaces {
    look: Option<LookAround>,
    header: Option<Header>,
}

impl Probes {
    /// Makes room for probes at surfaces, beside the `volumes` that the shaders have. Returns the
    /// buffers that were too small, as [`Probes::replace_volumes`].
    pub(crate) fn make_room_for_surfaces(
        &mut self,
        (device, queue): (&Device, &Queue),
        volumes: &VolumeLayout,
    ) -> Option<ProbeResources> {
        let replaced = self.grow(device, WITH_SURFACES)?;
        let uniform = volumes.uniform();
        queue.upload_buffer(&self.resources.volumes, 0, bytemuck::cast_slice(&uniform));
        Some(replaced)
    }

    /// Takes in the surfaces that a look around found, and looks around again when that is due.
    /// Returns whether probes are new.
    pub(crate) fn look_around(
        &mut self,
        groups: &mut KeptBindGroups,
        (device, queue, encoder): (&Device, &Queue, &mut CommandEncoder),
        surfaces: &mut LiveSurfaces,
        eye: Vec3,
    ) -> bool {
        let look = self
            .on_surfaces
            .look
            .get_or_insert_with(|| LookAround::new(device));
        let new = look
            .next_frame(device)
            .is_some_and(|(from, found)| surfaces.end_look(from, found));
        let next = surfaces.next_look().filter(|_| look.is_free());
        if let Some((number, scene)) = next.zip(self.scene.as_ref()) {
            look.ask(
                groups,
                (queue, encoder),
                scene,
                (eye, number, &surfaces.aims()),
            );
        }
        new
    }

    /// Hands the shaders the probes at surfaces, as far as they are others than before.
    pub(crate) fn set_surfaces(&mut self, queue: &Queue, surfaces: &mut LiveSurfaces, eye: Vec3) {
        if let Some(tables) = surfaces.take_tables() {
            queue.upload_buffer(&self.resources.volumes, PLACES_AT, &tables);
        }
        self.set_header(queue, surfaces.header(eye));
        self.resources.at_surfaces = true;
    }

    /// The scene has no probes at its surfaces any more.
    pub(crate) fn forget_surfaces(&mut self, queue: &Queue) {
        if let Some(look) = &mut self.on_surfaces.look {
            look.forget();
        }
        if self.on_surfaces.header.is_some() {
            self.set_header(queue, bytemuck::Zeroable::zeroed());
        }
        self.resources.at_surfaces = false;
    }

    fn set_header(&mut self, queue: &Queue, header: Header) {
        if self.on_surfaces.header != Some(header) {
            queue.upload_buffer(
                &self.resources.volumes,
                HEADER_AT,
                bytemuck::bytes_of(&header),
            );
            self.on_surfaces.header = Some(header);
        }
    }
}
