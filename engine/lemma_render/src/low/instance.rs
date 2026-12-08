// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use std::mem::size_of;

use bytemuck::cast_slice;
use wgpu::{Buffer, BufferAddress, BufferDescriptor, BufferSlice, BufferUsages, Device, Queue};

use crate::scene::InstanceRaw;

pub(crate) struct InstanceBuffer {
    buffer: Buffer,
    capacity: usize,
}

impl InstanceBuffer {
    pub fn new(device: &Device, initial_capacity: usize) -> Self {
        let cap = initial_capacity.max(1);
        Self {
            buffer: allocate_buffer(device, cap),
            capacity: cap,
        }
    }

    pub fn upload(&mut self, device: &Device, queue: &Queue, instances: &[InstanceRaw]) {
        if instances.is_empty() {
            return;
        }
        if let Some(new_cap) = next_capacity(self.capacity, instances.len()) {
            self.buffer = allocate_buffer(device, new_cap);
            self.capacity = new_cap;
        }
        queue.write_buffer(&self.buffer, 0, cast_slice(instances));
    }

    pub fn slice(&self) -> BufferSlice<'_> {
        self.buffer.slice(..)
    }
}

pub(crate) fn next_capacity(current: usize, needed: usize) -> Option<usize> {
    if needed > current {
        Some(needed.next_power_of_two())
    } else {
        None
    }
}

fn allocate_buffer(device: &Device, capacity: usize) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("lemma_instance_buffer"),
        size: (capacity * size_of::<InstanceRaw>()) as BufferAddress,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use glam::Mat4;

    use crate::low::context::create_headless_device;

    use super::*;

    #[test]
    fn capacity_growth_uses_power_of_two() {
        assert_eq!(next_capacity(256, 100), None);
        assert_eq!(next_capacity(256, 256), None);
        assert_eq!(next_capacity(256, 257), Some(512));
        assert_eq!(next_capacity(16, 1000), Some(1024));
    }

    #[test]
    fn instance_buffer_grows_dynamically_on_upload() {
        let Some((device, queue)) = create_headless_device() else {
            return;
        };

        let mut buf = InstanceBuffer::new(&device, 2);
        assert_eq!(buf.capacity, 2);

        let items = vec![
            InstanceRaw {
                model: Mat4::IDENTITY.to_cols_array_2d(),
            };
            5
        ];
        buf.upload(&device, &queue, &items);
        assert_eq!(buf.capacity, 8);
    }
}
