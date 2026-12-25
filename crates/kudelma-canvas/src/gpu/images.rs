//! The pipeline for faces' images (ADR-0107): one texture for each image on
//! screen, sent when the image changes and at no other time.

use crate::face::image::{DrawnImage, FaceImage, ImageInstance};
use kudelma_ui::paint::{InstanceBuffer, SHAPE_ATTRIBUTES};
use std::sync::Arc;

/// The image shader's source: the UI layer's paint shaders, which hold the
/// globals, then the image's own stages. Apart from `canvas.wgsl`, as it is
/// the one stage with a texture.
pub(super) fn shader() -> String {
    [kudelma_ui::paint::SHADER, include_str!("../image.wgsl")].concat()
}

/// One image the graphics card holds.
struct Kept {
    key: (u32, usize),
    image: Arc<FaceImage>,
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

/// Draws faces' images, each in one rectangle.
pub(super) struct ImageRenderer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    filter: wgpu::Sampler,
    instances: InstanceBuffer,
    /// The images last prepared, in the order they are drawn.
    kept: Vec<Kept>,
}

impl ImageRenderer {
    /// The pipeline, for a target of `format`, reading the canvas's globals
    /// through `globals`.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, globals: &wgpu::BindGroupLayout) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kudelma-canvas image shaders"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kudelma-canvas image layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kudelma-canvas image pipeline layout"),
            bind_group_layouts: &[globals, &layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kudelma-canvas images"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_image"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<ImageInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &SHAPE_ATTRIBUTES,
                }],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_image"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let filter = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kudelma-canvas image filter"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            filter,
            instances: InstanceBuffer::new(device, "kudelma-canvas images"),
            kept: Vec::new(),
        }
    }

    /// Takes the images to draw. One the card holds already is not sent
    /// again, and one no longer drawn is dropped.
    pub(super) fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, images: &[DrawnImage]) {
        let mut held = std::mem::take(&mut self.kept);
        for drawn in images {
            let found = held.iter().position(|kept| kept.key == drawn.key);
            let kept = match found.map(|index| held.swap_remove(index)) {
                Some(kept) if Arc::ptr_eq(&kept.image, &drawn.image) => kept,
                Some(mut kept) if kept.image.side() == drawn.image.side() => {
                    send(queue, &kept.texture, &drawn.image);
                    kept.image = drawn.image.clone();
                    kept
                }
                _ => self.keep(device, queue, drawn),
            };
            self.kept.push(kept);
        }
        let instances: Vec<ImageInstance> = images.iter().map(|drawn| drawn.instance).collect();
        self.instances.upload(device, queue, &instances);
    }

    /// A new texture with the image in it.
    fn keep(&self, device: &wgpu::Device, queue: &wgpu::Queue, drawn: &DrawnImage) -> Kept {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kudelma-canvas image"),
            size: extent(&drawn.image),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        send(queue, &texture, &drawn.image);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kudelma-canvas image"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.filter),
                },
            ],
        });
        Kept {
            key: drawn.key,
            image: drawn.image.clone(),
            texture,
            group,
        }
    }

    /// Draws the images last prepared. The canvas's globals are bound as
    /// group 0 already, and stay so.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.kept.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.instances.slice());
        for (index, kept) in (0..).zip(&self.kept) {
            pass.set_bind_group(1, &kept.group, &[]);
            pass.draw(0..4, index..index + 1);
        }
    }
}

/// The size of an image's texture.
fn extent(image: &FaceImage) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: image.side(),
        height: image.side(),
        depth_or_array_layers: 1,
    }
}

/// Sends the points of `image` to `texture`, which has its size.
fn send(queue: &wgpu::Queue, texture: &wgpu::Texture, image: &FaceImage) {
    crate::stats::count(crate::stats::Counter::ImageUploads);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        image.values(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(image.side()),
            rows_per_image: Some(image.side()),
        },
        extent(image),
    );
}
