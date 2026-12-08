// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use std::iter;
use std::ops::Range;

use bytemuck::cast_slice;
use pollster::block_on;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    BufferUsages, Color, CommandEncoder, CommandEncoderDescriptor, Device, IndexFormat, LoadOp,
    Operations, RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor,
    StoreOp, SurfaceError, TextureView, TextureViewDescriptor,
};

use crate::arena::Arena;
use crate::camera::Camera;
use crate::mesh::{GpuMesh, MeshData, MeshId, MeshMarker};
use crate::scene::{build_instance_batches, ObjectId, ObjectScene, Transform};

use super::config::{HardwareProfile, RenderConfig, RenderError};
use super::context::GpuContext;
use super::depth::DepthBuffer;
use super::instance::InstanceBuffer;
use super::pipeline::BasicPipeline;
use super::uniforms::CameraUniformBuffer;

pub struct LemmaRenderer {
    gpu: GpuContext,
    depth: DepthBuffer,
    camera_uniforms: CameraUniformBuffer,
    pipeline: BasicPipeline,
    instance_buffer: InstanceBuffer,
    meshes: Arena<GpuMesh, MeshMarker>,

    pub camera: Camera,
    pub scene: ObjectScene,
    pub profile: HardwareProfile,
    pub config: RenderConfig,
}

impl LemmaRenderer {
    pub fn new_blocking<W>(
        window: W,
        width: u32,
        height: u32,
        config: RenderConfig,
    ) -> Result<Self, RenderError>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        block_on(Self::new(window, width, height, config))
    }

    pub async fn new<W>(
        window: W,
        width: u32,
        height: u32,
        config: RenderConfig,
    ) -> Result<Self, RenderError>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        let gpu = GpuContext::new(window, width, height, &config).await?;
        let depth = DepthBuffer::new(&gpu.device, width, height);

        let w = width.max(1) as f32;
        let h = height.max(1) as f32;
        let camera = Camera::new(w / h);

        let camera_uniforms = CameraUniformBuffer::new(&gpu.device, &camera);
        let pipeline = BasicPipeline::new(
            &gpu.device,
            gpu.surface_config.format,
            &camera_uniforms.bind_group_layout,
        );
        let instance_buffer = InstanceBuffer::new(&gpu.device, 256);
        let profile = gpu.profile.clone();

        Ok(Self {
            gpu,
            depth,
            camera_uniforms,
            pipeline,
            instance_buffer,
            meshes: Arena::new(),
            camera,
            scene: ObjectScene::new(),
            profile,
            config,
        })
    }

    pub fn create_mesh(&mut self, data: &MeshData) -> MeshId {
        assert!(
            data.is_valid(),
            "Attempted to create mesh from invalid MeshData"
        );
        let gpu_mesh = upload_mesh(&self.gpu.device, data);
        self.meshes.insert(gpu_mesh)
    }

    pub fn try_create_mesh(&mut self, data: &MeshData) -> Result<MeshId, RenderError> {
        if !data.is_valid() {
            return Err(RenderError::InvalidMesh);
        }
        let gpu_mesh = upload_mesh(&self.gpu.device, data);
        Ok(self.meshes.insert(gpu_mesh))
    }

    pub fn spawn_object(&mut self, mesh: Option<MeshId>, transform: Transform) -> ObjectId {
        self.scene.spawn(mesh, transform)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.gpu.resize(width, height);
        self.depth.resize(&self.gpu.device, width, height);
        self.camera.set_aspect(width as f32 / height as f32);
    }

    pub fn render(&mut self) -> Result<(), RenderError> {
        self.scene.update_world_transforms();
        self.camera_uniforms.update(&self.gpu.queue, &self.camera);

        let draw_items = self.scene.collect_visible_draw_items();
        let (instances, batches) = build_instance_batches(&draw_items);
        self.instance_buffer
            .upload(&self.gpu.device, &self.gpu.queue, &instances);

        let output = match self.gpu.surface.get_current_texture() {
            Ok(tex) => tex,
            Err(SurfaceError::Lost | SurfaceError::Outdated) => {
                self.gpu.reconfigure();
                return Ok(());
            }
            Err(SurfaceError::Timeout) => return Ok(()),
            Err(e) => return Err(RenderError::Surface(e)),
        };

        let view = output
            .texture
            .create_view(&TextureViewDescriptor::default());

        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("lemma_render_encoder"),
            });

        encode_scene_pass(
            &mut encoder,
            &view,
            &self.depth.view,
            self.config.clear_color,
            &self.pipeline,
            &self.camera_uniforms,
            &self.instance_buffer,
            &self.meshes,
            &batches,
        );

        self.gpu.queue.submit(iter::once(encoder.finish()));
        output.present();

        Ok(())
    }
}

pub(crate) fn upload_mesh(device: &Device, data: &MeshData) -> GpuMesh {
    let vertex_buffer = device.create_buffer_init(&BufferInitDescriptor {
        label: Some("mesh_vertex_buffer"),
        contents: cast_slice(&data.vertices),
        usage: BufferUsages::VERTEX,
    });
    let index_buffer = device.create_buffer_init(&BufferInitDescriptor {
        label: Some("mesh_index_buffer"),
        contents: cast_slice(&data.indices),
        usage: BufferUsages::INDEX,
    });
    GpuMesh {
        vertex_buffer,
        index_buffer,
        index_count: data.indices.len() as u32,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn encode_scene_pass(
    encoder: &mut CommandEncoder,
    color_view: &TextureView,
    depth_view: &TextureView,
    clear_color: [f64; 4],
    pipeline: &BasicPipeline,
    camera_uniforms: &CameraUniformBuffer,
    instance_buffer: &InstanceBuffer,
    meshes: &Arena<GpuMesh, MeshMarker>,
    batches: &[(MeshId, Range<u32>)],
) {
    let [r, g, b, a] = clear_color;
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("main_render_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: color_view,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(Color { r, g, b, a }),
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: depth_view,
            depth_ops: Some(Operations {
                load: LoadOp::Clear(1.0),
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        occlusion_query_set: None,
        timestamp_writes: None,
    });

    pass.set_pipeline(&pipeline.inner);
    pass.set_bind_group(0, &camera_uniforms.bind_group, &[]);
    pass.set_vertex_buffer(1, instance_buffer.slice());

    for (mesh_id, instance_range) in batches {
        if let Some(gpu_mesh) = meshes.get(*mesh_id) {
            pass.set_vertex_buffer(0, gpu_mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(gpu_mesh.index_buffer.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..gpu_mesh.index_count, 0, instance_range.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use wgpu::{
        ErrorFilter, Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
    };

    use crate::low::context::create_headless_device;

    use super::*;

    #[test]
    fn offscreen_scene_render_executes_without_validation_errors() {
        let Some((device, queue)) = create_headless_device() else {
            return;
        };

        device.push_error_scope(ErrorFilter::Validation);

        let color_format = TextureFormat::Rgba8UnormSrgb;
        let camera = Camera::new(1.0);
        let camera_uniforms = CameraUniformBuffer::new(&device, &camera);
        let pipeline =
            BasicPipeline::new(&device, color_format, &camera_uniforms.bind_group_layout);
        let depth = DepthBuffer::new(&device, 64, 64);
        let mut instance_buffer = InstanceBuffer::new(&device, 4);

        let mut meshes = Arena::new();
        let cube_id = meshes.insert(upload_mesh(&device, &MeshData::cube(1.0)));

        let mut scene = ObjectScene::new();
        scene.spawn(Some(cube_id), Transform::from_position(Vec3::ZERO));
        scene.spawn(
            Some(cube_id),
            Transform::from_position(Vec3::new(2.0, 0.0, 0.0)),
        );
        scene.update_world_transforms();

        let draw_items = scene.collect_visible_draw_items();
        let (instances, batches) = build_instance_batches(&draw_items);
        instance_buffer.upload(&device, &queue, &instances);

        let color_tex = device.create_texture(&TextureDescriptor {
            label: Some("offscreen_test_color"),
            size: Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: color_format,
            usage: TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let color_view = color_tex.create_view(&TextureViewDescriptor::default());

        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
        encode_scene_pass(
            &mut encoder,
            &color_view,
            &depth.view,
            [0.0, 0.0, 0.0, 1.0],
            &pipeline,
            &camera_uniforms,
            &instance_buffer,
            &meshes,
            &batches,
        );
        queue.submit(iter::once(encoder.finish()));

        let err = block_on(device.pop_error_scope());
        assert!(err.is_none(), "Offscreen render validation failed: {err:?}");
    }
}
