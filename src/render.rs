use std::error::Error;
use std::time::{Duration, Instant};

use wgpu as gpu;

/// Renders LiveR's built-in scene to a configured window surface.
pub struct Renderer<'window> {
    surface: gpu::Surface<'window>,
    device: gpu::Device,
    queue: gpu::Queue,
    config: gpu::SurfaceConfiguration,
    pipeline: gpu::RenderPipeline,
    time_buffer: gpu::Buffer,
    time_binding: gpu::BindGroup,
    clock: AnimationClock,
}

impl<'window> Renderer<'window> {
    pub async fn new(
        instance: &gpu::Instance,
        surface: gpu::Surface<'window>,
    ) -> Result<Self, Box<dyn Error>> {
        let adapter = instance
            .request_adapter(&gpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&gpu::DeviceDescriptor::default())
            .await?;
        let config = surface
            .get_default_config(&adapter, 0, 0)
            .ok_or("the graphics adapter does not support the window surface")?;
        let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("LiveR scene"),
            source: gpu::ShaderSource::Wgsl(include_str!("../assets/scene.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("LiveR scene"),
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
                targets: &[Some(config.format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let time_buffer = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("Scene time"),
            size: size_of::<f32>() as u64,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let time_binding = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("Scene time"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[gpu::BindGroupEntry {
                binding: 0,
                resource: time_buffer.as_entire_binding(),
            }],
        });

        Ok(Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            time_buffer,
            time_binding,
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
    pub fn render(&mut self, size: [u32; 2]) -> Result<bool, gpu::SurfaceError> {
        if self.clock.resumed_at.is_none() || size.contains(&0) {
            return Ok(false);
        }
        if size != [self.config.width, self.config.height] {
            [self.config.width, self.config.height] = size;
            self.surface.configure(&self.device, &self.config);
        }
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(gpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            Err(gpu::SurfaceError::Timeout) => return Ok(false),
            Err(error) => return Err(error),
        };
        let time = self.clock.elapsed(Instant::now()).as_secs_f32();
        self.queue
            .write_buffer(&self.time_buffer, 0, &time.to_ne_bytes());
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.time_binding, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        frame.present();
        Ok(true)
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
