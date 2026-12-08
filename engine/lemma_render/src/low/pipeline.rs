// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use wgpu::{
    BindGroupLayout, BlendState, ColorTargetState, ColorWrites, CompareFunction, DepthBiasState,
    DepthStencilState, Device, Face, FragmentState, FrontFace, MultisampleState,
    PipelineCompilationOptions, PipelineLayoutDescriptor, PolygonMode, PrimitiveState,
    PrimitiveTopology, RenderPipeline, RenderPipelineDescriptor, ShaderModuleDescriptor,
    ShaderSource, StencilState, TextureFormat, VertexState,
};

use crate::mesh::Vertex;
use crate::scene::InstanceRaw;

use super::depth::DEPTH_FORMAT;

pub(crate) struct BasicPipeline {
    pub inner: RenderPipeline,
}

impl BasicPipeline {
    pub fn new(
        device: &Device,
        color_format: TextureFormat,
        camera_bind_group_layout: &BindGroupLayout,
    ) -> Self {
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("basic_shader"),
            source: ShaderSource::Wgsl(include_str!("../shaders/basic.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("basic_pipeline_layout"),
            bind_group_layouts: &[camera_bind_group_layout],
            push_constant_ranges: &[],
        });

        let inner = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("basic_render_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::LAYOUT, InstanceRaw::LAYOUT],
                compilation_options: PipelineCompilationOptions::default(),
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: color_format,
                    blend: Some(BlendState::REPLACE),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: PipelineCompilationOptions::default(),
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: FrontFace::Ccw,
                cull_mode: Some(Face::Back),
                polygon_mode: PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: CompareFunction::Less,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Self { inner }
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;
    use wgpu::ErrorFilter;

    use crate::camera::Camera;
    use crate::low::context::create_headless_device;
    use crate::low::uniforms::CameraUniformBuffer;

    use super::*;

    #[test]
    fn basic_wgsl_shader_and_pipeline_pass_wgpu_validation() {
        let Some((device, _queue)) = create_headless_device() else {
            return;
        };

        device.push_error_scope(ErrorFilter::Validation);
        let cam_uniforms = CameraUniformBuffer::new(&device, &Camera::new(1.0));
        let _pipeline = BasicPipeline::new(
            &device,
            TextureFormat::Rgba8UnormSrgb,
            &cam_uniforms.bind_group_layout,
        );
        let err = block_on(device.pop_error_scope());
        assert!(err.is_none(), "Pipeline validation failed: {err:?}");
    }
}
