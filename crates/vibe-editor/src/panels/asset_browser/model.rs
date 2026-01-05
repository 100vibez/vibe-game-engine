//! Filesystem scanning, filtering, and search logic for the asset browser.

#![allow(dead_code)]

use std::fs;
use std::path::Path;

use super::browser::AssetBrowser;
use super::types::{AssetEntry, AssetFilter, FlatAssetEntry};

impl AssetBrowser {
    /// Refreshes the asset list by re-scanning the directory.
    pub fn refresh(&mut self) {
        self.entries.clear();
        self.node_to_path.clear();
        self.flat_assets.clear();
        self.next_id = 1;

        if self.root_path.exists() && self.root_path.is_dir() {
            self.scan_directory(&self.root_path.clone(), 0);
        }

        // Sort entries: folders first, then alphabetically
        self.sort_entries();

        // Build flat asset list for filtering
        self.build_flat_assets();

        // Update filtered results
        self.update_filtered_results();

        log::debug!(
            "Asset browser refreshed: {} entries, {} assets from {:?}",
            self.entries.len(),
            self.flat_assets.len(),
            self.root_path
        );
    }

    /// Builds the flat asset list from the tree structure.
    pub(super) fn build_flat_assets(&mut self) {
        fn collect_assets(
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
                collect_assets(&entry.children, root, flat_assets);
            }
        }

        self.flat_assets.clear();
        let root = self.root_path.clone();
        collect_assets(&self.entries, &root, &mut self.flat_assets);
    }

    /// Recursively scans a directory and adds entries.
    pub(super) fn scan_directory(&mut self, path: &Path, depth: usize) -> Vec<AssetEntry> {
        let mut entries = Vec::new();

        let read_dir = match fs::read_dir(path) {
            Ok(rd) => rd,
            Err(e) => {
                log::warn!("Failed to read directory {:?}: {}", path, e);
                return entries;
            }
        };

        for entry in read_dir.flatten() {
            let entry_path = entry.path();

            // Skip hidden files/folders if not showing them
            if !self.show_hidden {
                if let Some(name) = entry_path.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with('.') {
                        continue;
                    }
                }
            }

            let id = self.next_id;
            self.next_id += 1;

            let mut asset_entry = AssetEntry::new(id, entry_path.clone());

            // Store mapping
            self.node_to_path.insert(id, entry_path.clone());

            // Recursively scan subdirectories
            if asset_entry.is_folder() {
                asset_entry.children = self.scan_directory(&entry_path, depth + 1);
                // Start folders as expanded at root level
                asset_entry.expanded = depth == 0;
            }

            // Only add supported asset types or folders
            if asset_entry.is_folder() || asset_entry.asset_type.is_asset() {
                entries.push(asset_entry);
            }
        }

        // Store root-level entries
        if depth == 0 {
            self.entries = entries.clone();
        }

        entries
    }

    /// Sorts entries: folders first, then alphabetically by name.
    pub(super) fn sort_entries(&mut self) {
        fn sort_recursive(entries: &mut [AssetEntry]) {
            entries.sort_by(|a, b| {
                // Folders first
                match (a.is_folder(), b.is_folder()) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                }
            });
            for entry in entries.iter_mut() {
                sort_recursive(&mut entry.children);
            }
        }
        sort_recursive(&mut self.entries);
    }

    /// Updates the filtered results based on search query and active filter.
    pub(super) fn update_filtered_results(&mut self) {
        self.filtered_results.clear();

        let query_lower = self.search_query.to_lowercase();

        for (idx, asset) in self.flat_assets.iter().enumerate() {
            // Check if asset type matches the filter
            if !self.active_filter.matches(asset.asset_type) {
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

            self.filtered_results.push(idx);
        }

        log::debug!(
            "Asset browser filter updated: {} results (query='{}', filter={:?})",
            self.filtered_results.len(),
            self.search_query,
            self.active_filter
        );
    }

    /// Returns filtered assets for display.
    pub fn filtered_assets(&self) -> Vec<&FlatAssetEntry> {
        self.filtered_results
            .iter()
            .filter_map(|&idx| self.flat_assets.get(idx))
            .collect()
    }

    /// Returns true if we are in search/filter mode (showing flat results).
    pub fn is_filtering(&self) -> bool {
        !self.search_query.is_empty() || self.active_filter != AssetFilter::All
    }

    /// Finds an entry by ID.
    pub(super) fn find_entry_by_id(&self, id: u64) -> Option<&AssetEntry> {
        fn find_recursive(entries: &[AssetEntry], id: u64) -> Option<&AssetEntry> {
            for entry in entries {
                if entry.id == id {
                    return Some(entry);
                }
                if let Some(found) = find_recursive(&entry.children, id) {
                    return Some(found);
                }
            }
            None
        }
        find_recursive(&self.entries, id)
    }

    /// Finds a mutable entry by ID.
    pub(super) fn find_entry_by_id_mut(&mut self, id: u64) -> Option<&mut AssetEntry> {
        fn find_recursive(entries: &mut [AssetEntry], id: u64) -> Option<&mut AssetEntry> {
            for entry in entries {
                if entry.id == id {
                    return Some(entry);
                }
                if let Some(found) = find_recursive(&mut entry.children, id) {
                    return Some(found);
                }
            }
            None
        }
        find_recursive(&mut self.entries, id)
    }

    /// Counts the total visible rows in tree mode.
    pub(super) fn count_visible_rows(&self) -> usize {
        fn count_recursive(entries: &[AssetEntry]) -> usize {
            let mut count = entries.len();
            for entry in entries {
                if entry.expanded {
                    count += count_recursive(&entry.children);
                }
            }
            count
        }
        count_recursive(&self.entries)
    }

    /// Finds matching ranges in text for highlighting.
    pub(super) fn find_match_ranges(text: &str, query: &str) -> Vec<(usize, usize)> {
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
}
