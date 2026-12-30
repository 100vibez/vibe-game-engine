//! A question to the GPU whose answer is nothing or something, read some frames later.
//!
//! The number of frames is fixed, so that the same scene does the same in the same frame each
//! time.

use std::sync::{Arc, OnceLock};

use wgpu::{Buffer, CommandEncoder, Device};

use crate::work::CountedDevice;

/// Frames from a question to its answer. A window holds back fewer frames than that, so there the
/// answer is ready and nothing waits for it.
pub(crate) const FRAMES: u32 = 4;

enum Asked {
    Nothing,
    /// The copy is part of the frame before, which the GPU has by now.
    Copied,
    /// So many frames ago, and whether the answer can be read, once that is known.
    Mapped(u32, Arc<OnceLock<bool>>),
}

/// The question to the GPU, and its answer.
pub(crate) struct Report {
    /// Not 0 when there is something. The pass that is asked writes it.
    pub flag: Buffer,
    answer: Buffer,
    asked: Asked,
    /// How many frames later than it is due the answer can be read, for tests.
    #[cfg(test)]
    pub delay: u32,
}

impl Report {
    /// With a buffer for `flag` that can be cleared and copied from.
    pub fn new(device: &Device, flag: Buffer) -> Self {
        let answer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Report, Read"),
            size: flag.size(),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            flag,
            answer,
            asked: Asked::Nothing,
            #[cfg(test)]
            delay: 0,
        }
    }

    /// The frames until the answer is read.
    #[cfg(not(test))]
    fn due(&self) -> u32 {
        FRAMES
    }

    #[cfg(test)]
    fn due(&self) -> u32 {
        FRAMES + self.delay
    }

    /// Forgets the question: what it was about has changed.
    pub fn forget(&mut self) {
        if matches!(self.asked, Asked::Mapped(..)) {
            self.answer.unmap();
        }
        self.asked = Asked::Nothing;
    }

    /// Goes on by a frame. Returns whether there was nothing in the frame that was asked about,
    /// once that is known.
    pub fn next_frame(&mut self, device: &Device) -> bool {
        let (frames, ready) = match &self.asked {
            Asked::Nothing => return false,
            Asked::Copied => (1, self.map()),
            Asked::Mapped(frames, ready) => (frames + 1, Arc::clone(ready)),
        };
        if frames >= FRAMES && ready.get().is_none() {
            // The GPU is far behind, as without a window. In a browser there is no waiting, and
            // the answer comes in a later frame.
            if let Err(error) = device.poll(wgpu::PollType::wait_indefinitely()) {
                log::warn!("An answer of the graphics card did not come: {error}");
            }
        }
        let known = ready.get().copied().filter(|_| frames >= self.due());
        let Some(can_be_read) = known else {
            self.asked = Asked::Mapped(frames, ready);
            return false;
        };
        // An answer that cannot be read is no reason to wait for it in each frame: it is asked
        // again.
        let nothing = can_be_read
            && (self.answer.slice(..).get_mapped_range())
                .is_ok_and(|bytes| bytes.iter().all(|byte| *byte == 0));
        self.forget();
        nothing
    }

    fn map(&self) -> Arc<OnceLock<bool>> {
        let ready = Arc::new(OnceLock::new());
        let done = Arc::clone(&ready);
        let read = move |result: Result<(), wgpu::BufferAsyncError>| {
            let _ = done.set(result.is_ok());
        };
        self.answer.slice(..).map_async(wgpu::MapMode::Read, read);
        ready
    }

    /// Asks about the pass that `encode` encodes, unless an answer is still to come. Returns
    /// whether it asked.
    pub fn ask(
        &mut self,
        encoder: &mut CommandEncoder,
        encode: impl FnOnce(&mut CommandEncoder),
    ) -> bool {
        let asks = matches!(self.asked, Asked::Nothing);
        if asks {
            encoder.clear_buffer(&self.flag, 0, None);
        }
        encode(encoder);
        if asks {
            encoder.copy_buffer_to_buffer(&self.flag, 0, &self.answer, 0, self.flag.size());
            self.asked = Asked::Copied;
        }
        asks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A question of `FRAMES` frames ago whose answer could or could not be read.
    fn answered(report: &mut Report, can_be_read: bool) {
        report.asked = Asked::Mapped(FRAMES, Arc::new(OnceLock::from(can_be_read)));
    }

    // Otherwise every frame would wait for the GPU from then on.
    #[test]
    fn an_answer_that_cannot_be_read_is_forgotten() {
        let Some(context) = crate::pass::test_context() else {
            return;
        };
        let flag = context.device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Flag"),
            size: 4,
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut report = Report::new(&context.device, flag);
        answered(&mut report, false);
        assert!(!report.next_frame(&context.device));
        assert!(matches!(report.asked, Asked::Nothing));
    }
}
