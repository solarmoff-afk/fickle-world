// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

#[cfg(test)]
use pollster::block_on;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use wgpu::{
    Backends, Device, DeviceDescriptor, Features, Instance, InstanceDescriptor, MemoryHints,
    PowerPreference, Queue, RequestAdapterOptions, Surface, SurfaceConfiguration, TextureUsages,
};

use super::config::{
    resolve_quality_tier, select_present_mode, select_surface_format, HardwareProfile,
    RenderConfig, RenderError,
};

pub(crate) struct GpuContext {
    pub surface: Surface<'static>,
    pub device: Device,
    pub queue: Queue,
    pub surface_config: SurfaceConfiguration,
    pub profile: HardwareProfile,
}

impl GpuContext {
    pub async fn new<W>(
        window: W,
        width: u32,
        height: u32,
        config: &RenderConfig,
    ) -> Result<Self, RenderError>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::all(),
            ..Default::default()
        });

        let surface = instance
            .create_surface(window)
            .map_err(RenderError::SurfaceCreation)?;

        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or(RenderError::NoAdapter)?;

        let info = adapter.get_info();
        let profile = HardwareProfile {
            adapter_name: info.name,
            backend: info.backend,
            device_type: info.device_type,
            active_tier: resolve_quality_tier(config.quality, info.device_type),
        };

        let (device, queue) = adapter
            .request_device(
                &DeviceDescriptor {
                    label: Some("lemma_device"),
                    required_features: Features::empty(),
                    required_limits: adapter.limits(),
                    memory_hints: MemoryHints::Performance,
                },
                None,
            )
            .await
            .map_err(RenderError::DeviceRequest)?;

        let caps = surface.get_capabilities(&adapter);
        let surface_format = select_surface_format(&caps.formats);
        let present_mode = select_present_mode(config.vsync, &caps.present_modes);

        let surface_config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: width.max(1),
            height: height.max(1),
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        Ok(Self {
            surface,
            device,
            queue,
            surface_config,
            profile,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.surface_config.width = width.max(1);
        self.surface_config.height = height.max(1);
        self.surface.configure(&self.device, &self.surface_config);
    }

    pub fn reconfigure(&self) {
        self.surface.configure(&self.device, &self.surface_config);
    }
}

#[cfg(test)]
pub(crate) fn create_headless_device() -> Option<(Device, Queue)> {
    let instance = Instance::new(&InstanceDescriptor {
        backends: Backends::all(),
        ..Default::default()
    });

    let adapter = block_on(instance.request_adapter(&RequestAdapterOptions {
        power_preference: PowerPreference::default(),
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .or_else(|| {
        block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::default(),
            compatible_surface: None,
            force_fallback_adapter: true,
        }))
    })?;

    block_on(adapter.request_device(
        &DeviceDescriptor {
            label: Some("lemma_headless_test_device"),
            required_features: Features::empty(),
            required_limits: adapter.limits(),
            memory_hints: MemoryHints::default(),
        },
        None,
    ))
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_device_creation_smoke() {
        if let Some((device, _queue)) = create_headless_device() {
            assert!(device.limits().max_texture_dimension_2d >= 2048);
        }
    }
}
