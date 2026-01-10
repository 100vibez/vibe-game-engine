//! Filesystem scanning, filtering, and search logic for the asset browser.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use vibe_assets::AssetRegistry;

use super::browser::AssetBrowser;
use super::types::{AssetEntry, AssetFilter, AssetType, FlatAssetEntry};

impl AssetBrowser {
    /// Refreshes the asset list by re-scanning the directory.
    ///
    /// This is the filesystem-only fallback that scans the root directory
    /// without using the asset registry. Assets populated this way will not
    /// have GUIDs assigned.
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

    /// Refreshes the asset list from the asset registry.
    ///
    /// This populates the browser with assets from the registry, maintaining
    /// a hierarchical folder structure. Each asset will have its GUID set.
    ///
    /// Unlike `refresh()` which scans the filesystem directly, this method
    /// uses the registry as the source of truth for available assets.
    ///
    /// # Arguments
    ///
    /// * `registry` - The asset registry containing all known project assets.
    pub fn refresh_from_registry(&mut self, registry: &AssetRegistry) {
        self.entries.clear();
        self.node_to_path.clear();
        self.flat_assets.clear();
        self.next_id = 1;

        // Build a tree structure from the flat registry entries
        // We need to organize assets by their directory structure
        let mut folder_map: HashMap<String, Vec<AssetEntry>> = HashMap::new();

        for entry in registry.iter() {
            let id = self.next_id;
            self.next_id += 1;

            let asset_entry = AssetEntry::from_registry_entry(
                id,
                entry.guid,
                &entry.source_path,
                entry.asset_type,
                &self.root_path,
            );

            // Store mapping for node ID -> path
            self.node_to_path.insert(id, asset_entry.path.clone());

            // Determine the parent directory for this asset
            let parent_dir = entry
                .source_path
                .rsplit_once('/')
                .map(|(parent, _)| parent.to_string())
                .unwrap_or_default();

            folder_map.entry(parent_dir).or_default().push(asset_entry);
        }

        // Build the folder hierarchy
        self.entries = self.build_folder_hierarchy(&folder_map);

        // Sort entries: folders first, then alphabetically
        self.sort_entries();

        // Build flat asset list for filtering
        self.build_flat_assets();

        // Update filtered results
        self.update_filtered_results();

        log::debug!(
            "Asset browser refreshed from registry: {} entries, {} assets from {:?}",
            self.entries.len(),
            self.flat_assets.len(),
            self.root_path
        );
    }

    /// Builds a hierarchical folder structure from the flat folder map.
    fn build_folder_hierarchy(
        &mut self,
        folder_map: &HashMap<String, Vec<AssetEntry>>,
    ) -> Vec<AssetEntry> {
        // Collect all unique folder paths
        let mut all_folders: HashSet<String> = HashSet::new();
        for folder_path in folder_map.keys() {
            if !folder_path.is_empty() {
                // Add this folder and all parent folders
                let mut current = folder_path.as_str();
                while !current.is_empty() {
                    all_folders.insert(current.to_string());
                    current = current.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
                }
            }
        }

        // Create folder entries for each unique folder
        let mut folder_entries: HashMap<String, AssetEntry> = HashMap::new();
        for folder_path in &all_folders {
            let id = self.next_id;
            self.next_id += 1;

            let full_path = self.root_path.join(folder_path);
            let name = folder_path
                .rsplit_once('/')
                .map(|(_, name)| name)
                .unwrap_or(folder_path)
                .to_string();

            let folder_entry = AssetEntry {
                id,
                path: full_path.clone(),
                name,
                asset_type: AssetType::Folder,
                expanded: false,
                children: Vec::new(),
                guid: None,
            };

            self.node_to_path.insert(id, full_path);
            folder_entries.insert(folder_path.clone(), folder_entry);
        }

        // Now build the tree by assigning children to their parent folders
        // Start with root-level items
        let mut root_entries: Vec<AssetEntry> = Vec::new();

        // Add root-level assets (those with empty parent directory)
        if let Some(root_assets) = folder_map.get("") {
            root_entries.extend(root_assets.clone());
        }

        // Process folders in sorted order (by depth, shortest first)
        let mut sorted_folders: Vec<_> = all_folders.iter().collect();
        sorted_folders.sort_by_key(|p| p.matches('/').count());

        for folder_path in sorted_folders {
            let parent_path = folder_path
                .rsplit_once('/')
                .map(|(p, _)| p.to_string())
                .unwrap_or_default();

            // Get assets for this folder
            let folder_assets = folder_map.get(folder_path).cloned().unwrap_or_default();

            if let Some(folder_entry) = folder_entries.get_mut(folder_path) {
                folder_entry.children.extend(folder_assets);
            }

            // If this is a root-level folder, add to root entries
            // Otherwise, add to parent folder
            if parent_path.is_empty() {
                if let Some(folder_entry) = folder_entries.remove(folder_path) {
                    root_entries.push(folder_entry);
                }
            } else if let Some(folder_entry) = folder_entries.remove(folder_path) {
                if let Some(parent_folder) = folder_entries.get_mut(&parent_path) {
                    parent_folder.children.push(folder_entry);
                }
            }
        }

        // Expand root-level folders by default
        for entry in &mut root_entries {
            if entry.is_folder() {
                entry.expanded = true;
            }
        }

        root_entries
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
                        guid: entry.guid,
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
