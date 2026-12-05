//! Tests of the thumbnail cache.

use super::*;
use image::DynamicImage;
use std::io::Write;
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

#[test]
fn test_disk_cache_save_and_load() {
    let temp_dir = TempDir::new().unwrap();
    let cache_dir = temp_dir.path().join("cache");
    let image_path = temp_dir.path().join("test.png");

    // Create a test image
    let img = image::RgbaImage::from_fn(10, 10, |_, _| image::Rgba([255, 0, 0, 255]));
    img.save(&image_path).unwrap();

    // Save to disk cache - 2x2 red RGBA pixels = 16 bytes
    let texture_data = vec![
        255, 0, 0, 255, // pixel 1
        255, 0, 0, 255, // pixel 2
        255, 0, 0, 255, // pixel 3
        255, 0, 0, 255, // pixel 4
    ];
    ThumbnailCache::save_to_disk_cache(&image_path, &texture_data, 2, 2, &cache_dir).unwrap();

    // Create a cache and try to load
    let cache = ThumbnailCache::with_cache_dir(cache_dir);
    let modified = fs::metadata(&image_path).unwrap().modified().unwrap();
    let loaded = cache.load_from_disk_cache(&image_path, modified);

    assert!(loaded.is_some());
    let entry = loaded.unwrap();
    assert_eq!(entry.width, 2);
    assert_eq!(entry.height, 2);
    assert_eq!(entry.texture_data.len(), 16);
}

#[test]
fn test_disk_cache_stale_detection() {
    let temp_dir = TempDir::new().unwrap();
    let cache_dir = temp_dir.path().join("cache");
    let image_path = temp_dir.path().join("test.png");

    // Create a test image
    let img = image::RgbaImage::from_fn(10, 10, |_, _| image::Rgba([255, 0, 0, 255]));
    img.save(&image_path).unwrap();

    // Save to disk cache - 2x2 red RGBA pixels = 16 bytes
    let texture_data = vec![
        255, 0, 0, 255, // pixel 1
        255, 0, 0, 255, // pixel 2
        255, 0, 0, 255, // pixel 3
        255, 0, 0, 255, // pixel 4
    ];
    ThumbnailCache::save_to_disk_cache(&image_path, &texture_data, 2, 2, &cache_dir).unwrap();

    // Wait a bit and modify the source file
    std::thread::sleep(std::time::Duration::from_millis(100));
    let mut file = fs::File::create(&image_path).unwrap();
    file.write_all(b"modified").unwrap();

    // Cache should be detected as stale
    let cache = ThumbnailCache::with_cache_dir(cache_dir);
    let modified = fs::metadata(&image_path).unwrap().modified().unwrap();
    let loaded = cache.load_from_disk_cache(&image_path, modified);

    assert!(loaded.is_none());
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
