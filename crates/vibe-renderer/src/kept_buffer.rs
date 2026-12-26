//! A buffer whose contents change in length from frame to frame.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::work::prelude::*;

/// The size of a new buffer in bytes, if its contents need no more: room for 256 glyphs, or
/// 227 sprites.
const SMALLEST_BUFFER: u64 = 16 * 1024;

/// Changed rows with fewer bytes than this between them are sent together. Each write has a
/// cost of its own, as large as that of sending some kilobytes.
const GAP_BYTES: usize = 4 * 1024;

/// A buffer of a feature. It is made with its first contents, made larger when they need it,
/// and written only when they change.
pub(crate) struct KeptBuffer {
    label: &'static str,
    usage: wgpu::BufferUsages,
    /// `None` before the first contents.
    pub(crate) buffer: Option<wgpu::Buffer>,
    written: Contents,
}

/// What a [`KeptBuffer`] holds now, for the processor. It changes with the buffer.
#[derive(Clone, Debug, Default)]
pub(crate) struct Contents(Arc<Mutex<Vec<u8>>>);

impl Contents {
    pub(crate) fn lock(&self) -> MutexGuard<'_, Vec<u8>> {
        self.0.lock().expect("contents lock poisoned")
    }
}

impl KeptBuffer {
    pub(crate) fn new(label: &'static str, usage: wgpu::BufferUsages) -> Self {
        Self {
            label,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            buffer: None,
            written: Contents::default(),
        }
    }

    pub(crate) fn contents(&self) -> Contents {
        self.written.clone()
    }

    pub(crate) fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) {
        if data.is_empty() || *self.written.lock() == data {
            return;
        }
        let size = data.len() as u64;
        let buffer = match self.buffer.take() {
            Some(buffer) if buffer.size() >= size => buffer,
            _ => device.make_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: size.next_power_of_two().max(SMALLEST_BUFFER),
                usage: self.usage,
                mapped_at_creation: false,
            }),
        };
        queue.upload_buffer(&buffer, 0, data);
        self.buffer = Some(buffer);
        let mut written = self.written.lock();
        written.clear();
        written.extend_from_slice(data);
    }

    /// Writes contents that are rows of `ROW` bytes each, and sends only the rows that differ
    /// from those of the last write, in pieces. Everything is sent when the buffer is new, and
    /// when most rows of a sample changed: then the comparing would cost more than it saves.
    pub(crate) fn write_rows<const ROW: usize>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        data: &[u8],
    ) {
        let fits = self.buffer.as_ref().map(wgpu::Buffer::size);
        let is_new = fits.is_none_or(|size| size < data.len() as u64);
        if data.is_empty() || is_new || most_changed::<ROW>(&self.written.lock(), data) {
            self.write(device, queue, data);
            return;
        }
        let Some(buffer) = &self.buffer else {
            return;
        };
        for range in take_changed_rows::<ROW>(&mut self.written.lock(), data) {
            queue.upload_buffer(buffer, range.start as u64, &data[range]);
        }
    }
}

/// Whether most of a sample of the rows of `now` differ from those of `written`.
fn most_changed<const ROW: usize>(written: &[u8], now: &[u8]) -> bool {
    const SAMPLE: usize = 32;
    let (old, _) = written.as_chunks::<ROW>();
    let (rows, _) = now.as_chunks::<ROW>();
    if rows.len() < 4 * SAMPLE {
        return false;
    }
    let step = rows.len() / SAMPLE;
    let sample = (0..SAMPLE).map(|index| index * step);
    let changed = sample.filter(|at| old.get(*at) != Some(&rows[*at])).count();
    4 * changed >= 3 * SAMPLE
}

/// Makes `written` the same as `now`, and returns the bytes of the rows that changed, or that
/// `written` did not have, in pieces that are near each other.
fn take_changed_rows<const ROW: usize>(
    written: &mut Vec<u8>,
    now: &[u8],
) -> Vec<std::ops::Range<usize>> {
    let mut pieces: Vec<std::ops::Range<usize>> = Vec::new();
    let mut add = |range: std::ops::Range<usize>| match pieces.last_mut() {
        Some(last) if range.start - last.end < GAP_BYTES => last.end = range.end,
        _ => pieces.push(range),
    };
    let common = written.len().min(now.len()) / ROW * ROW;
    written.truncate(common);
    let (old, _) = written.as_chunks_mut::<ROW>();
    let (rows, _) = now[..common].as_chunks::<ROW>();
    for (at, (old, row)) in old.iter_mut().zip(rows).enumerate() {
        if old != row {
            *old = *row;
            add(at * ROW..(at + 1) * ROW);
        }
    }
    if common < now.len() {
        written.extend_from_slice(&now[common..]);
        add(common..now.len());
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::{most_changed, take_changed_rows};

    #[test]
    fn only_the_rows_that_changed_are_sent_and_near_ones_together() {
        let before = vec![0u8; 8 * 1024];
        let changes = |now: &[u8]| {
            let mut written = before.clone();
            let pieces = take_changed_rows::<8>(&mut written, now);
            assert_eq!(written, now);
            pieces
        };
        let mut now = before.clone();
        assert!(changes(&now).is_empty());
        now[9] = 1;
        now[17] = 1;
        now[7000] = 1;
        assert_eq!(changes(&now), [8..24, 7000..7008]);
        // Rows that were not there are sent, and those that are no longer there are not.
        let longer = [now.as_slice(), &[0; 8]].concat();
        assert_eq!(changes(&longer), [8..24, 7000..8200]);
        let shorter = changes(&now[..16]);
        assert_eq!((shorter.len(), &shorter[0]), (1, &(8..16)));
    }

    #[test]
    fn a_sample_tells_when_most_rows_changed() {
        let before = vec![0u8; 8 * 1024];
        let mut now = before.clone();
        assert!(!most_changed::<8>(&before, &now));
        now[..4096].fill(1);
        assert!(!most_changed::<8>(&before, &now), "half of the rows");
        now.iter_mut().step_by(8).for_each(|byte| *byte = 1);
        assert!(most_changed::<8>(&before, &now), "all rows");
        assert!(
            !most_changed::<8>(&before[..64], &now[..64]),
            "too few rows for a sample"
        );
    }
}
