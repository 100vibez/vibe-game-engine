//! REQ-EDITOR-289: compare display values before rounding either picture to bytes.
use super::*;
use crate::support::viewport::{gpu, SIZE};
use vibe_engine::assets::AssetRoot;
use vibe_engine::render::{SceneRenderer, TextureSettings};
use vibe_renderer::RenderContext;

struct Picture {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target: wgpu::Texture,
    renderer: SceneRenderer,
}

impl Picture {
    fn new(dir: &TempDir, shell: &EditorShell, scale: u32) -> Self {
        let handles = gpu();
        let (device, queue) = (handles.2.clone(), handles.3.clone());
        let format = wgpu::TextureFormat::Rgba16Float;
        let [width, height] = SIZE.map(|pixels| pixels * scale);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Unrounded display picture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let context = RenderContext::on_device(handles, format, (width, height));
        let mut renderer = SceneRenderer::new(
            context,
            shell.session.viewport_render().0,
            &TextureSettings::default(),
            AssetRoot::new(dir.path()),
        )
        .expect("renderer");
        renderer
            .show(shell.session.active_document().expect("scene"))
            .expect("daylight");
        Self {
            device,
            queue,
            target,
            renderer,
        }
    }

    fn draw(&mut self, shell: &EditorShell) -> Vec<Vec3> {
        let camera = &shell.session.camera;
        self.renderer
            .look_from(camera.position(), camera.rotation(), camera.lens());
        let view = self.target.create_view(&Default::default());
        for _ in 0..2000 {
            self.renderer.draw(&view, 1. / 60.).expect("draw");
            if self.renderer.is_settled() {
                return self.read();
            }
        }
        panic!("picture did not settle")
    }

    fn read(&self) -> Vec<Vec3> {
        let (width, height) = (self.target.width(), self.target.height());
        let row = width * 8;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ground before rounding"),
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            self.target.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("readback");
        let bytes = buffer.slice(..).get_mapped_range().expect("mapped");
        bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|p| {
                Vec3::from_array([0, 2, 4].map(|i| level(u16::from_le_bytes([p[i], p[i + 1]]))))
            })
            .collect()
    }
}

fn level(bits: u16) -> f32 {
    let exponent = i32::from(bits >> 10 & 31);
    assert!(exponent < 31);
    let fraction = f32::from(bits & 1023) / 1024.;
    let value = if exponent == 0 {
        fraction * 2.0_f32.powi(-14)
    } else {
        (1. + fraction) * 2.0_f32.powi(exponent - 15)
    };
    if bits >> 15 == 0 {
        value * 255.
    } else {
        -value * 255.
    }
}

fn turn(detail: &mut Picture, plain: &mut Picture, shell: &mut EditorShell, name: &str) -> f32 {
    let mut previous: Option<Vec<Vec3>> = None;
    let tenth = shell.session.camera.fov / detail.target.height() as f32 / 10.;
    let mut worst = 0_f32;
    for step in 0..5 {
        let residual: Vec<_> = detail
            .draw(shell)
            .into_iter()
            .zip(plain.draw(shell))
            .map(|(d, p)| d - p)
            .collect();
        assert!(
            residual.iter().any(|d| d.abs().max_element() > 0.1),
            "missing detail"
        );
        if let Some(last) = previous {
            let (index, change) = residual
                .iter()
                .zip(last)
                .map(|(new, old)| (*new - old).abs().element_sum())
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .expect("pixels");
            let width = detail.target.width() as usize;
            eprintln!(
                "{name} turn {step}: {change} at {},{}",
                index % width,
                index / width
            );
            worst = worst.max(change);
        }
        previous = Some(residual);
        shell.session.camera.look(1., 0., tenth);
    }
    worst
}

#[test]
fn req_editor_289_ground_detail_stays_still_in_tenth_pixel_turns() {
    let dir = TempDir::new().expect("dir");
    let mut worst = 0_f32;
    for scale in [1, 2] {
        let mut detail = Picture::new(&dir, &detailed(&dir, View::Start), scale);
        let mut plain = Picture::new(
            &dir,
            &daylight(&dir, Some(FLOOR_ALBEDO), View::Start),
            scale,
        );
        for grazing in [false, true] {
            let mut shell = detailed(&dir, View::Start);
            if grazing {
                shell.session.camera.pitch = 1.0_f32.to_radians();
            }
            let name = format!("{scale}x grazing={grazing}");
            worst = worst.max(turn(&mut detail, &mut plain, &mut shell, &name));
        }
    }
    assert!(worst <= 3., "worst turn {worst}");
}
