//! Asset browser event handling and drag-drop operations.

use std::path::PathBuf;

use crate::commands::{AddAssetToSceneCommand, DroppedAssetKind};
use crate::panels::{AssetBrowser, AssetBrowserEvent, AssetType};
use crate::picking;

use super::super::EditorApp;

impl EditorApp {
    /// Handles asset browser events.
    ///
    /// This should be called in the update loop to process asset browser interactions.
    pub(crate) fn handle_asset_browser_events(&mut self) {
        let asset_browser_handle = match self.asset_browser {
            Some(handle) => handle,
            None => return,
        };

        // Take events from the asset browser
        let events = if let Some(browser) = self.ui.get_mut::<AssetBrowser>(asset_browser_handle) {
            browser.take_events()
        } else {
            return;
        };

        // Process events
        for event in events {
            match event {
                AssetBrowserEvent::Selected(ref path, asset_type) => {
                    log::info!("Asset selected: {path:?} ({asset_type:?})");
                    // Store the selected asset path for inspector display
                    self.selected_asset_path = Some(path.clone());
                    // Clear entity selection - asset and entity selection are mutually exclusive
                    self.inspected_entity = None;
                    // Sync inspector to show asset info
                    self.sync_inspector_panel();
                }
                AssetBrowserEvent::Opened(path, asset_type) => {
                    self.handle_asset_opened(path, asset_type);
                }
                AssetBrowserEvent::FolderExpanded(path) => {
                    log::debug!("Folder expanded: {path:?}");
                }
                AssetBrowserEvent::FolderCollapsed(path) => {
                    log::debug!("Folder collapsed: {path:?}");
                }
                AssetBrowserEvent::SearchChanged(query) => {
                    log::debug!("Asset search: {query}");
                }
                AssetBrowserEvent::FilterChanged(filter) => {
                    log::debug!("Asset filter changed: {filter:?}");
                }
                AssetBrowserEvent::DragStart { path, asset_type } => {
                    log::debug!("Asset drag started: {path:?} ({asset_type:?})");
                }
                AssetBrowserEvent::DragMove {
                    path,
                    asset_type,
                    position,
                } => {
                    // Could show drop zone feedback here
                    log::trace!(
                        "Asset drag move: {:?} ({:?}) at {:?}",
                        path,
                        asset_type,
                        position
                    );
                }
                AssetBrowserEvent::DragEnd {
                    path,
                    asset_type,
                    position,
                } => {
                    log::info!(
                        "Asset drag ended: {:?} ({:?}) at {:?}",
                        path,
                        asset_type,
                        position
                    );
                    // Check if dropped on viewport and create entity
                    self.handle_asset_drop_on_viewport(path, asset_type, position);
                }
                AssetBrowserEvent::DragCancelled => {
                    log::debug!("Asset drag cancelled");
                }
                AssetBrowserEvent::ContextMenu {
                    path,
                    asset_type,
                    position,
                } => {
                    log::info!(
                        "Asset context menu requested: {:?} ({:?}) at {:?}",
                        path,
                        asset_type,
                        position
                    );
                    self.show_asset_context_menu(path, asset_type, position);
                }
            }
        }
    }

    /// Shows the asset context menu at the given position.
    ///
    /// This displays a popup menu with options like Reimport, Show in Finder, and Copy Path.
    fn show_asset_context_menu(
        &mut self,
        path: PathBuf,
        _asset_type: AssetType,
        position: glam::Vec2,
    ) {
        let _ = self; // Reserved for future context menu state management
                      // For now, log the actions. In the future, this would show an actual popup menu.
                      // The context menu system would need to be integrated with the UI framework.
        log::info!(
            "Context menu for asset: {} at ({}, {})",
            path.display(),
            position.x,
            position.y
        );

        // Store context menu state for rendering
        // TODO: Integrate with editor's context menu system when available
        // For now, log what options would be available:
        log::info!("  - Reimport (stub)");
        log::info!("  - Show in Finder");
        log::info!("  - Copy Path");
    }

    /// Handles asset double-click/open events.
    ///
    /// Uses the unified `open_scene()` method from `scene_ops` to ensure
    /// scenes are properly added to `SceneManager` and tabs are created.
    fn handle_asset_opened(&mut self, path: PathBuf, asset_type: AssetType) {
        log::info!("Asset opened: {:?} ({:?})", path, asset_type);
        // Handle double-click based on asset type
        match asset_type {
            AssetType::VibeScene => {
                let path_str = path.to_string_lossy().to_string();
                log::info!("Loading scene from double-click: {}", path_str);
                // Use unified open_scene() which adds to SceneManager and creates tabs
                self.open_scene(&path_str);
            }
            _ => {
                log::debug!("Double-click not handled for asset type: {:?}", asset_type);
            }
        }
    }

    /// Polls the thumbnail cache for background thumbnail loading.
    ///
    /// This should be called each frame to process completed thumbnail generations
    /// and transfer ready thumbnails to the asset browser widget.
    pub(crate) fn poll_thumbnail_cache(&mut self) {
        let asset_browser_handle = match self.asset_browser {
            Some(handle) => handle,
            None => return,
        };

        // First, request thumbnails for any images that need them
        let paths_needing_thumbnails =
            if let Some(browser) = self.ui.get::<AssetBrowser>(asset_browser_handle) {
                browser.get_image_paths_needing_thumbnails()
            } else {
                Vec::new()
            };

        for path in paths_needing_thumbnails {
            self.thumbnail_cache.request_thumbnail(&path);
        }

        // Request thumbnails for mesh files that need them
        let mesh_paths_needing_thumbnails =
            if let Some(browser) = self.ui.get::<AssetBrowser>(asset_browser_handle) {
                browser.get_mesh_paths_needing_thumbnails()
            } else {
                Vec::new()
            };

        for path in mesh_paths_needing_thumbnails {
            self.thumbnail_cache.request_mesh_thumbnail(&path);
        }

        // Poll for ready image thumbnails (from background thread)
        let ready_thumbnails = self.thumbnail_cache.poll();

        // Generate mesh thumbnails on main thread (GPU-based, limited per frame)
        let mesh_thumbnails = if let Some(render_state) = &self.render_state {
            self.thumbnail_cache.generate_pending_mesh_thumbnails(
                &render_state.device,
                &render_state.queue,
                1, // Max 1 mesh thumbnail per frame to avoid stuttering
            )
        } else {
            Vec::new()
        };

        // Get any mesh thumbnails loaded from disk cache
        let cached_mesh_thumbnails = self.thumbnail_cache.get_ready_mesh_thumbnails();

        // Combine all ready thumbnails
        let all_ready: Vec<_> = ready_thumbnails
            .into_iter()
            .chain(mesh_thumbnails)
            .chain(cached_mesh_thumbnails)
            .collect();

        // Transfer ready thumbnails to the asset browser widget
        if !all_ready.is_empty() {
            if let Some(browser) = self.ui.get_mut::<AssetBrowser>(asset_browser_handle) {
                for (path, entry) in all_ready {
                    if entry.status == crate::thumbnails::ThumbnailStatus::Ready {
                        // Only set if not already set (avoid duplicate work)
                        if !browser.has_thumbnail(&path) {
                            browser.set_thumbnail(
                                path,
                                entry.width,
                                entry.height,
                                entry.texture_data,
                            );
                        }
                    }
                }
            }
        }
    }

    /// Refreshes the asset browser to re-scan the current directory.
    ///
    /// This should be called after saving files to the project directory
    /// so that newly created assets appear in the browser.
    pub(crate) fn refresh_asset_browser(&mut self) {
        let asset_browser_handle = match self.asset_browser {
            Some(handle) => handle,
            None => return,
        };

        if let Some(browser) = self.ui.get_mut::<AssetBrowser>(asset_browser_handle) {
            browser.refresh();
            log::debug!("Asset browser refreshed");
        }
    }

    /// Handles an asset being dropped on the viewport.
    ///
    /// Behavior by asset type:
    /// - Scene files: Loads the scene (replaces current scene)
    /// - GLTF/GLB: Creates entity with Mesh component (placeholder until mesh loading)
    /// - PNG/JPG: Not supported for 3D viewport drops
    fn handle_asset_drop_on_viewport(
        &mut self,
        path: PathBuf,
        asset_type: AssetType,
        screen_position: glam::Vec2,
    ) {
        // Check if a project is loaded
        if self.current_project.is_none() {
            log::warn!("Cannot drop asset: no project loaded");
            return;
        }

        // Check if drop position is within the viewport
        if !self.is_point_in_viewport(screen_position) {
            log::debug!("Asset dropped outside viewport, ignoring");
            return;
        }

        match asset_type {
            // Scene files: Load the scene using unified open_scene()
            AssetType::VibeScene => {
                let path_str = path.to_string_lossy().to_string();
                log::info!("Loading scene from drop: {}", path_str);
                // Use unified open_scene() which adds to SceneManager and creates tabs
                self.open_scene(&path_str);
            }

            // 3D meshes: Create entity (placeholder for now)
            AssetType::Gltf | AssetType::Glb => {
                // Check if we have an active scene
                if self.active_scene().is_none() {
                    log::warn!(
                        "Cannot drop mesh: no scene loaded. Press 'T' or drop a scene file first."
                    );
                    return;
                }

                let world_position = self.screen_to_world_position(screen_position);
                log::info!("Dropping mesh {:?} at {:?}", path, world_position);

                let command = Box::new(AddAssetToSceneCommand::new(
                    path.clone(),
                    DroppedAssetKind::Mesh,
                    world_position,
                ));

                if self.execute_command(command) {
                    self.sync_hierarchy_tree();
                    self.sync_inspector_panel();
                    log::info!("Created mesh entity from: {:?}", path);
                } else {
                    log::error!("Failed to create mesh entity from: {:?}", path);
                }
            }

            // Textures: Not useful in 3D viewport
            AssetType::Png | AssetType::Jpg => {
                log::debug!("Texture drops not supported in 3D viewport");
            }

            // Other types: Not droppable
            _ => {
                log::debug!("Asset type {:?} cannot be dropped to viewport", asset_type);
            }
        }
    }

    /// Converts a screen position to a world position for entity placement.
    ///
    /// This casts a ray from the camera through the screen point and intersects it
    /// with the ground plane (Y=0). If the ray doesn't hit the ground plane (camera
    /// looking up), it places the entity at a fixed distance from the camera.
    fn screen_to_world_position(&self, screen_pos: glam::Vec2) -> [f32; 3] {
        // Get viewport bounds
        let viewport_bounds = match self.find_viewport_bounds() {
            Some(bounds) => bounds,
            None => return [0.0, 0.0, 0.0],
        };

        // Calculate position relative to viewport
        let viewport_x = screen_pos.x - viewport_bounds.x;
        let viewport_y = screen_pos.y - viewport_bounds.y;

        // Get view-projection matrix from camera
        let (view_proj, camera_pos) = match &self.viewport {
            Some(viewport) => {
                let aspect = viewport_bounds.width / viewport_bounds.height.max(1.0);
                (
                    viewport.camera().view_projection_matrix(aspect),
                    viewport.camera().position(),
                )
            }
            None => return [0.0, 0.0, 0.0],
        };

        // Create ray from screen position
        let ray = picking::screen_to_ray(
            viewport_x,
            viewport_y,
            viewport_bounds.width,
            viewport_bounds.height,
            view_proj,
        );

        // Try to intersect with the ground plane (Y = 0)
        // Ray-plane intersection: t = (plane_d - dot(plane_n, ray_origin)) / dot(plane_n, ray_dir)
        let plane_normal = glam::Vec3::Y;
        let plane_d = 0.0; // Y = 0 plane

        let denom = plane_normal.dot(ray.direction);
        if denom.abs() > 1e-6 {
            let t = (plane_d - plane_normal.dot(ray.origin)) / denom;
            if t > 0.0 && t < 100.0 {
                // Reasonable range
                let hit_point = ray.origin + ray.direction * t;
                return [hit_point.x, hit_point.y, hit_point.z];
            }
        }

        // Fallback: place at a fixed distance in front of the camera
        let default_distance = 5.0;
        let position = camera_pos + ray.direction.normalize() * default_distance;
        [position.x, position.y, position.z]
    }
}
