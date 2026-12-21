//! Draw one vertex per corner so the shader can assign barycentric coordinates
//! even when the mesh shares its vertices (REQ-RND-083).
use super::{DrawList, DrawObject, ObjectTable};
use crate::work::CountedPass;
use wgpu::{BindGroup, RenderPass, RenderPipeline};

impl ObjectTable {
    pub(crate) fn draw_corners<'a>(
        &self,
        pass: &mut RenderPass<'_>,
        list: &DrawList,
        pipeline: impl Fn(&DrawObject) -> &'a RenderPipeline,
        mut geometry: impl FnMut(&DrawObject) -> Option<BindGroup>,
    ) {
        pass.set_bind_group(1, self.bind_group.as_ref(), &[]);
        for batch in &list.batches {
            let object = &self.objects[batch.object as usize];
            let Some(group) = geometry(object) else {
                continue;
            };
            pass.set_pipeline(pipeline(object));
            pass.set_bind_group(2, &group, &[]);
            pass.draw_counted(object.indices.clone(), batch.instances.clone());
        }
    }
}
