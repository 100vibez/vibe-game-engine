//! The shadow maps of the sun.
//!
//! A map is kept from frame to frame. It is drawn again when the camera has moved away
//! from its centre, when the light turns, or when something in it changes. Of several maps
//! that the camera has moved away from, a frame draws one (`turns`). While objects
//! move, they are drawn in every frame, on top of a copy of the map with those that do not.
//! Shipped engines do the same and call it mixed cached shadow maps.
//!
//! An object that has stopped stays in the map as it was drawn last. It joins the map of
//! the still objects the next time that something changes there, so that a scene in which
//! nothing happens draws no map.

use std::sync::{Arc, Mutex};

use glam::Vec3;
use wgpu::{
    BindGroup, Buffer, CommandEncoder, Device, LoadOp, Operations,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp, Texture, TextureView,
    TextureViewDescriptor, TextureViewDimension,
};

use crate::csm::{cascade_center, reach_scale, Cascade, CsmConfig, CsmUniform, MAX_CASCADES};
use crate::objects::{Bounds, DrawObject, ObjectTable, Viewer};
use crate::shadow::{ShadowLight, ShadowPipeline, SHADOW_DEPTH_FORMAT};
use crate::texture_utils::DefaultTextures;

use turns::Need;

use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedQueue};

mod turns;

/// One map and what it shows.
struct KeptCascade {
    cascade: Cascade,
    /// The reach that the settings gave, before it was scaled.
    setting: f32,
    /// Whether objects that are still by now are missing in the map of the still ones.
    lacks_settled: bool,
    /// For how many frames it has waited to be drawn again.
    waited: u32,
}

impl KeptCascade {
    /// Whether the map has to be drawn again, and whether something that moves has changed
    /// in it. The camera is at `eye`, `setting` is the reach that the settings give, and
    /// `scale` how much further it reaches.
    fn look(
        &mut self,
        table: &ObjectTable,
        (eye, setting, scale): (Vec3, f32, f32),
    ) -> (Need, bool) {
        let (cascade, reach) = (self.cascade, setting * scale);
        let sees = |places: &[Bounds]| places.iter().any(|p| cascade.sees(p.center, p.radius));
        // What casts no shadow changes no map when it moves (REQ-RND-157).
        let changed = (table.caster_changes()).any(|(_, p)| cascade.sees(p.center, p.radius));
        let (still_changes, settled) = table.still_casters();
        self.lacks_settled |= sees(settled);
        if sees(still_changes)
            || (changed && self.lacks_settled)
            || (self.setting - setting).abs() >= 1e-3
        {
            return (Need::AtOnce, changed);
        }
        let off = cascade.center.distance(eye) + (cascade.reach - reach).abs();
        let need = Need::of_move(off, reach, self.waited);
        self.waited = need.waited_after();
        (need, changed)
    }
}

/// The maps, which are replaced when their size changes.
struct Maps {
    /// Objects that do not move.
    still: Texture,
    /// All objects. The shaders read this one.
    shown: Texture,
    all_layers: Arc<TextureView>,
}

struct State {
    config: CsmConfig,
    to_light: Vec3,
    maps: Maps,
    kept: [Option<KeptCascade>; MAX_CASCADES],
    /// The frame of the object table that the maps are of.
    frame: u32,
    /// The view and projection of each map, for drawing it.
    lights: [ShadowLight; MAX_CASCADES],
}

impl State {
    /// What each map of these `reaches` needs, as `KeptCascade::look`.
    fn look(
        &mut self,
        table: &ObjectTable,
        reaches: &[f32],
        (eye, scale): (Vec3, f32),
    ) -> [(Need, bool); MAX_CASCADES] {
        let mut found = [(Need::Nothing, false); MAX_CASCADES];
        for ((found, kept), &setting) in found.iter_mut().zip(&mut self.kept).zip(reaches) {
            // A map that shows nothing yet does not wait.
            *found = kept.as_mut().map_or((Need::AtOnce, false), |kept| {
                kept.look(table, (eye, setting, scale))
            });
        }
        found
    }
}

/// Draws the shadow maps of the first directional light that casts shadows.
pub struct ShadowPass {
    pipeline: ShadowPipeline,
    /// For materials without textures.
    untextured: BindGroup,
    uniform: Arc<Buffer>,
    state: Mutex<State>,
}

impl ShadowPass {
    /// Creates the pass with its shadow maps.
    #[must_use]
    pub fn new(device: &Device, queue: &wgpu::Queue, cascades: CsmConfig) -> Self {
        let uniform = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Sun Shadow Uniform"),
            contents: bytemuck::bytes_of(&CsmUniform::disabled()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let pipeline = ShadowPipeline::for_sun(device);
        Self {
            untextured: pipeline.create_untextured(device, &DefaultTextures::new(device, queue)),
            uniform: Arc::new(uniform),
            state: Mutex::new(State {
                config: cascades,
                to_light: Vec3::ZERO,
                maps: Maps::new(device, cascades.cascade_resolution),
                kept: Default::default(),
                frame: 0,
                lights: std::array::from_fn(|_| pipeline.create_light(device, "Sun Shadow Light")),
            }),
            pipeline,
        }
    }

    /// Draws a map again, if it is to be drawn (`redraw`), or only the moving objects on it,
    /// if one has `changed`. `setting` is the reach that the settings give, and `scale` how
    /// much further it reaches.
    fn update(
        &self,
        ctx: &mut NodeContext<'_>,
        table: &ObjectTable,
        state: &mut State,
        layer: usize,
        (eye, setting, scale): (Vec3, f32, f32),
        (redraw, changed): (bool, bool),
    ) -> Cascade {
        let resolution = state.config.cascade_resolution;
        let valid = state.kept[layer].take().filter(|_| !redraw);
        let redraw = valid.is_none();
        let kept = valid.unwrap_or_else(|| KeptCascade {
            cascade: Cascade::new(eye, setting * scale, state.to_light, resolution),
            setting,
            lacks_settled: false,
            waited: 0,
        });
        let cascade = kept.cascade;
        state.kept[layer] = Some(kept);
        if !redraw && !changed {
            return cascade;
        }
        let sees = |object: &DrawObject| cascade.sees(object.bounds.center, object.bounds.radius);
        let map = (layer, &cascade);
        let light = state.lights[layer].write(ctx.queue, &cascade.view_proj);
        if redraw {
            let still = (&state.maps.still, map);
            self.draw(ctx, table, still, light, LoadOp::Clear(1.0), false);
        }
        copy_layer(ctx.encoder, &state.maps.still, &state.maps.shown, layer);
        if table
            .objects()
            .iter()
            .any(|o| o.moving && o.is_caster() && sees(o))
        {
            self.draw(
                ctx,
                table,
                (&state.maps.shown, map),
                light,
                LoadOp::Load,
                true,
            );
        }
        cascade
    }

    /// Draws the objects that move, or those that do not, into the layer of a map.
    fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        table: &ObjectTable,
        (maps, (layer, cascade)): (&Texture, (usize, &Cascade)),
        light: &BindGroup,
        load: LoadOp<f32>,
        moving: bool,
    ) {
        let target = layer_view(maps, layer);
        let list = table.list_casters(ctx.queue, Viewer::of_sun_map(cascade), |object| {
            object.moving == moving && cascade.sees(object.bounds.center, object.bounds.radius)
        });
        crate::work::count_sun_map(layer, table.counts_of(&list));
        let mut pass = ctx.encoder.start_render_pass(&RenderPassDescriptor {
            label: Some("Sun Shadow Map"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &target,
                depth_ops: Some(Operations {
                    load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.pipeline
            .draw(&mut pass, table, &list, light, &self.untextured);
    }
}

impl Maps {
    fn new(device: &Device, resolution: u32) -> Self {
        use wgpu::TextureUsages as Usage;
        let create = |label, usage| {
            device.make_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: resolution,
                    height: resolution,
                    depth_or_array_layers: MAX_CASCADES as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: SHADOW_DEPTH_FORMAT,
                usage: usage | Usage::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let shown = create("Sun Shadow Maps", Usage::TEXTURE_BINDING | Usage::COPY_DST);
        let all_layers = shown.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        Self {
            still: create("Sun Shadow Maps of Still Objects", Usage::COPY_SRC),
            shown,
            all_layers: Arc::new(all_layers),
        }
    }
}

fn layer_view(texture: &Texture, layer: usize) -> TextureView {
    texture.create_view(&TextureViewDescriptor {
        label: Some("Sun Shadow Map Layer"),
        dimension: Some(TextureViewDimension::D2),
        base_array_layer: layer as u32,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

fn copy_layer(encoder: &mut CommandEncoder, from: &Texture, to: &Texture, layer: usize) {
    let place = |texture| wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d {
            x: 0,
            y: 0,
            z: layer as u32,
        },
        aspect: wgpu::TextureAspect::All,
    };
    let size = wgpu::Extent3d {
        depth_or_array_layers: 1,
        ..from.size()
    };
    encoder.copy_texture_to_texture(place(from), place(to), size);
}

impl Node for ShadowPass {
    fn name(&self) -> &str {
        "shadows"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let mut state = self.state.lock().expect("shadow maps lock poisoned");
        let config = resources.settings.cascades;
        if config.cascade_resolution != state.config.cascade_resolution {
            state.maps = Maps::new(ctx.device, config.cascade_resolution);
            state.kept = Default::default();
        }
        state.config = config;

        let mut uniform = CsmUniform::disabled();
        if let Some(to_light) = resources.shadow_light_direction {
            if to_light != state.to_light {
                state.to_light = to_light;
                state.kept = Default::default();
            }
            let table = resources.object_table()?;
            if table.frame() != state.frame.wrapping_add(1) {
                // Nobody has followed what changed in the maps since they were drawn.
                state.kept = Default::default();
            }
            state.frame = table.frame();
            let (center, scale) = placement(resources, &table, &config);
            let reaches = config.reaches();
            let found = state.look(&table, &reaches, (center, scale));
            let drawn = turns::drawn(&found.map(|(need, _)| need));
            let cascades: Vec<_> = reaches
                .into_iter()
                .enumerate()
                .map(|(layer, setting)| {
                    let place = (center, setting, scale);
                    let what = (drawn[layer], found[layer].1);
                    self.update(ctx, &table, &mut state, layer, place, what)
                })
                .collect();
            uniform = CsmUniform::new(&config, &cascades);
            let is_smoothed = resources.jitter_offset != [0.0, 0.0];
            uniform.edge_turn = edge_turn(is_smoothed, resources.taa_frame_index);
        }
        ctx.queue
            .upload_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        let mut outputs = resources.outputs.borrow_mut();
        outputs.shadow_maps = Some(Arc::clone(&state.maps.all_layers));
        outputs.cascades = Some(Arc::clone(&self.uniform));
        Ok(())
    }
}

/// How far the reads for the edge of a shadow are turned in a frame, in turns, or less than 0
/// for reads that are the same for every pixel. Only smoothing over time makes one picture from
/// frames whose reads differ. The golden ratio spreads any number of them evenly. It is taken
/// as a whole number of parts of a turn, which stays exact however many frames went before.
fn edge_turn(is_smoothed: bool, frame: u32) -> f32 {
    const GOLDEN: u32 = 0x9E37_79B9;
    const TURN: f32 = 4_294_967_296.0;
    if !is_smoothed {
        return -1.0;
    }
    frame.wrapping_mul(GOLDEN) as f32 / TURN
}

/// The centre of the cascades of the camera, and how many times further than the settings
/// they reach (REQ-RND-006, criterion 5; REQ-RND-072).
fn placement(resources: &PassResources, table: &ObjectTable, config: &CsmConfig) -> (Vec3, f32) {
    let projection = &resources.camera_projection_unjittered;
    let finest = || table.objects().iter().filter(|o| o.is_finest());
    let center = cascade_center(
        resources.camera_position,
        (&resources.camera_view, projection),
        (resources.camera_near, resources.camera_far),
        finest().map(|o| (o.bounds.center, o.bounds.radius)),
    );
    let objects = finest().map(|o| o.bounds);
    let scale = reach_scale(config, (center, projection), resources.camera_far, objects);
    (center, scale)
}

impl std::fmt::Debug for ShadowPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShadowPass").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Criterion 6: eight frames that follow each other turn the reads by eight angles with no
    /// wide gap between them, also after hours.
    #[test]
    fn req_rnd_173_the_turns_of_following_frames_are_spread_evenly() {
        for first in [0, 100_000, 1_000_000, 20_000_000, u32::MAX - 3] {
            let frames = (0..8).map(|next| first.wrapping_add(next));
            let mut turns: Vec<_> = frames.map(|frame| edge_turn(true, frame)).collect();
            assert!(turns.iter().all(|turn| (0.0..=1.0).contains(turn)));
            turns.sort_by(f32::total_cmp);
            turns.push(turns[0] + 1.0);
            let gaps = turns.windows(2).map(|pair| pair[1] - pair[0]);
            let widest = gaps.fold(0.0, f32::max);
            assert!(
                widest < 0.25,
                "from frame {first}: {widest} of a turn, {turns:?}"
            );
        }
    }

    #[test]
    fn req_rnd_173_without_smoothing_over_time_all_reads_lie_the_same() {
        assert!((0..100).all(|frame| edge_turn(false, frame) < 0.0));
    }
}
