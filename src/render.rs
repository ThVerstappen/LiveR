use std::time::{Duration, Instant};

use egui_wgpu::WgpuSetupExisting;
use wgpu as gpu;

use crate::media::{Frame, Matrix};
use crate::{AppResult, Player, Source};

const SCENE: &str = include_str!("../assets/scene.wgsl");
const VIDEO: &str = include_str!("../assets/video.wgsl");

/// Renders LiveR's built-in scene or decoded media to a window surface.
pub struct Renderer<'window> {
    pub(crate) surface: gpu::Surface<'window>,
    config: gpu::SurfaceConfiguration,
    canvas: Canvas,
    clock: AnimationClock,
}

pub async fn graphics(
    instance: &gpu::Instance,
    compatible_surface: Option<&gpu::Surface<'_>>,
) -> AppResult<WgpuSetupExisting> {
    let adapter = instance
        .request_adapter(&gpu::RequestAdapterOptions {
            compatible_surface,
            ..Default::default()
        })
        .await?;
    let (device, queue) = adapter
        .request_device(&gpu::DeviceDescriptor {
            memory_hints: gpu::MemoryHints::MemoryUsage,
            ..Default::default()
        })
        .await?;
    Ok(WgpuSetupExisting {
        instance: instance.clone(),
        adapter,
        device,
        queue,
    })
}

impl<'window> Renderer<'window> {
    pub async fn new(instance: &gpu::Instance, surface: gpu::Surface<'window>) -> AppResult<Self> {
        let gpu = graphics(instance, Some(&surface)).await?;
        Self::shared(surface, &gpu)
    }

    pub(crate) fn shared(
        surface: gpu::Surface<'window>,
        gpu: &WgpuSetupExisting,
    ) -> AppResult<Self> {
        let config = surface
            .get_default_config(&gpu.adapter, 0, 0)
            .ok_or("the graphics adapter does not support the window surface")?;
        Ok(Self {
            surface,
            canvas: Canvas::new(gpu.device.clone(), gpu.queue.clone(), config.format),
            config,
            clock: AnimationClock::new(Instant::now()),
        })
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.clock.set_paused(paused, Instant::now());
    }

    pub(crate) fn freeze(&mut self) -> Duration {
        self.set_paused(true);
        self.clock.elapsed_before_resume
    }

    pub(crate) fn restore(&mut self, elapsed: Duration, paused: bool) {
        self.clock = AnimationClock {
            elapsed_before_resume: elapsed,
            resumed_at: (!paused).then(Instant::now),
        };
    }

    /// Returns true only when a new frame was submitted for presentation.
    pub fn render(&mut self, size: [u32; 2]) -> AppResult<bool> {
        let time = self.clock.elapsed(Instant::now()).as_secs_f32();
        self.render_frame(size, &Frame::Scene(time))
    }

    pub(crate) fn render_frame(&mut self, size: [u32; 2], input: &Frame<'_>) -> AppResult<bool> {
        if self.clock.resumed_at.is_none() || size.contains(&0) {
            return Ok(false);
        }
        if size != [self.config.width, self.config.height] {
            [self.config.width, self.config.height] = size;
            self.surface.configure(&self.canvas.device, &self.config);
        }
        use gpu::CurrentSurfaceTexture as Output;
        let frame = match self.surface.get_current_texture() {
            Output::Success(frame) | Output::Suboptimal(frame) => frame,
            Output::Outdated => {
                self.surface.configure(&self.canvas.device, &self.config);
                return Ok(false);
            }
            Output::Timeout | Output::Occluded => return Ok(false),
            Output::Lost => return Err("display surface was lost".into()),
            Output::Validation => return Err("display surface validation failed".into()),
        };
        self.canvas.draw(&frame.texture, input);
        frame.present();
        Ok(true)
    }
}

/// Offscreen media uses the same sizing, shader and color conversion as the wallpaper.
pub struct PreviewRenderer(Canvas);

impl PreviewRenderer {
    pub fn new(gpu: &WgpuSetupExisting) -> Self {
        Self(Canvas::new(
            gpu.device.clone(),
            gpu.queue.clone(),
            gpu::TextureFormat::Rgba8Unorm,
        ))
    }

    fn target(&self, size: [u32; 2]) -> gpu::Texture {
        texture(
            &self.0.device,
            size,
            gpu::TextureFormat::Rgba8Unorm,
            gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING,
        )
    }

    pub fn thumbnail(&mut self, source: &Source) -> AppResult<(gpu::Texture, Option<[u32; 2]>)> {
        source.with_still(|frame| {
            let size = match frame {
                Frame::Scene(_) => None,
                Frame::Rgba { size, .. } | Frame::Nv12 { size, .. } => Some(size),
            };
            let target = self.target([480, 270]);
            self.0.draw(&target, &frame);
            (target, size)
        })
    }

    pub fn live_frame(
        &mut self,
        player: &mut Player,
        target: &mut Option<gpu::Texture>,
    ) -> AppResult<bool> {
        let Some(frame) = player.frame(Instant::now())? else {
            return Ok(false);
        };
        self.0.draw(
            target.get_or_insert_with(|| self.target([960, 540])),
            &frame,
        );
        player.submitted(true, Instant::now());
        Ok(true)
    }
}

fn texture(
    device: &gpu::Device,
    [width, height]: [u32; 2],
    format: gpu::TextureFormat,
    usage: gpu::TextureUsages,
) -> gpu::Texture {
    device.create_texture(&gpu::TextureDescriptor {
        label: None,
        size: gpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn pipeline(
    device: &gpu::Device,
    format: gpu::TextureFormat,
    label: &str,
    source: &str,
) -> gpu::RenderPipeline {
    let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
        label: Some(label),
        source: gpu::ShaderSource::Wgsl(source.into()),
    });
    device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: None,
        vertex: gpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(gpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

// Coefficients for R from Cr, G from Cb/Cr, B from Cb, then luma scale and offset.
fn conversion(matrix: Matrix, full_range: bool) -> [f32; 6] {
    let (kr, kb) = match matrix {
        Matrix::Bt601 => (0.299, 0.114),
        Matrix::Bt709 => (0.2126, 0.0722),
        Matrix::Bt2020 => (0.2627, 0.0593),
    };
    let kg = 1.0 - kr - kb;
    let (y_scale, offset, c_scale) = if full_range {
        (1.0, 0.0, 1.0)
    } else {
        (255.0 / 219.0, 16.0 / 255.0, 255.0 / 224.0)
    };
    let rv = 2.0 * (1.0 - kr) * c_scale;
    let bu = 2.0 * (1.0 - kb) * c_scale;
    [rv, -kb * bu / kg, -kr * rv / kg, bu, y_scale, offset]
}

struct Planes {
    image: gpu::Texture,
    chroma: Option<gpu::Texture>,
    binding: gpu::BindGroup,
}

impl Planes {
    fn new(canvas: &Canvas, size: [u32; 2], nv12: bool) -> Self {
        let device = &canvas.device;
        let usage = gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST;
        let format = if nv12 {
            gpu::TextureFormat::R8Unorm
        } else {
            gpu::TextureFormat::Rgba8UnormSrgb
        };
        let image = texture(device, size, format, usage);
        let chroma = nv12.then(|| {
            texture(
                device,
                size.map(|n| n.div_ceil(2)),
                gpu::TextureFormat::Rg8Unorm,
                usage,
            )
        });
        let view = image.create_view(&Default::default());
        let uv = chroma
            .as_ref()
            .map(|plane| plane.create_view(&Default::default()));
        let sampler = device.create_sampler(&gpu::SamplerDescriptor {
            min_filter: gpu::FilterMode::Linear,
            mag_filter: gpu::FilterMode::Linear,
            ..Default::default()
        });
        let binding = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("LiveR media"),
            layout: &canvas.video.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry {
                    binding: 0,
                    resource: canvas.uniform.as_entire_binding(),
                },
                gpu::BindGroupEntry {
                    binding: 1,
                    resource: gpu::BindingResource::Sampler(&sampler),
                },
                gpu::BindGroupEntry {
                    binding: 2,
                    resource: gpu::BindingResource::TextureView(&view),
                },
                gpu::BindGroupEntry {
                    binding: 3,
                    resource: gpu::BindingResource::TextureView(uv.as_ref().unwrap_or(&view)),
                },
            ],
        });
        Self {
            image,
            chroma,
            binding,
        }
    }
}

struct Canvas {
    device: gpu::Device,
    queue: gpu::Queue,
    scene: gpu::RenderPipeline,
    video: gpu::RenderPipeline,
    uniform: gpu::Buffer,
    time_binding: gpu::BindGroup,
    planes: Option<Planes>,
}

impl Canvas {
    fn new(device: gpu::Device, queue: gpu::Queue, format: gpu::TextureFormat) -> Self {
        let scene = pipeline(&device, format, "LiveR scene", SCENE);
        let video = pipeline(&device, format, "LiveR media", VIDEO);
        let uniform = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("LiveR frame parameters"),
            size: size_of::<[f32; 16]>() as u64,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let time_binding = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("Scene time"),
            layout: &scene.get_bind_group_layout(0),
            entries: &[gpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            device,
            queue,
            scene,
            video,
            uniform,
            time_binding,
            planes: None,
        }
    }

    fn prepare(
        &mut self,
        target: &gpu::Texture,
        input: &Frame<'_>,
    ) -> (&gpu::RenderPipeline, &gpu::BindGroup) {
        let mut params = [0.0; 16];
        let (size, pixels, uv, strides, pixel_aspect) = match *input {
            Frame::Scene(time) => {
                self.planes = None;
                self.queue
                    .write_buffer(&self.uniform, 0, &time.to_ne_bytes());
                return (&self.scene, &self.time_binding);
            }
            Frame::Rgba { size, data } => (size, data, None, [size[0] * 4, 0], [1, 1]),
            Frame::Nv12 {
                size,
                y,
                uv,
                strides,
                matrix,
                full_range,
                pixel_aspect,
                chroma_cosited,
            } => {
                params[4..10].copy_from_slice(&conversion(matrix, full_range));
                // Each chroma texel covers two luma samples, including a padded odd edge.
                for axis in 0..2 {
                    let extent = (2 * size[axis].div_ceil(2)) as f32;
                    params[12 + axis] = size[axis] as f32 / extent;
                    params[14 + axis] = 0.5 * f32::from(chroma_cosited[axis]) / extent;
                }
                (size, y, Some(uv), strides, pixel_aspect)
            }
        };
        let dst = [target.width(), target.height()];
        let crop = crate::policy::crop_with_pixel_aspect(size, dst, pixel_aspect)
            .expect("validated nonempty frame and display dimensions");
        params[..4].copy_from_slice(&crop);
        params[10] = f32::from(target.format().is_srgb());
        params[11] = f32::from(uv.is_some());
        self.queue.write_buffer(
            &self.uniform,
            0,
            params.map(f32::to_ne_bytes).as_flattened(),
        );
        if self.planes.as_ref().is_none_or(|planes| {
            [planes.image.width(), planes.image.height()] != size
                || planes.chroma.is_some() != uv.is_some()
        }) {
            self.planes = Some(Planes::new(self, size, uv.is_some()));
        }
        let planes = self.planes.as_ref().unwrap();
        let upload = |plane: &gpu::Texture, data: &[u8], stride| {
            self.queue.write_texture(
                plane.as_image_copy(),
                data,
                gpu::TexelCopyBufferLayout {
                    bytes_per_row: Some(stride),
                    ..Default::default()
                },
                plane.size(),
            );
        };
        upload(&planes.image, pixels, strides[0]);
        if let (Some(plane), Some(data)) = (&planes.chroma, uv) {
            upload(plane, data, strides[1]);
        }
        (&self.video, &planes.binding)
    }

    fn draw(&mut self, target: &gpu::Texture, input: &Frame<'_>) {
        let view = target.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let (pipeline, binding) = self.prepare(target, input);
        {
            let mut pass = encoder.begin_render_pass(&gpu::RenderPassDescriptor {
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations {
                        load: gpu::LoadOp::Clear(gpu::Color::BLACK),
                        store: gpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, binding, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}

struct AnimationClock {
    elapsed_before_resume: Duration,
    resumed_at: Option<Instant>,
}

impl AnimationClock {
    fn new(now: Instant) -> Self {
        Self {
            elapsed_before_resume: Duration::ZERO,
            resumed_at: Some(now),
        }
    }

    fn elapsed(&self, now: Instant) -> Duration {
        self.elapsed_before_resume + self.resumed_at.map_or(Duration::ZERO, |start| now - start)
    }

    fn set_paused(&mut self, paused: bool, now: Instant) {
        match (paused, self.resumed_at) {
            (true, Some(start)) => {
                self.elapsed_before_resume += now - start;
                self.resumed_at = None;
            }
            (false, None) => self.resumed_at = Some(now),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_shaders_validate() {
        use gpu::naga::{front::wgsl, valid};
        for source in [SCENE, VIDEO] {
            let module = wgsl::parse_str(source).unwrap();
            valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
                .validate(&module)
                .unwrap();
        }
    }

    #[test]
    fn nv12_matrix_and_range_match_sdr_reference_colors() {
        // Y'CbCr = (100, 150, 170), away from clipping on all three matrices.
        for (matrix, full_range, rgb) in [
            (Matrix::Bt601, false, [165, 55, 142]),
            (Matrix::Bt709, false, [173, 71, 144]),
            (Matrix::Bt2020, false, [168, 66, 145]),
            (Matrix::Bt601, true, [159, 62, 139]),
            (Matrix::Bt709, true, [166, 76, 141]),
            (Matrix::Bt2020, true, [162, 72, 141]),
        ] {
            let [rv, gu, gv, bu, scale, offset] = conversion(matrix, full_range);
            let y = (100.0 - 255.0 * offset) * scale;
            let actual = [y + rv * 42.0, y + gu * 22.0 + gv * 42.0, y + bu * 22.0];
            assert_eq!(actual.map(|c| c.round() as u8), rgb, "{matrix:?}");
        }
    }

    #[test]
    #[ignore = "requires a wgpu adapter for offscreen pixel readback"]
    fn media_pixels_preserve_color_crop_and_orientation() {
        use crate::desktop::block_on;
        use gpu::TextureFormat::{Rgba8Unorm, Rgba8UnormSrgb};

        let instance =
            gpu::Instance::new(gpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
        let info = adapter.get_info();
        eprintln!("{} ({:?})", info.name, info.backend);
        let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
        for format in [Rgba8Unorm, Rgba8UnormSrgb] {
            let mut canvas = Canvas::new(device.clone(), queue.clone(), format);
            let target = texture(
                &device,
                [2, 4],
                format,
                gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC,
            );
            let buffer = device.create_buffer(&gpu::BufferDescriptor {
                label: None,
                size: 4 * 256,
                usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut pixels = |input: Frame<'_>| -> [[u8; 8]; 4] {
                canvas.draw(&target, &input);
                let mut encoder = device.create_command_encoder(&Default::default());
                encoder.copy_texture_to_buffer(
                    target.as_image_copy(),
                    gpu::TexelCopyBufferInfo {
                        buffer: &buffer,
                        layout: gpu::TexelCopyBufferLayout {
                            bytes_per_row: Some(256),
                            ..Default::default()
                        },
                    },
                    target.size(),
                );
                encoder.map_buffer_on_submit(&buffer, gpu::MapMode::Read, .., |result| {
                    result.unwrap()
                });
                queue.submit([encoder.finish()]);
                device.poll(gpu::PollType::wait_indefinitely()).unwrap();
                let bytes = buffer.slice(..).get_mapped_range();
                let rows = std::array::from_fn(|i| bytes[i * 256..][..8].try_into().unwrap());
                drop(bytes);
                buffer.unmap();
                rows
            };
            let mut rgba = [[0; 4]; 16];
            rgba[1] = [128, 64, 32, 255];
            rgba[2] = [255, 0, 255, 0];
            rgba[14] = [0, 255, 0, 255];
            let rows = pixels(Frame::Rgba {
                size: [4, 4],
                data: rgba.as_flattened(),
            });
            assert_eq!(rows[0], [128, 64, 32, 255, 0, 0, 0, 255]);
            assert_eq!(rows[3], [0, 0, 0, 255, 0, 255, 0, 255]);

            let rows = pixels(Frame::Rgba {
                size: [1, 2],
                data: &[255, 255, 255, 255, 255, 0, 255, 0],
            });
            // A transparent palette entry must not tint or darken a scaled white edge.
            assert_eq!(rows[1][..4], [225, 225, 225, 255]);
            assert_eq!(rows[2][..4], [137, 137, 137, 255]);

            let gray = pixels(Frame::Nv12 {
                size: [1, 1],
                y: &[126],
                uv: &[128, 128],
                strides: [1, 2],
                matrix: Matrix::Bt709,
                full_range: false,
                pixel_aspect: [1, 1],
                chroma_cosited: [false; 2],
            });
            assert_eq!(gray[0][..4], [128, 128, 128, 255]);

            for (matrix, full_range, red, u, v) in [
                (Matrix::Bt601, false, 81, 90, 240),
                (Matrix::Bt709, false, 63, 102, 240),
                (Matrix::Bt2020, false, 74, 97, 240),
                (Matrix::Bt601, true, 76, 85, 255),
                (Matrix::Bt709, true, 54, 99, 255),
                (Matrix::Bt2020, true, 67, 92, 255),
            ] {
                let (black, white) = if full_range { (0, 255) } else { (16, 235) };
                let rows = pixels(Frame::Nv12 {
                    size: [2, 4],
                    y: &[
                        black, white, 0, 0, black, white, 0, 0, red, red, 0, 0, red, red,
                    ],
                    uv: &[128, 128, 0, 0, 0, 0, u, v],
                    strides: [4, 6],
                    matrix,
                    full_range,
                    pixel_aspect: [1, 1],
                    chroma_cosited: [false; 2],
                });
                assert_eq!(rows[0], [0, 0, 0, 255, 255, 255, 255, 255]);
                let [r, g, b, a, ..] = rows[3];
                assert!(
                    r >= 253 && g <= 2 && b <= 2 && a == 255,
                    "{format:?} {matrix:?} {rows:?}"
                );
            }
            // Four narrow pixels fill the two-pixel target without cutting off either edge.
            let rows = pixels(Frame::Nv12 {
                size: [4, 4],
                y: [[0, 64, 128, 192]; 4].as_flattened(),
                uv: &[128; 8],
                strides: [4, 4],
                matrix: Matrix::Bt709,
                full_range: true,
                pixel_aspect: [1, 2],
                chroma_cosited: [false; 2],
            });
            assert_eq!(rows[0], [32, 32, 32, 255, 160, 160, 160, 255]);

            // Odd luma dimensions, Cb rising horizontally and Cr rising vertically.
            for (chroma_cosited, red, blue) in [
                ([false, false], 70, 138),
                ([true, false], 70, 168),
                ([false, true], 95, 138),
                ([true, true], 95, 168),
            ] {
                let rows = pixels(Frame::Nv12 {
                    size: [3, 3],
                    y: &[64; 9],
                    uv: &[128, 128, 192, 128, 128, 192, 192, 192],
                    strides: [3, 4],
                    matrix: Matrix::Bt709,
                    full_range: true,
                    pixel_aspect: [1, 2],
                    chroma_cosited,
                });
                let [_, _, _, _, r, _, b, _] = rows[1];
                assert!(
                    r.abs_diff(red) <= 1 && b.abs_diff(blue) <= 1,
                    "{chroma_cosited:?}: {rows:?}"
                );
            }
            assert_ne!(pixels(Frame::Scene(0.0)), pixels(Frame::Scene(1.0)));
        }
    }

    #[test]
    fn scene_time_excludes_paused_duration() {
        let start = Instant::now();
        let later = |seconds| start + Duration::from_secs(seconds);
        let mut clock = AnimationClock::new(start);
        clock.set_paused(false, later(1));
        clock.set_paused(true, later(2));
        clock.set_paused(true, later(7));
        assert_eq!(clock.elapsed(later(12)), Duration::from_secs(2));
        clock.set_paused(false, later(12));
        assert_eq!(clock.elapsed(later(12)), Duration::from_secs(2));
        assert_eq!(clock.elapsed(later(13)), Duration::from_secs(3));
    }
}
