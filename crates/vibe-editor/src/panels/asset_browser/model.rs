//! Asset browser data model and filesystem operations.
//!
//! This module handles:
//! - Filesystem scanning and directory traversal
//! - Asset filtering and search
//! - Flat asset list generation for search results

use std::fs;
use std::path::{Path, PathBuf};

use super::types::{AssetEntry, AssetFilter, FlatAssetEntry};

/// Scans a directory recursively and returns asset entries.
///
/// # Arguments
/// * `path` - The directory path to scan
/// * `show_hidden` - Whether to include hidden files/folders
/// * `node_id_counter` - Mutable counter for generating unique node IDs
/// * `node_to_path` - Mutable map to store node ID to path mappings
/// * `depth` - Current recursion depth (0 for root)
///
/// # Returns
/// A vector of asset entries found in the directory.
pub fn scan_directory(
    path: &Path,
    show_hidden: bool,
    node_id_counter: &mut u64,
    node_to_path: &mut std::collections::HashMap<u64, PathBuf>,
    depth: usize,
) -> Vec<AssetEntry> {
    let mut entries = Vec::new();

    let read_dir = match fs::read_dir(path) {
        Ok(rd) => rd,
        Err(e) => {
            log::warn!("Failed to read directory {path:?}: {e}");
            return entries;
        }
    };

    for entry in read_dir.flatten() {
        let entry_path = entry.path();

        // Skip hidden files/folders if not showing them
        if !show_hidden {
            if let Some(name) = entry_path.file_name().and_then(|n| n.to_str()) {
                if name.starts_with('.') {
                    continue;
                }
            }
        }

        let id = *node_id_counter;
        *node_id_counter += 1;

        let mut asset_entry = AssetEntry::new(id, entry_path.clone());

        // Store mapping
        node_to_path.insert(id, entry_path.clone());

        // Recursively scan subdirectories
        if asset_entry.is_folder() {
            asset_entry.children = scan_directory(
                &entry_path,
                show_hidden,
                node_id_counter,
                node_to_path,
                depth + 1,
            );
            // Start folders as expanded at root level
            asset_entry.expanded = depth == 0;
        }

        // Only add supported asset types or folders
        if asset_entry.is_folder() || asset_entry.asset_type.is_asset() {
            entries.push(asset_entry);
        }
    }

    entries
}

/// Sorts entries: folders first, then alphabetically by name.
pub fn sort_entries(entries: &mut [AssetEntry]) {
    entries.sort_by(|a, b| {
        // Folders first
        match (a.is_folder(), b.is_folder()) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    });
    for entry in entries.iter_mut() {
        sort_entries(&mut entry.children);
    }
}

/// Builds a flat list of all assets (non-folders) from the tree structure.
///
/// # Arguments
/// * `entries` - The tree of asset entries
/// * `root` - The root path for computing relative paths
///
/// # Returns
/// A flat vector of all non-folder assets with their relative paths.
pub fn build_flat_assets(entries: &[AssetEntry], root: &Path) -> Vec<FlatAssetEntry> {
    let mut flat_assets = Vec::new();
    collect_assets_recursive(entries, root, &mut flat_assets);
    flat_assets
}

fn collect_assets_recursive(
    entries: &[AssetEntry],
    root: &Path,
    flat_assets: &mut Vec<FlatAssetEntry>,
) {
    for entry in entries {
        if !entry.is_folder() {
            flat_assets.push(FlatAssetEntry {
                id: entry.id,
                path: entry.path.clone(),
                name: entry.name.clone(),
                relative_path: entry.relative_path(root),
                asset_type: entry.asset_type,
            });
        }
        collect_assets_recursive(&entry.children, root, flat_assets);
    }
}

/// Filters assets based on search query and asset type filter.
///
/// # Arguments
/// * `flat_assets` - The flat list of all assets
/// * `search_query` - The search query string (case-insensitive)
/// * `active_filter` - The asset type filter to apply
///
/// # Returns
/// Indices into `flat_assets` that match the filter criteria.
pub fn filter_assets(
    flat_assets: &[FlatAssetEntry],
    search_query: &str,
    active_filter: AssetFilter,
) -> Vec<usize> {
    let query_lower = search_query.to_lowercase();
    let mut results = Vec::new();

    for (idx, asset) in flat_assets.iter().enumerate() {
        // Check if asset type matches the filter
        if !active_filter.matches(asset.asset_type) {
            continue;
        }

        // Check if name or path matches the search query
        if !query_lower.is_empty() {
            let name_matches = asset.name.to_lowercase().contains(&query_lower);
            let path_matches = asset.relative_path.to_lowercase().contains(&query_lower);
            if !name_matches && !path_matches {
                continue;
            }
        }

        results.push(idx);
    }

    results
}

/// Finds an entry by ID in the entry tree.
pub fn find_entry_by_id(entries: &[AssetEntry], id: u64) -> Option<&AssetEntry> {
    for entry in entries {
        if entry.id == id {
            return Some(entry);
        }
        if let Some(found) = find_entry_by_id(&entry.children, id) {
            return Some(found);
        }
    }
    None
}

/// Finds a mutable entry by ID in the entry tree.
pub fn find_entry_by_id_mut(entries: &mut [AssetEntry], id: u64) -> Option<&mut AssetEntry> {
    for entry in entries {
        if entry.id == id {
            return Some(entry);
        }
        if let Some(found) = find_entry_by_id_mut(&mut entry.children, id) {
            return Some(found);
        }
    }
    None
}

/// Counts the total visible rows in tree mode.
pub fn count_visible_rows(entries: &[AssetEntry]) -> usize {
    let mut count = entries.len();
    for entry in entries {
        if entry.expanded {
            count += count_visible_rows(&entry.children);
        }
    }
    count
}

/// Expands all folders in the entry tree.
pub fn expand_all(entries: &mut [AssetEntry]) {
    for entry in entries {
        if entry.is_folder() {
            entry.expanded = true;
            expand_all(&mut entry.children);
        }
    }
}

/// Collapses all folders in the entry tree.
pub fn collapse_all(entries: &mut [AssetEntry]) {
    for entry in entries {
        if entry.is_folder() {
            entry.expanded = false;
            collapse_all(&mut entry.children);
        }
    }
}

/// Finds matching ranges in text for highlighting.
///
/// # Arguments
/// * `text` - The text to search in
/// * `query` - The search query (case-insensitive)
///
/// # Returns
/// A vector of (start, end) byte ranges for each match.
pub fn find_match_ranges(text: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }

    let text_lower = text.to_lowercase();
    let query_lower = query.to_lowercase();
    let mut ranges = Vec::new();
    let mut start = 0;

    while let Some(pos) = text_lower[start..].find(&query_lower) {
        let match_start = start + pos;
        let match_end = match_start + query.len();
        ranges.push((match_start, match_end));
        start = match_end;
    }

    ranges
}

/// Calculates the estimated content width based on entries.
///
/// # Arguments
/// * `entries` - The tree of asset entries
/// * `indent` - Indentation per level in pixels
///
/// # Returns
/// The estimated maximum content width in pixels.
pub fn calculate_tree_content_width(entries: &[AssetEntry], indent: f32) -> f32 {
    // Estimate char width for font size 12
    let char_width = 7.0;

    fn calc_max_width(entries: &[AssetEntry], depth: usize, indent: f32, char_width: f32) -> f32 {
        let mut max_w = 0.0f32;
        for entry in entries {
            let indent_width = depth as f32 * indent;
            let name_width = entry.name.len() as f32 * char_width;
            let row_width = indent_width + 24.0 + name_width + 20.0; // icon + padding
            max_w = max_w.max(row_width);

            if entry.expanded && !entry.children.is_empty() {
                let child_max = calc_max_width(&entry.children, depth + 1, indent, char_width);
                max_w = max_w.max(child_max);
            }
        }
        max_w
    }

    calc_max_width(entries, 0, indent, char_width).max(100.0)
}

/// Calculates the estimated content width for filtered (flat) view.
///
/// # Arguments
/// * `filtered_results` - Indices into flat_assets that are visible
/// * `flat_assets` - The flat list of all assets
///
/// # Returns
/// The estimated maximum content width in pixels.
pub fn calculate_filtered_content_width(
    filtered_results: &[usize],
    flat_assets: &[FlatAssetEntry],
) -> f32 {
    // Estimate char width for font size 12
    let char_width = 7.0;
    let icon_space = 24.0; // icon + padding

    let max_len = filtered_results
        .iter()
        .filter_map(|&idx| flat_assets.get(idx))
        .map(|a| a.relative_path.len())
        .max()
        .unwrap_or(20);

    icon_space + (max_len as f32 * char_width) + 20.0
}

#[cfg(test)]
mod tests {
    use super::super::types::AssetType;
    use super::*;

    #[test]
    fn test_find_match_ranges_empty_query() {
        let ranges = find_match_ranges("hello world", "");
        assert!(ranges.is_empty());
    }

    #[test]
    fn test_find_match_ranges_no_match() {
        let ranges = find_match_ranges("hello world", "xyz");
        assert!(ranges.is_empty());
    }

    #[test]
    fn test_find_match_ranges_single_match() {
        let ranges = find_match_ranges("hello world", "world");
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], (6, 11));
    }

    #[test]
    fn test_find_match_ranges_multiple_matches() {
        let ranges = find_match_ranges("test_test_test", "test");
        assert_eq!(ranges.len(), 3);
        assert_eq!(ranges[0], (0, 4));
        assert_eq!(ranges[1], (5, 9));
        assert_eq!(ranges[2], (10, 14));
    }

    #[test]
    fn test_find_match_ranges_case_insensitive() {
        let ranges = find_match_ranges("Hello World", "hello");
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], (0, 5));
    }

    #[test]
    fn test_filter_assets_all() {
        let assets = vec![
            FlatAssetEntry {
                id: 1,
                path: PathBuf::from("/test/model.gltf"),
                name: "model.gltf".to_string(),
                relative_path: "model.gltf".to_string(),
                asset_type: AssetType::Gltf,
            },
            FlatAssetEntry {
                id: 2,
                path: PathBuf::from("/test/texture.png"),
                name: "texture.png".to_string(),
                relative_path: "texture.png".to_string(),
                asset_type: AssetType::Png,
            },
        ];

        let results = filter_assets(&assets, "", AssetFilter::All);
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_filter_assets_by_type() {
        let assets = vec![
            FlatAssetEntry {
                id: 1,
                path: PathBuf::from("/test/model.gltf"),
                name: "model.gltf".to_string(),
                relative_path: "model.gltf".to_string(),
                asset_type: AssetType::Gltf,
            },
            FlatAssetEntry {
                id: 2,
                path: PathBuf::from("/test/texture.png"),
                name: "texture.png".to_string(),
                relative_path: "texture.png".to_string(),
                asset_type: AssetType::Png,
            },
        ];

        let results = filter_assets(&assets, "", AssetFilter::Meshes);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0], 0);
    }

    #[test]
    fn test_filter_assets_by_search() {
        let assets = vec![
            FlatAssetEntry {
                id: 1,
                path: PathBuf::from("/test/player_model.gltf"),
                name: "player_model.gltf".to_string(),
                relative_path: "player_model.gltf".to_string(),
                asset_type: AssetType::Gltf,
            },
            FlatAssetEntry {
                id: 2,
                path: PathBuf::from("/test/enemy_model.gltf"),
                name: "enemy_model.gltf".to_string(),
                relative_path: "enemy_model.gltf".to_string(),
                asset_type: AssetType::Gltf,
            },
        ];

        let results = filter_assets(&assets, "player", AssetFilter::All);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0], 0);
    }

    #[test]
    fn test_count_visible_rows_empty() {
        let entries: Vec<AssetEntry> = Vec::new();
        assert_eq!(count_visible_rows(&entries), 0);
    }

    #[test]
    fn test_count_visible_rows_flat() {
        let entries = vec![
            AssetEntry::new(1, PathBuf::from("/test/a.gltf")),
            AssetEntry::new(2, PathBuf::from("/test/b.gltf")),
        ];
        assert_eq!(count_visible_rows(&entries), 2);
    }
}
