//! The session's frame receivers, including shared sets that outlive a resize or refusal.

use vibe_engine::editor_channel::{FrameReceiver, FrameSet, FrameStore, ToGame};

use super::{store_name, ViewportGame};

impl ViewportGame {
    /// Returns only slots whose reader has finished. Old set numbers remain attached to replies.
    pub(super) fn return_frames(&mut self) {
        let mut returned = Vec::new();
        for receiver in self.receiver.iter_mut().chain(&mut self.retired) {
            let set = receiver.set().set;
            returned.extend(receiver.returned().into_iter().map(|slot| (set, slot)));
        }
        self.retired.retain(|receiver| receiver.has_held());
        for (set, slot) in returned {
            self.send(&ToGame::Taken { set, slot });
        }
    }

    fn replace_receiver(&mut self) {
        for (set, slot, _) in std::mem::take(&mut self.waiting) {
            self.send(&ToGame::Taken { set, slot });
        }
        let Some(mut before) = self.receiver.take() else {
            return;
        };
        let set = before.set().set;
        if matches!(before.set().store, FrameStore::Vulkan { .. }) {
            before.stop_accepting();
            if self.displayed_set != Some(set) {
                before.retire();
            }
            if before.has_held() {
                self.retired.push(before);
            }
        } else {
            for slot in before.close() {
                self.send(&ToGame::Taken { set, slot });
            }
        }
    }

    pub(super) fn open_frames(&mut self, frames: &FrameSet) -> Result<(), String> {
        self.vulkan_play |= matches!(frames.store, FrameStore::Vulkan { .. });
        if matches!(frames.store, FrameStore::File { .. }) {
            self.listener.close_shared();
        }
        self.replace_receiver();
        match self.listener.open_receiver(frames) {
            Ok(receiver) => {
                log::info!("The game's frames come {}", store_name(&frames.store));
                self.receiver = Some(receiver);
                Ok(())
            }
            Err(error) if !matches!(frames.store, FrameStore::File { .. }) => {
                if matches!(frames.store, FrameStore::Vulkan { .. }) {
                    self.listener.close_shared();
                }
                log::warn!("The game's frames will come through a file: {error}");
                self.send(&ToGame::Refused { set: frames.set });
                Ok(())
            }
            Err(error) => Err(format!("Cannot show the game: {error}")),
        }
    }

    pub(super) fn show<T>(
        &mut self,
        show: impl FnOnce(&mut dyn FrameReceiver, u32) -> Result<T, String>,
    ) -> Option<Result<T, String>> {
        let (set, slot, view) = self.waiting.pop_front()?;
        let Some(receiver) = self
            .receiver
            .as_mut()
            .filter(|receiver| receiver.set().set == set)
        else {
            self.send(&ToGame::Taken { set, slot });
            return None;
        };
        let shown = show(receiver.as_mut(), slot).and_then(|picture| {
            receiver.presented(slot)?;
            Ok(picture)
        });
        let returned = receiver.returned();
        let in_file = matches!(receiver.set().store, FrameStore::File { .. });
        let vulkan = matches!(receiver.set().store, FrameStore::Vulkan { .. });
        let size = [receiver.set().width, receiver.set().height];
        if shown.is_ok() {
            if !returned.contains(&slot) {
                self.send(&ToGame::Shown { set, slot });
            }
            self.shown += 1;
            self.sight.frame_shown(view, size);
            self.displayed_set = Some(set);
            // All prior reads of the displayed texture have been submitted. The window will
            // use the new texture from now on, while the old receiver awaits its release.
            for receiver in &mut self.retired {
                receiver.retire();
            }
        } else {
            self.failed_to_show(set, slot, in_file, vulkan);
        }
        for slot in returned {
            self.send(&ToGame::Taken { set, slot });
        }
        Some(shown)
    }

    fn failed_to_show(&mut self, set: u32, slot: u32, in_file: bool, vulkan: bool) {
        let held = self.receiver.as_mut().is_some_and(|receiver| {
            receiver.discard();
            receiver.holds(slot)
        });
        if !held {
            self.send(&ToGame::Taken { set, slot });
        }
        if !in_file {
            self.send(&ToGame::Refused { set });
            if vulkan {
                self.listener.close_shared();
                self.replace_receiver();
            } else {
                self.receiver = None;
            }
        }
    }
}
