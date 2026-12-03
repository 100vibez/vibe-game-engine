//! Hierarchy tree synchronization and event handling.

use std::collections::HashMap;
use uuid::Uuid;
use vibe_ui::prelude::*;
use vibe_ui::widgets::TreeEvent;

use super::super::EditorApp;

impl EditorApp {
    /// Synchronizes the hierarchy tree widget with the current scene.
    ///
    /// This method converts the scene's entity hierarchy into `TreeNode` structures
    /// and updates the Tree widget. It should be called after any scene changes.
    pub(crate) fn sync_hierarchy_tree(&mut self) {
        // Clear the entity mapping
        self.tree_node_to_entity.clear();

        // Get the tree widget handle
        let tree_handle = match self.hierarchy_tree {
            Some(handle) => handle,
            None => return,
        };

        // Clone scene to avoid borrow conflicts with tree_node_to_entity
        let scene_clone = self.active_scene().cloned();

        // Build tree nodes from scene
        let nodes = if let Some(scene) = scene_clone.as_ref() {
            let mut node_id_counter: u64 = 1;

            // Recursive function to build tree nodes for an entity and its children
            fn build_tree_node(
                scene: &vibe_scene::SceneDocument,
                entity_id: Uuid,
                node_id_counter: &mut u64,
                tree_node_to_entity: &mut HashMap<u64, Uuid>,
            ) -> Option<TreeNode> {
                let entity = scene.get_entity(entity_id)?;

                // Assign a node ID and store the mapping
                let node_id = *node_id_counter;
                *node_id_counter += 1;
                tree_node_to_entity.insert(node_id, entity_id);

                // Build children
                let children: Vec<TreeNode> = scene
                    .children_of(entity_id)
                    .filter_map(|child| {
                        build_tree_node(scene, child.id, node_id_counter, tree_node_to_entity)
                    })
                    .collect();

                // Create the tree node
                let has_children = !children.is_empty();
                let mut node = TreeNode::new(node_id, &entity.name);
                if has_children {
                    node = node.with_children(children).with_expanded(true);
                }

                Some(node)
            }

            // Build nodes for all root entities
            let root_entities: Vec<Uuid> = scene.root_entities().map(|e| e.id).collect();
            root_entities
                .into_iter()
                .filter_map(|id| {
                    build_tree_node(
                        scene,
                        id,
                        &mut node_id_counter,
                        &mut self.tree_node_to_entity,
                    )
                })
                .collect()
        } else {
            Vec::new()
        };

        // Update the tree widget with the new nodes
        if let Some(tree) = self.ui.get_mut::<Tree>(tree_handle) {
            tree.nodes = nodes;
        }

        log::debug!(
            "Synced hierarchy tree: {} entities mapped",
            self.tree_node_to_entity.len()
        );
    }

    /// Handles tree selection events and updates the editor state.
    ///
    /// This should be called in the update loop to process tree events.
    pub(crate) fn handle_tree_events(&mut self) {
        let tree_handle = match self.hierarchy_tree {
            Some(handle) => handle,
            None => return,
        };

        // Take events from the tree
        let events = if let Some(tree) = self.ui.get_mut::<Tree>(tree_handle) {
            tree.take_events()
        } else {
            return;
        };

        // Process events
        for event in events {
            match event {
                TreeEvent::Selected(node_id) => {
                    // Single selection (backwards compatibility)
                    if let Some(&entity_id) = self.tree_node_to_entity.get(&node_id.0) {
                        log::info!("Hierarchy selection changed: entity {:?}", entity_id);
                        // Clear asset selection - entity and asset selection are mutually exclusive
                        self.session.selected_asset_path = None;
                        self.set_active_selection(vec![entity_id]);
                    }
                }
                TreeEvent::SelectionChanged(node_ids) => {
                    // Multi-selection
                    let entity_ids: Vec<Uuid> = node_ids
                        .iter()
                        .filter_map(|node_id| self.tree_node_to_entity.get(&node_id.0).copied())
                        .collect();
                    if !entity_ids.is_empty() {
                        log::info!(
                            "Hierarchy multi-selection changed: {} entities",
                            entity_ids.len()
                        );
                        // Clear asset selection - entity and asset selection are mutually exclusive
                        self.session.selected_asset_path = None;
                        self.set_active_selection(entity_ids);
                    }
                }
                TreeEvent::Expanded(node_id) => {
                    log::debug!("Tree node expanded: {:?}", node_id);
                }
                TreeEvent::Collapsed(node_id) => {
                    log::debug!("Tree node collapsed: {:?}", node_id);
                }
            }
        }
    }
}
