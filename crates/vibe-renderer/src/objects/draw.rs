//! Draw each visible batch in order, including all three channels of each pane.
use super::{DrawList, DrawObject, ObjectTable, SurfaceKind};
use crate::work::CountedPass;
use glam::{Mat4, Vec3};
use std::sync::Arc;
use wgpu::{BindGroup, RenderPass, RenderPipeline};

impl ObjectTable {
    /// Model and material rows for an indexed draw of a water mesh.
    pub(crate) fn model_buffer(&self) -> &wgpu::Buffer {
        &self.rows_buffer
    }

    /// Whether an object sends out light.
    pub(crate) fn glows(&self, object: &DrawObject) -> bool {
        let row = &self.rows[object.row as usize];
        let strength = row.metallic_roughness[2];
        let mut parts = row.emissive_color[..3].iter();
        parts.any(|part| *part * strength > 0.0)
    }

    /// From the middle of the box around the mesh of an object to its sides, in the world.
    pub(crate) fn half_sides(&self, object: &DrawObject) -> [Vec3; 3] {
        let model = Mat4::from_cols_array_2d(&self.rows[object.row as usize].model);
        let half = object.local.half_size;
        [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z]
            .map(|side| model.transform_vector3(side))
    }

    /// Whether light goes through the object channel by channel, as through a thin pane.
    fn is_thin_glass(&self, object: &DrawObject) -> bool {
        self.rows[object.row as usize].emissive_color[3] != 0.
    }

    /// Whether an object, in view or not, is thin glass.
    pub(crate) fn has_thin_glass(&self) -> bool {
        let mut objects = self.objects.iter();
        objects.any(|o| o.kind == SurfaceKind::Transparent && self.is_thin_glass(o))
    }

    /// Draws a list. The table is bound at the group `table`.
    ///
    /// `material` is the group of the textures, and the ones for objects without any.
    /// `pipeline` chooses how an object is drawn.
    pub fn draw<'a>(
        &self,
        pass: &mut RenderPass<'_>,
        list: &DrawList,
        table: u32,
        material: Option<(u32, &BindGroup)>,
        pipeline: impl Fn(&DrawObject) -> &'a RenderPipeline,
    ) {
        self.draw_layers(pass, list, table, (material, None), pipeline, None);
    }

    /// Draws a list as [`Self::draw`] does. `ground` is the group of the layers of ground, for a
    /// pass that draws them, and `glass` gives the pipelines of the channels of thin glass.
    pub(crate) fn draw_layers<'a>(
        &self,
        pass: &mut RenderPass<'_>,
        list: &DrawList,
        table: u32,
        (material, ground): (Option<(u32, &BindGroup)>, Option<u32>),
        pipeline: impl Fn(&DrawObject) -> &'a RenderPipeline,
        glass: Option<&dyn Fn() -> &'a [RenderPipeline; 3]>,
    ) {
        pass.set_bind_group(table, self.bind_group.as_ref(), &[]);
        let mut last: Option<&DrawObject> = None;
        for batch in &list.batches {
            let object = &self.objects[batch.object as usize];
            let chosen = pipeline(object);
            if last.is_none_or(|last| !std::ptr::eq(pipeline(last), chosen)) {
                pass.set_pipeline(chosen);
            }
            let same_mesh = last.is_some_and(|last| {
                Arc::ptr_eq(&last.vertex_buffer, &object.vertex_buffer)
                    && Arc::ptr_eq(&last.index_buffer, &object.index_buffer)
            });
            if !same_mesh {
                pass.set_vertex_buffer(0, object.vertex_buffer.slice(..));
                // Where no map reads the second coordinates, any buffer of the size does.
                let second = object.second_coordinates.as_ref();
                pass.set_vertex_buffer(1, second.unwrap_or(&object.vertex_buffer).slice(..));
                pass.set_index_buffer(object.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            }
            let channels = glass
                .filter(|_| self.is_thin_glass(object))
                .map(|get| get());
            if let (Some(group), Some(layers)) = (ground, &object.ground) {
                pass.set_bind_group(group, layers.as_ref(), &[]);
            }
            draw_surface(pass, object, batch, last, material, chosen, channels);
            last = Some(object);
        }
    }
}
fn draw_surface(
    pass: &mut RenderPass<'_>,
    object: &DrawObject,
    batch: &super::Batch,
    last: Option<&DrawObject>,
    material: Option<(u32, &BindGroup)>,
    chosen: &RenderPipeline,
    glass: Option<&[RenderPipeline; 3]>,
) {
    if let Some((group, none)) = material {
        let textures = |object: &DrawObject| object.material.as_ref().map(Arc::as_ptr);
        if last.map(textures) != Some(textures(object)) {
            pass.set_bind_group(group, object.material.as_deref().unwrap_or(none), &[]);
        }
    }
    let draw = |pass: &mut RenderPass<'_>| {
        pass.draw_indexed_counted(object.indices.clone(), 0, batch.instances.clone());
    };
    if let Some(channels) = glass {
        for channel in channels {
            pass.set_pipeline(channel);
            draw(pass);
        }
        pass.set_pipeline(chosen);
    } else {
        draw(pass);
    }
}
