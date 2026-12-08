// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use wgpu::{
    Device, Extent3d, Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
    TextureView, TextureViewDescriptor,
};

pub(crate) const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

pub(crate) struct DepthBuffer {
    _texture: Texture,
    pub view: TextureView,

    #[allow(dead_code)]
    pub width: u32,

    #[allow(dead_code)]
    pub height: u32,
}

impl DepthBuffer {
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        let w = width.max(1);
        let h = height.max(1);

        let texture = device.create_texture(&TextureDescriptor {
            label: Some("lemma_depth_texture"),
            size: Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());

        Self {
            _texture: texture,
            view,
            width: w,
            height: h,
        }
    }

    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        *self = Self::new(device, width, height);
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;
    use wgpu::ErrorFilter;

    use crate::low::context::create_headless_device;

    use super::*;

    #[test]
    fn depth_buffer_clamps_zero_dimensions_and_resizes() {
        let Some((device, _queue)) = create_headless_device() else {
            return;
        };

        device.push_error_scope(ErrorFilter::Validation);
        let mut depth = DepthBuffer::new(&device, 0, 0);
        assert_eq!(depth.width, 1);
        assert_eq!(depth.height, 1);

        depth.resize(&device, 640, 360);
        assert_eq!(depth.width, 640);
        assert_eq!(depth.height, 360);

        let err = block_on(device.pop_error_scope());
        assert!(err.is_none(), "DepthBuffer validation error: {err:?}");
    }
}
