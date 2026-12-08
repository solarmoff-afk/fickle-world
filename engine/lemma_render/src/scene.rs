// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};

use crate::arena::{Id, IdAllocator};
use crate::mesh::MeshId;

pub struct ObjectMarker;
pub type ObjectId = Id<ObjectMarker>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    pub fn from_position(position: Vec3) -> Self {
        Self {
            position,
            ..Default::default()
        }
    }

    pub fn to_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub(crate) struct InstanceRaw {
    pub model: [[f32; 4]; 4],
}

impl InstanceRaw {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 5,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 16,
                shader_location: 6,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 32,
                shader_location: 7,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 48,
                shader_location: 8,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    };
}

/// SoA-сцена: данные объектов хранятся в плотных параллельных массивах
pub struct ObjectScene {
    alloc: IdAllocator<ObjectMarker>,
    local_transforms: Vec<Transform>,
    world_transforms: Vec<Mat4>,
    parents: Vec<Option<ObjectId>>,
    meshes: Vec<Option<MeshId>>,
    visible: Vec<bool>,

    hierarchy_dirty: bool,
    eval_order: Vec<u32>,
}

impl Default for ObjectScene {
    fn default() -> Self {
        Self::new()
    }
}

impl ObjectScene {
    pub fn new() -> Self {
        Self {
            alloc: IdAllocator::new(),
            local_transforms: Vec::new(),
            world_transforms: Vec::new(),
            parents: Vec::new(),
            meshes: Vec::new(),
            visible: Vec::new(),
            hierarchy_dirty: false,
            eval_order: Vec::new(),
        }
    }

    pub fn spawn(&mut self, mesh: Option<MeshId>, transform: Transform) -> ObjectId {
        let (id, reused) = self.alloc.alloc();
        let world = transform.to_matrix();
        if reused {
            let idx = id.index();
            self.local_transforms[idx] = transform;
            self.world_transforms[idx] = world;
            self.parents[idx] = None;
            self.meshes[idx] = mesh;
            self.visible[idx] = true;
        } else {
            self.local_transforms.push(transform);
            self.world_transforms.push(world);
            self.parents.push(None);
            self.meshes.push(mesh);
            self.visible.push(true);
        }
        self.hierarchy_dirty = true;
        id
    }

    pub fn despawn(&mut self, id: ObjectId) -> bool {
        if !self.alloc.free(id) {
            return false;
        }
        let idx = id.index();
        self.parents[idx] = None;
        self.meshes[idx] = None;
        self.visible[idx] = false;

        // Отвязываем дочерние объекты от удалённого родителя
        for p in &mut self.parents {
            if *p == Some(id) {
                *p = None;
            }
        }
        self.hierarchy_dirty = true;
        true
    }

    pub fn set_parent(&mut self, child: ObjectId, parent: Option<ObjectId>) -> bool {
        if !self.alloc.is_alive(child) {
            return false;
        }
        if let Some(p) = parent {
            if !self.alloc.is_alive(p) || p == child || self.would_create_cycle(child, p) {
                return false;
            }
        }
        self.parents[child.index()] = parent;
        self.hierarchy_dirty = true;
        true
    }

    pub fn parent(&self, child: ObjectId) -> Option<ObjectId> {
        self.alloc
            .is_alive(child)
            .then(|| self.parents[child.index()])
            .flatten()
    }

    fn would_create_cycle(&self, child: ObjectId, mut ancestor: ObjectId) -> bool {
        while let Some(p) = self.parents[ancestor.index()] {
            if p == child {
                return true;
            }
            if !self.alloc.is_alive(p) {
                break;
            }
            ancestor = p;
        }
        false
    }

    pub fn transform(&self, id: ObjectId) -> Option<&Transform> {
        self.alloc
            .is_alive(id)
            .then(|| &self.local_transforms[id.index()])
    }

    pub fn transform_mut(&mut self, id: ObjectId) -> Option<&mut Transform> {
        self.alloc
            .is_alive(id)
            .then(|| &mut self.local_transforms[id.index()])
    }

    pub fn set_visible(&mut self, id: ObjectId, visible: bool) {
        if self.alloc.is_alive(id) {
            self.visible[id.index()] = visible;
        }
    }

    pub fn world_matrix(&self, id: ObjectId) -> Option<Mat4> {
        self.alloc
            .is_alive(id)
            .then(|| self.world_transforms[id.index()])
    }

    /// Пересчёт мировых матриц в топологическом порядке (без рекурсии)
    pub fn update_world_transforms(&mut self) {
        if self.hierarchy_dirty {
            self.rebuild_eval_order();
            self.hierarchy_dirty = false;
        }

        for &idx_u32 in &self.eval_order {
            let idx = idx_u32 as usize;
            let local = self.local_transforms[idx].to_matrix();
            if let Some(parent_id) = self.parents[idx] {
                if self.alloc.is_alive(parent_id) {
                    self.world_transforms[idx] = self.world_transforms[parent_id.index()] * local;
                    continue;
                }
            }
            self.world_transforms[idx] = local;
        }
    }

    fn rebuild_eval_order(&mut self) {
        let cap = self.alloc.capacity();
        self.eval_order.clear();
        let mut depths = vec![0u32; cap];
        let mut alive_indices = Vec::new();

        for (i, depth) in depths.iter_mut().enumerate() {
            if self.alloc.get_id_at(i).is_none() {
                continue;
            }
            alive_indices.push(i as u32);
            let mut d = 0u32;
            let mut cur = self.parents[i];
            while let Some(p) = cur {
                if !self.alloc.is_alive(p) {
                    break;
                }
                d += 1;
                cur = self.parents[p.index()];
            }
            *depth = d;
        }

        alive_indices.sort_unstable_by_key(|&i| depths[i as usize]);
        self.eval_order = alive_indices;
    }

    pub(crate) fn collect_visible_draw_items(&self) -> Vec<(MeshId, Mat4)> {
        let mut items = Vec::new();
        for i in 0..self.alloc.capacity() {
            if self.alloc.get_id_at(i).is_some() && self.visible[i] {
                if let Some(mesh_id) = self.meshes[i] {
                    items.push((mesh_id, self.world_transforms[i]));
                }
            }
        }
        items.sort_unstable_by_key(|(mesh_id, _)| mesh_id.index);
        items
    }
}

pub(crate) fn build_instance_batches(
    draw_items: &[(MeshId, Mat4)],
) -> (Vec<InstanceRaw>, Vec<(MeshId, Range<u32>)>) {
    let mut instances = Vec::with_capacity(draw_items.len());
    let mut batches: Vec<(MeshId, Range<u32>)> = Vec::new();

    for &(mesh_id, world_mat) in draw_items {
        let idx = instances.len() as u32;
        instances.push(InstanceRaw {
            model: world_mat.to_cols_array_2d(),
        });
        if let Some((last_mesh, range)) = batches.last_mut() {
            if *last_mesh == mesh_id {
                range.end = idx + 1;
                continue;
            }
        }
        batches.push((mesh_id, idx..(idx + 1)));
    }

    (instances, batches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn instance_raw_layout_matches_struct() {
        assert_eq!(
            InstanceRaw::LAYOUT.array_stride,
            size_of::<InstanceRaw>() as u64
        );
        assert_eq!(InstanceRaw::LAYOUT.attributes.len(), 4);
        assert_eq!(InstanceRaw::LAYOUT.attributes[0].offset, 0);
        assert_eq!(InstanceRaw::LAYOUT.attributes[1].offset, 16);
        assert_eq!(InstanceRaw::LAYOUT.attributes[2].offset, 32);
        assert_eq!(InstanceRaw::LAYOUT.attributes[3].offset, 48);
    }

    #[test]
    fn nested_hierarchy_propagates_transforms_regardless_of_spawn_order() {
        let mut scene = ObjectScene::new();

        // Специально создаём ребёнка раньше родителя, чтобы проверить топологическую
        // сортировку
        let grandchild = scene.spawn(None, Transform::from_position(Vec3::new(0.0, 2.0, 0.0)));
        let child = scene.spawn(None, Transform::from_position(Vec3::new(1.0, 0.0, 0.0)));
        let root = scene.spawn(
            None,
            Transform {
                position: Vec3::new(10.0, 0.0, 0.0),
                rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                scale: Vec3::ONE,
            },
        );

        assert!(scene.set_parent(child, Some(root)));
        assert!(scene.set_parent(grandchild, Some(child)));

        scene.update_world_transforms();

        // Родитель повернут на 90 градусов вокруг z координаты, локальная ось +X становится
        // +Y, локальная +Y становится -X. Ребёнок (+1 по X) -> (10, 1, 0), а внук (+2 по Y
        // от child) -> (8, 1, 0)
        let child_world = scene.world_matrix(child).unwrap().w_axis.truncate();
        let grandchild_world = scene.world_matrix(grandchild).unwrap().w_axis.truncate();

        assert!((child_world - Vec3::new(10.0, 1.0, 0.0)).length() < 1e-4);
        assert!((grandchild_world - Vec3::new(8.0, 1.0, 0.0)).length() < 1e-4);
    }

    #[test]
    fn hierarchy_blocks_cycles_and_self_parenting() {
        let mut scene = ObjectScene::new();
        let a = scene.spawn(None, Transform::default());
        let b = scene.spawn(None, Transform::default());
        let c = scene.spawn(None, Transform::default());

        assert!(!scene.set_parent(a, Some(a)));
        assert!(scene.set_parent(b, Some(a)));
        assert!(scene.set_parent(c, Some(b)));
        // Попытка замкнуть цикл A -> B -> C -> A должна быть отклонена
        assert!(!scene.set_parent(a, Some(c)));
        assert_eq!(scene.parent(a), None);
    }

    #[test]
    fn despawn_parent_detaches_children() {
        let mut scene = ObjectScene::new();
        let parent = scene.spawn(None, Transform::from_position(Vec3::new(5.0, 0.0, 0.0)));
        let child = scene.spawn(None, Transform::from_position(Vec3::new(1.0, 0.0, 0.0)));

        assert!(scene.set_parent(child, Some(parent)));
        assert!(scene.despawn(parent));
        assert_eq!(scene.world_matrix(parent), None);
        assert_eq!(scene.parent(child), None);

        scene.update_world_transforms();
        let child_pos = scene.world_matrix(child).unwrap().w_axis.truncate();
        assert!((child_pos - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-5);
    }

    #[test]
    fn visibility_and_instancing_batching() {
        let mut scene = ObjectScene::new();
        let mesh_a = MeshId::new(0, 0);
        let mesh_b = MeshId::new(1, 0);

        let o1 = scene.spawn(Some(mesh_b), Transform::default());
        let _o2 = scene.spawn(Some(mesh_a), Transform::default());
        let _o3 = scene.spawn(Some(mesh_a), Transform::default());
        let _o4 = scene.spawn(Some(mesh_b), Transform::default());
        let _no_mesh = scene.spawn(None, Transform::default());

        scene.set_visible(o1, false);
        scene.update_world_transforms();

        let items = scene.collect_visible_draw_items();
        assert_eq!(items.len(), 3); // o2, o3 (mesh_a), o4 (mesh_b)

        let (instances, batches) = build_instance_batches(&items);
        assert_eq!(instances.len(), 3);
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0], (mesh_a, 0..2));
        assert_eq!(batches[1], (mesh_b, 2..3));
    }
}
