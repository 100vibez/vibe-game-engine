//! Persistent GPU storage. Offsets are in elements; growing replaces the buffer in queue
//! order, and dead ranges are returned for reuse without moving any live ranges.

use std::ops::Range;

use wgpu::{Buffer, BufferUsages, CommandEncoder, Device};

use crate::work::CountedDevice;

use super::super::RayError;

pub(super) const MAX_BYTES_PER_ARENA: u64 = 64 * 1024 * 1024;

pub(super) struct Arena {
    label: &'static str,
    stride: u64,
    limit: u32,
    prefix: u32,
    capacity: u32,
    end: u32,
    free: Vec<Range<u32>>,
    buffer: Buffer,
    grew: bool,
    pub copied_bytes: u64,
}

impl Arena {
    pub fn new(device: &Device, label: &'static str, stride: u64) -> Self {
        let limits = device.limits();
        let limit = MAX_BYTES_PER_ARENA
            .min(limits.max_storage_buffer_binding_size)
            .min(limits.max_buffer_size)
            / stride;
        Self {
            label,
            stride,
            limit: limit as u32,
            prefix: 0,
            capacity: 1,
            end: 0,
            free: Vec::new(),
            buffer: allocate_buffer(device, label, stride),
            grew: false,
            copied_bytes: 0,
        }
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    pub fn bytes(&self) -> u64 {
        self.buffer.size()
    }

    pub fn offset(&self, element: u32) -> u64 {
        u64::from(self.prefix + element) * self.stride
    }

    pub fn prefix(&self) -> u32 {
        self.prefix
    }

    /// Allocate a range without changing the address of earlier live data. The caller must
    /// submit this encoder before any queries use the returned range or replacement buffer.
    pub fn allocate(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        count: u32,
    ) -> Result<Range<u32>, RayError> {
        if let Some(index) = self
            .free
            .iter()
            .position(|range| range.len() >= count as usize)
        {
            let start = self.free[index].start;
            self.free[index].start += count;
            if self.free[index].is_empty() {
                self.free.remove(index);
            }
            return Ok(start..start + count);
        }
        let end = self.end.checked_add(count).ok_or_else(|| self.full())?;
        self.grow(device, encoder, self.prefix, end)?;
        let range = self.end..end;
        self.end = end;
        Ok(range)
    }

    pub fn max_prefix(&self) -> u32 {
        self.limit - self.end
    }

    /// Reserve a prefix for dense material rows, preserving coverage-plane positions relative
    /// to the prefix. Reclaim a large unused header reservation only when recovering from a
    /// capacity refusal. The caller rewrites the headers when the buffer changes.
    pub fn reserve_prefix(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        count: u32,
        reclaim: bool,
    ) -> Result<(), RayError> {
        let max = self.max_prefix();
        if count > max {
            return Err(self.full());
        }
        let desired = if reclaim || count == 0 {
            count
        } else {
            count.next_power_of_two().min(max)
        };
        if desired > self.prefix || (reclaim && desired < self.prefix) {
            self.grow(device, encoder, desired, self.end)?;
        }
        Ok(())
    }

    fn grow(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        prefix: u32,
        end: u32,
    ) -> Result<(), RayError> {
        let limit = self.limit.checked_sub(prefix).ok_or_else(|| self.full())?;
        if end > limit {
            return Err(self.full());
        }
        if prefix == self.prefix && end <= self.capacity {
            return Ok(());
        }
        let capacity = self.capacity.max(end.max(1).next_power_of_two()).min(limit);
        let bytes = u64::from((capacity + prefix).max(1)) * self.stride;
        let buffer = allocate_buffer(device, self.label, bytes);
        if self.end != 0 {
            self.copied_bytes += u64::from(self.end) * self.stride;
            encoder.copy_buffer_to_buffer(
                &self.buffer,
                self.offset(0),
                &buffer,
                u64::from(prefix) * self.stride,
                u64::from(self.end) * self.stride,
            );
        }
        self.grew = true;
        self.buffer = buffer;
        self.capacity = capacity;
        self.prefix = prefix;
        Ok(())
    }

    #[cfg(test)]
    pub fn limit_for_test(&mut self, units: u32) {
        assert!(units >= self.prefix + self.capacity);
        self.limit = units.min(self.limit);
    }

    pub fn take_grew(&mut self) -> bool {
        std::mem::take(&mut self.grew)
    }

    fn full(&self) -> RayError {
        RayError::Limit(format!(
            "{} cache limit ({} bytes)",
            self.label,
            u64::from(self.limit) * self.stride
        ))
    }

    /// Later copies in a submitted encoder can reuse this range. Earlier submissions retain
    /// the buffer, and queue order prevents the copies overwriting their reads.
    pub fn release(&mut self, range: Range<u32>) {
        let mut start = range.start;
        let mut end = range.end;
        let first = self.free.partition_point(|free| free.end < start);
        let mut last = first;
        while let Some(free) = self.free.get(last).filter(|free| free.start <= end) {
            start = start.min(free.start);
            end = end.max(free.end);
            last += 1;
        }
        self.free.splice(first..last, std::iter::once(start..end));
        if let Some(tail) = self.free.pop_if(|free| free.end == self.end) {
            self.end = tail.start;
        }
    }
}

fn allocate_buffer(device: &Device, label: &str, size: u64) -> Buffer {
    device.make_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
