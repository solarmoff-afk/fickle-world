// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use bytemuck::{Pod, Zeroable};

use crate::arena::Id;

pub struct MeshMarker;
pub type MeshId = Id<MeshMarker>;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

type CubeFace = ([f32; 3], [f32; 4], [[f32; 3]; 4], [f32; 4]);

impl Vertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            // Позиция
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            // Нормаль
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x3,
            },
            // Тангент
            wgpu::VertexAttribute {
                offset: 24,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x4,
            },
            // UV
            wgpu::VertexAttribute {
                offset: 40,
                shader_location: 3,
                format: wgpu::VertexFormat::Float32x2,
            },
            // Цвет
            wgpu::VertexAttribute {
                offset: 48,
                shader_location: 4,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    };
}

#[derive(Debug, Clone)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    /// Проверяет валидность индексов и кратность треугольникам
    pub fn is_valid(&self) -> bool {
        !self.vertices.is_empty()
            && !self.indices.is_empty()
            && self.indices.len().is_multiple_of(3)
            && self
                .indices
                .iter()
                .all(|&idx| (idx as usize) < self.vertices.len())
    }

    /// Создаёт стандартный трёхмерный со стороной size (24 вершины, нормали, UV и цвета
    /// граней)
    pub fn cube(size: f32) -> Self {
        let h = size * 0.5;

        #[rustfmt::skip]
        let faces: [CubeFace; 6] = [
            // +Z (перед) - голубой
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 1.0], [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]], [0.28, 0.62, 0.96, 1.0]),
            // -Z (зад) - коралловый
            ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0, 1.0], [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]], [0.95, 0.38, 0.35, 1.0]),
            // +X (право) - изумрудный
            ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0, 1.0], [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]], [0.30, 0.82, 0.52, 1.0]),
            // -X (лево) - золотистый
            ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 1.0], [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]], [0.96, 0.76, 0.26, 1.0]),
            // +Y (верх) - светло-серый
            ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0, 1.0], [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]], [0.92, 0.94, 0.96, 1.0]),
            // -Y (низ) - фиолетовый
            ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0, 1.0], [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]], [0.62, 0.42, 0.90, 1.0]),
        ];

        let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];

        let mut vertices = Vec::with_capacity(24);
        let mut indices = Vec::with_capacity(36);

        for (face_idx, (normal, tangent, corners, color)) in faces.iter().enumerate() {
            let base = (face_idx * 4) as u32;
            for i in 0..4 {
                vertices.push(Vertex {
                    position: corners[i],
                    normal: *normal,
                    tangent: *tangent,
                    uv: uvs[i],
                    color: *color,
                });
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }

        Self { vertices, indices }
    }
}

pub(crate) struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use std::mem::{offset_of, size_of};

    #[test]
    fn vertex_layout_matches_struct_offsets() {
        assert_eq!(Vertex::LAYOUT.array_stride, size_of::<Vertex>() as u64);
        assert_eq!(
            Vertex::LAYOUT.attributes[0].offset,
            offset_of!(Vertex, position) as u64
        );
        assert_eq!(
            Vertex::LAYOUT.attributes[1].offset,
            offset_of!(Vertex, normal) as u64
        );
        assert_eq!(
            Vertex::LAYOUT.attributes[2].offset,
            offset_of!(Vertex, tangent) as u64
        );
        assert_eq!(
            Vertex::LAYOUT.attributes[3].offset,
            offset_of!(Vertex, uv) as u64
        );
        assert_eq!(
            Vertex::LAYOUT.attributes[4].offset,
            offset_of!(Vertex, color) as u64
        );
    }

    #[test]
    fn cube_mesh_is_valid_with_ccw_outward_normals() {
        let cube = MeshData::cube(2.0);
        assert_eq!(cube.vertices.len(), 24);
        assert_eq!(cube.indices.len(), 36);
        assert!(cube.is_valid());

        for tri in cube.indices.chunks_exact(3) {
            let v0 = &cube.vertices[tri[0] as usize];
            let v1 = &cube.vertices[tri[1] as usize];
            let v2 = &cube.vertices[tri[2] as usize];

            let p0 = Vec3::from_array(v0.position);
            let p1 = Vec3::from_array(v1.position);
            let p2 = Vec3::from_array(v2.position);

            let face_normal = (p1 - p0).cross(p2 - p0).normalize();
            let vert_normal = Vec3::from_array(v0.normal);

            assert!((vert_normal.length() - 1.0).abs() < 1e-5);
            assert!(
                face_normal.dot(vert_normal) > 0.999,
                "Triangle winding must be CCW outward: face={face_normal:?}, vert={vert_normal:?}"
            );
        }
    }
}
