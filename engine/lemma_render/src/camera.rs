// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use std::f32::consts::FRAC_PI_2;

use glam::{Mat4, Vec3};

#[derive(Debug, Clone)]
pub struct Camera {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_y_radians: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
    locked: bool,
}

impl Camera {
    pub fn new(aspect: f32) -> Self {
        Self {
            position: Vec3::new(0.0, 1.5, 4.0),
            yaw: -FRAC_PI_2, // Смотрим вдоль -Z
            pitch: -0.25,
            fov_y_radians: 60.0_f32.to_radians(),
            aspect: aspect.max(0.01),
            near: 0.1,
            far: 1000.0,
            locked: false,
        }
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Фиксация и расфиксация камеры (блокирует вращение мышью)
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn set_aspect(&mut self, aspect: f32) {
        self.aspect = aspect.max(0.01);
    }

    pub fn set_fov_degrees(&mut self, fov_degrees: f32) {
        self.fov_y_radians = fov_degrees.clamp(1.0, 179.0).to_radians();
    }

    pub fn forward(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        Vec3::new(cos_yaw * cos_pitch, sin_pitch, sin_yaw * cos_pitch).normalize()
    }

    /// Горизонтальный вектор вперёд
    pub fn forward_xz(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        Vec3::new(cos_yaw, 0.0, sin_yaw).normalize()
    }

    pub fn right(&self) -> Vec3 {
        self.forward().cross(Vec3::Y).normalize()
    }

    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward()).normalize()
    }

    /// Вращение камеры в радианах, оно игнорируется если камера зафиксирована
    pub fn rotate_fps(&mut self, delta_yaw: f32, delta_pitch: f32) {
        if self.locked {
            return;
        }
        self.yaw += delta_yaw;
        let max_pitch = 89.0_f32.to_radians();
        self.pitch = (self.pitch + delta_pitch).clamp(-max_pitch, max_pitch);
    }

    pub fn look_at(&mut self, target: Vec3) {
        let dir = (target - self.position).normalize_or_zero();
        if dir.length_squared() > 0.0 {
            self.pitch = dir.y.clamp(-0.999, 0.999).asin();
            self.yaw = dir.z.atan2(dir.x);
        }
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_to_rh(self.position, self.forward(), Vec3::Y)
    }

    pub fn projection_matrix(&self) -> Mat4 {
        Mat4::perspective_rh(self.fov_y_radians, self.aspect, self.near, self.far)
    }

    pub fn view_proj_matrix(&self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec4;

    use super::*;

    #[test]
    fn camera_basis_is_orthonormal_and_right_handed() {
        let cam = Camera::new(16.0 / 9.0);
        let f = cam.forward();
        let r = cam.right();
        let u = cam.up();

        assert!((f.length() - 1.0).abs() < 1e-5);
        assert!((r.length() - 1.0).abs() < 1e-5);
        assert!((u.length() - 1.0).abs() < 1e-5);

        assert!(f.dot(r).abs() < 1e-5);
        assert!(f.dot(u).abs() < 1e-5);
        assert!(r.dot(u).abs() < 1e-5);
        assert!((u.cross(r) - f).length() < 1e-5);
    }

    #[test]
    fn camera_pitch_is_clamped() {
        let mut cam = Camera::new(1.0);
        cam.rotate_fps(0.0, 10.0);
        assert!(cam.pitch <= 89.0_f32.to_radians() + 1e-5);

        cam.rotate_fps(0.0, -20.0);
        assert!(cam.pitch >= -89.0_f32.to_radians() - 1e-5);
    }

    #[test]
    fn camera_lock_prevents_rotation() {
        let mut cam = Camera::new(1.0);
        let start_yaw = cam.yaw;
        let start_pitch = cam.pitch;

        cam.set_locked(true);
        assert!(cam.is_locked());

        cam.rotate_fps(0.5, 0.3);
        assert_eq!(cam.yaw, start_yaw);
        assert_eq!(cam.pitch, start_pitch);

        cam.set_locked(false);
        cam.rotate_fps(0.5, 0.0);
        assert_ne!(cam.yaw, start_yaw);
    }

    #[test]
    fn camera_forward_xz_ignores_pitch() {
        let mut cam = Camera::new(1.0);
        cam.pitch = 60.0_f32.to_radians();

        let flat = cam.forward_xz();
        assert!(flat.y.abs() < 1e-5);
        assert!((flat.length() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn camera_look_at_and_projection_wgpu_ndc() {
        let mut cam = Camera::new(16.0 / 9.0);
        cam.position = Vec3::new(3.0, 2.0, 5.0);
        let target = Vec3::new(0.0, 0.0, 0.0);
        cam.look_at(target);

        let expected_dir = (target - cam.position).normalize();
        assert!((cam.forward() - expected_dir).length() < 1e-4);

        let clip = cam.view_proj_matrix() * Vec4::new(target.x, target.y, target.z, 1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 1e-4);
        assert!(ndc.y.abs() < 1e-4);
        assert!(ndc.z > 0.0 && ndc.z < 1.0);
    }

    #[test]
    fn camera_aspect_never_zero() {
        let mut cam = Camera::new(0.0);
        assert!(cam.aspect > 0.0);
        cam.set_aspect(-5.0);
        assert!(cam.aspect > 0.0);
    }
}
