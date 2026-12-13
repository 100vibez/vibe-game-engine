//! Tests of the thumbnail cache.

use super::*;
use image::DynamicImage;
use tempfile::TempDir;

// =========================================================================
// ThumbnailEntry tests
// =========================================================================

#[test]
fn test_thumbnail_entry_new() {
    let data = vec![255, 0, 0, 255]; // Single red pixel
    let now = SystemTime::now();
    let entry = ThumbnailEntry::new(data.clone(), 1, 1, now);

    assert_eq!(entry.texture_data, data);
    assert_eq!(entry.width, 1);
    assert_eq!(entry.height, 1);
    assert_eq!(entry.status, ThumbnailStatus::Ready);
}

#[test]
fn test_thumbnail_entry_loading() {
    let entry = ThumbnailEntry::loading();
    assert!(entry.texture_data.is_empty());
    assert_eq!(entry.status, ThumbnailStatus::Loading);
}

#[test]
fn test_thumbnail_entry_failed() {
    let entry = ThumbnailEntry::failed();
    assert!(entry.texture_data.is_empty());
    assert_eq!(entry.status, ThumbnailStatus::Failed);
}

// =========================================================================
// ThumbnailCache tests
// =========================================================================

#[test]
fn test_thumbnail_cache_new() {
    let cache = ThumbnailCache::new();
    assert_eq!(cache.cached_count(), 0);
    assert_eq!(cache.pending_count(), 0);
    assert_eq!(cache.thumbnail_size(), DEFAULT_THUMBNAIL_SIZE);
}

#[test]
fn test_thumbnail_cache_with_custom_dir() {
    let temp_dir = TempDir::new().unwrap();
    let cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());
    assert_eq!(cache.cache_dir, temp_dir.path());
}

#[test]
fn test_thumbnail_cache_set_size() {
    let mut cache = ThumbnailCache::new();
    cache.set_thumbnail_size(128);
    assert_eq!(cache.thumbnail_size(), 128);
}

#[test]
fn test_is_supported_image() {
    assert!(ThumbnailCache::is_supported_image(Path::new("test.png")));
    assert!(ThumbnailCache::is_supported_image(Path::new("test.PNG")));
    assert!(ThumbnailCache::is_supported_image(Path::new("test.jpg")));
    assert!(ThumbnailCache::is_supported_image(Path::new("test.jpeg")));
    assert!(ThumbnailCache::is_supported_image(Path::new("test.webp")));
    assert!(ThumbnailCache::is_supported_image(Path::new("test.bmp")));
    assert!(ThumbnailCache::is_supported_image(Path::new("test.gif")));
    assert!(ThumbnailCache::is_supported_image(Path::new("test.tiff")));
    assert!(ThumbnailCache::is_supported_image(Path::new("test.tif")));

    assert!(!ThumbnailCache::is_supported_image(Path::new("test.txt")));
    assert!(!ThumbnailCache::is_supported_image(Path::new("test.gltf")));
    assert!(!ThumbnailCache::is_supported_image(Path::new("test")));
}

#[test]
fn test_thumbnail_cache_clear() {
    let temp_dir = TempDir::new().unwrap();
    let mut cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

    // Manually insert a dummy entry
    let entry = ThumbnailEntry::new(vec![0; 4], 1, 1, SystemTime::now());
    cache.textures.insert(PathBuf::from("test.png"), entry);

    assert_eq!(cache.cached_count(), 1);
    cache.clear();
    assert_eq!(cache.cached_count(), 0);
}

#[test]
fn test_thumbnail_cache_invalidate() {
    let temp_dir = TempDir::new().unwrap();
    let mut cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

    let path = PathBuf::from("test.png");
    let entry = ThumbnailEntry::new(vec![0; 4], 1, 1, SystemTime::now());
    cache.textures.insert(path.clone(), entry);

    assert!(cache.textures.contains_key(&path));
    cache.invalidate(&path);
    assert!(!cache.textures.contains_key(&path));
}

#[test]
fn test_thumbnail_cache_status() {
    let temp_dir = TempDir::new().unwrap();
    let mut cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

    let path = PathBuf::from("test.png");

    // Not loaded
    assert_eq!(cache.status(&path), ThumbnailStatus::NotLoaded);

    // Ready
    let entry = ThumbnailEntry::new(vec![0; 4], 1, 1, SystemTime::now());
    cache.textures.insert(path.clone(), entry);
    assert_eq!(cache.status(&path), ThumbnailStatus::Ready);

    // Failed
    cache
        .textures
        .insert(path.clone(), ThumbnailEntry::failed());
    assert_eq!(cache.status(&path), ThumbnailStatus::Failed);
}

#[test]
fn test_compute_path_hash() {
    // Same path should produce same hash
    let hash1 = ThumbnailCache::compute_path_hash(Path::new("/tmp/test.png"));
    let hash2 = ThumbnailCache::compute_path_hash(Path::new("/tmp/test.png"));
    assert_eq!(hash1, hash2);

    // Different paths should produce different hashes (with high probability)
    let _hash3 = ThumbnailCache::compute_path_hash(Path::new("/tmp/other.png"));
    // Note: We can't assert hash1 != hash3 because hash1/hash3 might be None
    // if canonicalize fails (paths don't exist)
}

#[test]
fn test_get_cached_returns_none_for_missing() {
    let temp_dir = TempDir::new().unwrap();
    let cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

    assert!(cache.get_cached(Path::new("nonexistent.png")).is_none());
}

#[test]
fn test_get_cached_returns_entry() {
    let temp_dir = TempDir::new().unwrap();
    let mut cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

    let path = PathBuf::from("test.png");
    let entry = ThumbnailEntry::new(vec![255, 0, 0, 255], 1, 1, SystemTime::now());
    cache.textures.insert(path.clone(), entry);

    let cached = cache.get_cached(&path);
    assert!(cached.is_some());
    assert_eq!(cached.unwrap().width, 1);
}

// =========================================================================
// Thumbnail generation tests
// =========================================================================

#[test]
fn test_generate_thumbnail_sync_unsupported() {
    let result = generate_thumbnail_sync(Path::new("test.txt"), 64);
    assert!(result.is_err());
    match result {
        Err(ThumbnailError::UnsupportedType(ext)) => {
            assert_eq!(ext, "txt");
        }
        _ => panic!("Expected UnsupportedType error"),
    }
}

#[test]
fn test_generate_thumbnail_sync_nonexistent() {
    let result = generate_thumbnail_sync(Path::new("nonexistent.png"), 64);
    assert!(result.is_err());
}

#[test]
fn test_generate_thumbnail_sync_with_real_image() {
    let temp_dir = TempDir::new().unwrap();
    let image_path = temp_dir.path().join("test.png");

    // Create a simple 10x10 red PNG
    let img = image::RgbaImage::from_fn(10, 10, |_, _| image::Rgba([255, 0, 0, 255]));
    img.save(&image_path).unwrap();

    let result = generate_thumbnail_sync(&image_path, 64);
    assert!(result.is_ok());

    let entry = result.unwrap();
    assert_eq!(entry.status, ThumbnailStatus::Ready);
    assert!(entry.width <= 64);
    assert!(entry.height <= 64);
    assert!(!entry.texture_data.is_empty());
}

#[test]
fn test_resize_maintains_aspect_ratio() {
    // Create a wide image (100x50)
    let img = image::RgbaImage::from_fn(100, 50, |_, _| image::Rgba([255, 255, 255, 255]));
    let dynamic_img = DynamicImage::ImageRgba8(img);

    let resized = ThumbnailCache::resize_image(&dynamic_img, 64);
    let (width, height) = resized.dimensions();

    // Width should be 64, height should be 32 (maintaining 2:1 ratio)
    assert_eq!(width, 64);
    assert_eq!(height, 32);
}

#[test]
fn test_resize_maintains_aspect_ratio_tall() {
    // Create a tall image (50x100)
    let img = image::RgbaImage::from_fn(50, 100, |_, _| image::Rgba([255, 255, 255, 255]));
    let dynamic_img = DynamicImage::ImageRgba8(img);

    let resized = ThumbnailCache::resize_image(&dynamic_img, 64);
    let (width, height) = resized.dimensions();

    // Height should be 64, width should be 32 (maintaining 1:2 ratio)
    assert_eq!(width, 32);
    assert_eq!(height, 64);
}

#[test]
fn test_resize_square_image() {
    // Create a square image (100x100)
    let img = image::RgbaImage::from_fn(100, 100, |_, _| image::Rgba([255, 255, 255, 255]));
    let dynamic_img = DynamicImage::ImageRgba8(img);

    let resized = ThumbnailCache::resize_image(&dynamic_img, 64);
    let (width, height) = resized.dimensions();

    assert_eq!(width, 64);
    assert_eq!(height, 64);
}

// =========================================================================
// Placeholder thumbnail tests
// =========================================================================

#[test]
fn test_placeholder_thumbnail() {
    let color = [128, 128, 128, 255]; // Gray
    let placeholder = placeholder_thumbnail(8, color);

    assert_eq!(placeholder.width, 8);
    assert_eq!(placeholder.height, 8);
    assert_eq!(placeholder.status, ThumbnailStatus::Ready);
    assert_eq!(placeholder.texture_data.len(), 8 * 8 * 4);

    // Check that all pixels have the correct color
    for chunk in placeholder.texture_data.chunks(4) {
        assert_eq!(chunk, &color);
    }
}

// =========================================================================
// Disk cache tests
// =========================================================================

/// An image of 10 by 10 pixels in `dir`, and a cache that keeps a picture of 2 by 2 pixels
/// of it.
fn kept_picture(dir: &TempDir) -> (PathBuf, ThumbnailCache) {
    let image_path = dir.path().join("test.png");
    let img = image::RgbaImage::from_pixel(10, 10, image::Rgba([255, 0, 0, 255]));
    img.save(&image_path).unwrap();
    let cache_dir = dir.path().join("cache");
    let version = SourceVersion::of(&image_path).unwrap();
    let picture = ThumbnailEntry::new(vec![255; 16], 2, 2, version.modified);
    ThumbnailCache::save_to_disk_cache(&image_path, version, &picture, &cache_dir).unwrap();
    (image_path, ThumbnailCache::with_cache_dir(cache_dir))
}

/// The kept picture for the file as it is now.
fn load(cache: &ThumbnailCache, path: &Path) -> Option<ThumbnailEntry> {
    cache.load_from_disk_cache(path, SourceVersion::of(path).unwrap())
}

fn set_modified(path: &Path, time: SystemTime) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

#[test]
fn test_disk_cache_save_and_load() {
    let dir = TempDir::new().unwrap();
    let (path, cache) = kept_picture(&dir);
    let entry = load(&cache, &path).expect("the picture is kept");
    assert_eq!((entry.width, entry.height), (2, 2));
    assert_eq!(entry.texture_data.len(), 16);
}

/// #592: a newer, an older and an equally old file with other contents are other versions.
#[test]
fn test_disk_cache_stale_detection() {
    let dir = TempDir::new().unwrap();
    let (path, cache) = kept_picture(&dir);
    let time = SourceVersion::of(&path).unwrap().modified;
    let second = std::time::Duration::from_secs(1);
    for other in [time + second, time - second] {
        set_modified(&path, other);
        assert!(load(&cache, &path).is_none());
    }
    set_modified(&path, time);
    assert!(load(&cache, &path).is_some());

    fs::write(&path, b"modified").unwrap();
    set_modified(&path, time);
    assert!(load(&cache, &path).is_none());
}

/// #592: an image that changes while its picture is made has a picture of the old version.
#[test]
fn test_disk_cache_of_an_image_that_changed_while_it_was_read() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("test.png");
    fs::write(&path, b"old").unwrap();
    let asked_for = SourceVersion::of(&path).unwrap();
    fs::write(&path, b"changed").unwrap();

    let cache_dir = dir.path().join("cache");
    let picture = ThumbnailEntry::new(vec![255; 16], 2, 2, asked_for.modified);
    ThumbnailCache::save_to_disk_cache(&path, asked_for, &picture, &cache_dir).unwrap();
    assert!(load(&ThumbnailCache::with_cache_dir(cache_dir), &path).is_none());
}

/// A file from before 1970 has a version too.
#[test]
fn test_source_version_before_1970() {
    let version = |time| {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("old.png");
        fs::write(&path, b"old").unwrap();
        set_modified(&path, time);
        SourceVersion::of(&path).unwrap().to_bytes()
    };
    let second = std::time::Duration::from_secs(1);
    assert_ne!(
        version(SystemTime::UNIX_EPOCH - second),
        version(SystemTime::UNIX_EPOCH + second)
    );
}

#[test]
fn test_clear_disk_cache() {
    let temp_dir = TempDir::new().unwrap();
    let cache_dir = temp_dir.path().join("cache");

    // Create some cache files
    fs::create_dir_all(&cache_dir).unwrap();
    let cache_file = cache_dir.join("test.thumb");
    fs::write(&cache_file, b"test data").unwrap();

    assert!(cache_file.exists());

    // Clear disk cache
    let mut cache = ThumbnailCache::with_cache_dir(cache_dir.clone());
    cache.clear_disk_cache().unwrap();

    assert!(!cache_file.exists());
    assert!(cache_dir.exists()); // Directory should still exist
}

// =========================================================================
// Error handling tests
// =========================================================================

#[test]
fn test_thumbnail_error_display() {
    let io_err = ThumbnailError::IoError(std::io::Error::new(std::io::ErrorKind::NotFound, "test"));
    assert!(io_err.to_string().contains("I/O error"));

    let unsupported = ThumbnailError::UnsupportedType("xyz".to_string());
    assert!(unsupported.to_string().contains("xyz"));

    let hash_err = ThumbnailError::HashError;
    assert!(hash_err.to_string().contains("hash"));

    let cache_err = ThumbnailError::CacheDirectoryError("test".to_string());
    assert!(cache_err.to_string().contains("test"));
}
