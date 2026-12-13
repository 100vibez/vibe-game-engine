//! The background thread that makes the thumbnails of pictures.

use std::sync::mpsc::{Receiver, Sender};

use image::{DynamicImage, GenericImageView};

use super::{ThumbnailCache, ThumbnailEntry, ThumbnailMessage, ThumbnailRequest, ThumbnailResult};

impl ThumbnailCache {
    /// Background worker thread for thumbnail generation.
    pub(super) fn background_worker(
        receiver: Receiver<ThumbnailRequest>,
        sender: Sender<ThumbnailMessage>,
    ) {
        while let Ok(request) = receiver.recv() {
            let result = Self::generate_thumbnail(&request);

            let message = match result {
                Ok(entry) => ThumbnailMessage::Ready {
                    path: request.path,
                    entry,
                },
                Err(e) => {
                    log::warn!("Thumbnail generation error for {:?}: {}", request.path, e);
                    ThumbnailMessage::Failed { path: request.path }
                }
            };

            if sender.send(message).is_err() {
                // Main thread has shut down
                break;
            }
        }
    }

    /// Generates a thumbnail for the given image file.
    fn generate_thumbnail(request: &ThumbnailRequest) -> ThumbnailResult<ThumbnailEntry> {
        let (path, version) = (&request.path, request.version);
        // Load the source image
        let img = image::open(path)?;

        // Resize to thumbnail size (maintaining aspect ratio)
        let thumbnail = Self::resize_image(&img, request.size);
        let (width, height) = thumbnail.dimensions();

        // Convert to RGBA8
        let rgba = thumbnail.to_rgba8();
        let texture_data = rgba.into_raw();

        // Save to disk cache
        let entry = ThumbnailEntry::new(texture_data, width, height, version.modified);
        if let Err(e) = Self::save_to_disk_cache(path, version, &entry, &request.cache_dir) {
            log::warn!("Failed to save thumbnail to disk cache: {}", e);
        }
        Ok(entry)
    }

    /// Resizes an image to fit within the given size while maintaining aspect ratio.
    pub(super) fn resize_image(img: &DynamicImage, max_size: u32) -> DynamicImage {
        let (orig_width, orig_height) = img.dimensions();

        // Calculate new dimensions maintaining aspect ratio
        let (new_width, new_height) = if orig_width > orig_height {
            let ratio = max_size as f32 / orig_width as f32;
            (max_size, (orig_height as f32 * ratio).round() as u32)
        } else {
            let ratio = max_size as f32 / orig_height as f32;
            ((orig_width as f32 * ratio).round() as u32, max_size)
        };

        // Ensure minimum size of 1
        let new_width = new_width.max(1);
        let new_height = new_height.max(1);

        img.resize(new_width, new_height, image::imageops::FilterType::Triangle)
    }
}
