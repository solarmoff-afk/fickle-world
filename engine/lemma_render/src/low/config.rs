// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use std::error::Error;
use std::fmt;

use wgpu::{
    Backend, CreateSurfaceError, DeviceType, PresentMode, RequestDeviceError, SurfaceError,
    TextureFormat,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityTier {
    Auto,
    Potato,
    Low,
    Medium,
    High,
    Ultra,
}

#[derive(Debug, Clone)]
pub struct RenderConfig {
    pub quality: QualityTier,
    pub vsync: bool,
    pub clear_color: [f64; 4],
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            quality: QualityTier::Auto,
            vsync: true,
            clear_color: [0.08, 0.10, 0.14, 1.0],
        }
    }
}

#[derive(Debug, Clone)]
pub struct HardwareProfile {
    pub adapter_name: String,
    pub backend: Backend,
    pub device_type: DeviceType,
    pub active_tier: QualityTier,
}

#[derive(Debug)]
pub enum RenderError {
    SurfaceCreation(CreateSurfaceError),
    NoAdapter,
    DeviceRequest(RequestDeviceError),
    Surface(SurfaceError),
    InvalidMesh,
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::SurfaceCreation(e) => write!(f, "Surface creation failed: {e}"),
            RenderError::NoAdapter => write!(f, "No suitable GPU adapter found"),
            RenderError::DeviceRequest(e) => write!(f, "GPU device request failed: {e}"),
            RenderError::Surface(e) => write!(f, "Surface error: {e}"),
            RenderError::InvalidMesh => {
                write!(f, "Mesh data is empty or has out-of-bounds indices")
            }
        }
    }
}

impl Error for RenderError {}

pub(crate) fn resolve_quality_tier(requested: QualityTier, device_type: DeviceType) -> QualityTier {
    match requested {
        QualityTier::Auto => match device_type {
            DeviceType::DiscreteGpu => QualityTier::High,
            DeviceType::IntegratedGpu => QualityTier::Medium,
            _ => QualityTier::Low,
        },
        explicit => explicit,
    }
}

pub(crate) fn select_surface_format(formats: &[TextureFormat]) -> TextureFormat {
    formats
        .iter()
        .copied()
        .find(|f| f.is_srgb())
        .unwrap_or(formats[0])
}

pub(crate) fn select_present_mode(vsync: bool, available: &[PresentMode]) -> PresentMode {
    if vsync {
        PresentMode::AutoVsync
    } else if available.contains(&PresentMode::Mailbox) {
        PresentMode::Mailbox
    } else {
        PresentMode::AutoNoVsync
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_tier_auto_resolution_and_override() {
        assert_eq!(
            resolve_quality_tier(QualityTier::Auto, DeviceType::DiscreteGpu),
            QualityTier::High
        );
        assert_eq!(
            resolve_quality_tier(QualityTier::Auto, DeviceType::IntegratedGpu),
            QualityTier::Medium
        );
        assert_eq!(
            resolve_quality_tier(QualityTier::Auto, DeviceType::Cpu),
            QualityTier::Low
        );
        assert_eq!(
            resolve_quality_tier(QualityTier::Potato, DeviceType::DiscreteGpu),
            QualityTier::Potato
        );
    }

    #[test]
    fn surface_format_prefers_srgb() {
        let formats = [TextureFormat::Bgra8Unorm, TextureFormat::Bgra8UnormSrgb];
        assert_eq!(
            select_surface_format(&formats),
            TextureFormat::Bgra8UnormSrgb
        );

        let linear_only = [TextureFormat::Rgba8Unorm];
        assert_eq!(
            select_surface_format(&linear_only),
            TextureFormat::Rgba8Unorm
        );
    }

    #[test]
    fn present_mode_respects_vsync_and_mailbox() {
        assert_eq!(
            select_present_mode(true, &[PresentMode::Mailbox]),
            PresentMode::AutoVsync
        );
        assert_eq!(
            select_present_mode(false, &[PresentMode::Fifo, PresentMode::Mailbox]),
            PresentMode::Mailbox
        );
        assert_eq!(
            select_present_mode(false, &[PresentMode::Fifo]),
            PresentMode::AutoNoVsync
        );
    }
}
