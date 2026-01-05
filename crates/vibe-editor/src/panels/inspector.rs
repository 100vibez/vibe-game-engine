//! Inspector panel for the Vibe Editor.
//!
//! Displays properties of the selected entity and allows adding/removing components.
//! Integrates with the undo/redo system through commands.

#![allow(dead_code)]

use uuid::Uuid;

/// Available component types that can be added to entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComponentType {
    /// Camera component for rendering viewpoints.
    Camera,
    /// Material component for surface appearance.
    Material,
    /// Mesh component for 3D geometry.
    Mesh,
    /// Light component for scene illumination.
    Light,
}

impl ComponentType {
    /// Returns all available component types.
    pub fn all() -> &'static [ComponentType] {
        &[
            ComponentType::Camera,
            ComponentType::Material,
            ComponentType::Mesh,
            ComponentType::Light,
        ]
    }

    /// Returns the display name for this component type.
    pub fn display_name(&self) -> &'static str {
        match self {
            ComponentType::Camera => "Camera",
            ComponentType::Material => "Material",
            ComponentType::Mesh => "Mesh",
            ComponentType::Light => "Light",
        }
    }

    /// Returns the component type name as used in the scene data.
    pub fn type_name(&self) -> &'static str {
        match self {
            ComponentType::Camera => "Camera",
            ComponentType::Material => "Material",
            ComponentType::Mesh => "Mesh",
            ComponentType::Light => "Light",
        }
    }

    /// Creates default component data for this type.
    pub fn default_data(&self) -> serde_json::Value {
        match self {
            ComponentType::Camera => serde_json::json!({
                "fov": 60.0,
                "near": 0.1,
                "far": 1000.0,
                "projection": "perspective"
            }),
            ComponentType::Material => serde_json::json!({
                "color": [1.0, 1.0, 1.0, 1.0],
                "metallic": 0.0,
                "roughness": 0.5
            }),
            ComponentType::Mesh => serde_json::json!({
                "type": "cube",
                "size": [1.0, 1.0, 1.0]
            }),
            ComponentType::Light => serde_json::json!({
                "type": "point",
                "color": [1.0, 1.0, 1.0],
                "intensity": 1.0,
                "range": 10.0
            }),
        }
    }

    /// Parses a component type from its type name.
    pub fn from_type_name(name: &str) -> Option<ComponentType> {
        match name {
            "Camera" => Some(ComponentType::Camera),
            "Material" => Some(ComponentType::Material),
            "Mesh" => Some(ComponentType::Mesh),
            "Light" => Some(ComponentType::Light),
            _ => None,
        }
    }
}

/// Events emitted by the inspector panel.
#[derive(Debug, Clone)]
pub enum InspectorEvent {
    /// Request to add a component to an entity.
    AddComponent {
        /// The entity to add the component to.
        entity_id: Uuid,
        /// The type of component to add.
        component_type: ComponentType,
    },
    /// Request to remove a component from an entity.
    RemoveComponent {
        /// The entity to remove the component from.
        entity_id: Uuid,
        /// The name of the component to remove.
        component_name: String,
    },
}

/// State for the "Add Component" popup/dropdown.
#[derive(Debug, Clone, Default)]
pub struct AddComponentPopup {
    /// Whether the popup is currently visible.
    pub visible: bool,
    /// The entity ID this popup is for.
    pub entity_id: Option<Uuid>,
    /// Currently hovered component type index.
    pub hovered_index: Option<usize>,
}

impl AddComponentPopup {
    /// Creates a new popup state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the popup for the given entity.
    pub fn open(&mut self, entity_id: Uuid) {
        self.visible = true;
        self.entity_id = Some(entity_id);
        self.hovered_index = None;
    }

    /// Closes the popup.
    pub fn close(&mut self) {
        self.visible = false;
        self.entity_id = None;
        self.hovered_index = None;
    }

    /// Returns true if the popup is open.
    pub fn is_open(&self) -> bool {
        self.visible && self.entity_id.is_some()
    }
}

/// Inspector panel state.
///
/// This struct manages the state for the inspector panel, including:
/// - The currently inspected entity
/// - The "Add Component" popup state
/// - Pending events for the editor to process
#[derive(Debug, Default)]
pub struct InspectorState {
    /// The currently selected entity ID.
    pub selected_entity: Option<Uuid>,
    /// State for the add component popup.
    pub add_component_popup: AddComponentPopup,
    /// Pending events to be processed.
    pending_events: Vec<InspectorEvent>,
    /// Components that have their remove button hovered.
    pub hovered_remove_button: Option<String>,
}

impl InspectorState {
    /// Creates a new inspector state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the currently selected entity.
    pub fn set_selected_entity(&mut self, entity_id: Option<Uuid>) {
        self.selected_entity = entity_id;
        // Close popup when selection changes
        self.add_component_popup.close();
    }

    /// Opens the add component popup for the current selection.
    pub fn open_add_component_popup(&mut self) {
        if let Some(entity_id) = self.selected_entity {
            self.add_component_popup.open(entity_id);
        }
    }

    /// Closes the add component popup.
    pub fn close_add_component_popup(&mut self) {
        self.add_component_popup.close();
    }

    /// Requests to add a component to the selected entity.
    pub fn request_add_component(&mut self, component_type: ComponentType) {
        if let Some(entity_id) = self.selected_entity {
            self.pending_events.push(InspectorEvent::AddComponent {
                entity_id,
                component_type,
            });
            self.add_component_popup.close();
        }
    }

    /// Requests to remove a component from the selected entity.
    pub fn request_remove_component(&mut self, component_name: String) {
        if let Some(entity_id) = self.selected_entity {
            self.pending_events.push(InspectorEvent::RemoveComponent {
                entity_id,
                component_name,
            });
        }
    }

    /// Takes all pending events, returning them and clearing the internal list.
    pub fn take_events(&mut self) -> Vec<InspectorEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Returns true if there are pending events.
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_component_type_all() {
        let types = ComponentType::all();
        assert!(types.len() >= 4);
        assert!(types.contains(&ComponentType::Camera));
        assert!(types.contains(&ComponentType::Material));
        assert!(types.contains(&ComponentType::Mesh));
        assert!(types.contains(&ComponentType::Light));
    }

    #[test]
    fn test_component_type_display_name() {
        assert_eq!(ComponentType::Camera.display_name(), "Camera");
        assert_eq!(ComponentType::Material.display_name(), "Material");
        assert_eq!(ComponentType::Mesh.display_name(), "Mesh");
        assert_eq!(ComponentType::Light.display_name(), "Light");
    }

    #[test]
    fn test_component_type_from_type_name() {
        assert_eq!(
            ComponentType::from_type_name("Camera"),
            Some(ComponentType::Camera)
        );
        assert_eq!(
            ComponentType::from_type_name("Material"),
            Some(ComponentType::Material)
        );
        assert_eq!(ComponentType::from_type_name("Unknown"), None);
    }

    #[test]
    fn test_component_type_default_data() {
        let camera_data = ComponentType::Camera.default_data();
        assert!(camera_data.get("fov").is_some());
        assert!(camera_data.get("near").is_some());

        let material_data = ComponentType::Material.default_data();
        assert!(material_data.get("color").is_some());
        assert!(material_data.get("roughness").is_some());

        let mesh_data = ComponentType::Mesh.default_data();
        assert!(mesh_data.get("type").is_some());

        let light_data = ComponentType::Light.default_data();
        assert!(light_data.get("intensity").is_some());
    }

    #[test]
    fn test_add_component_popup() {
        let mut popup = AddComponentPopup::new();
        assert!(!popup.is_open());

        let entity_id = Uuid::new_v4();
        popup.open(entity_id);
        assert!(popup.is_open());
        assert_eq!(popup.entity_id, Some(entity_id));

        popup.close();
        assert!(!popup.is_open());
        assert!(popup.entity_id.is_none());
    }

    #[test]
    fn test_inspector_state_selection() {
        let mut state = InspectorState::new();
        assert!(state.selected_entity.is_none());

        let entity_id = Uuid::new_v4();
        state.set_selected_entity(Some(entity_id));
        assert_eq!(state.selected_entity, Some(entity_id));

        state.set_selected_entity(None);
        assert!(state.selected_entity.is_none());
    }

    #[test]
    fn test_inspector_state_add_component_popup() {
        let mut state = InspectorState::new();
        let entity_id = Uuid::new_v4();

        // Cannot open popup without selection
        state.open_add_component_popup();
        assert!(!state.add_component_popup.is_open());

        // Can open popup with selection
        state.set_selected_entity(Some(entity_id));
        state.open_add_component_popup();
        assert!(state.add_component_popup.is_open());

        // Selection change closes popup
        state.set_selected_entity(Some(Uuid::new_v4()));
        assert!(!state.add_component_popup.is_open());
    }

    #[test]
    fn test_inspector_state_events() {
        let mut state = InspectorState::new();
        let entity_id = Uuid::new_v4();
        state.set_selected_entity(Some(entity_id));

        assert!(!state.has_events());

        // Add component event
        state.request_add_component(ComponentType::Camera);
        assert!(state.has_events());

        let events = state.take_events();
        assert_eq!(events.len(), 1);
        match &events[0] {
            InspectorEvent::AddComponent {
                entity_id: eid,
                component_type,
            } => {
                assert_eq!(*eid, entity_id);
                assert_eq!(*component_type, ComponentType::Camera);
            }
            _ => panic!("Expected AddComponent event"),
        }

        // Events are cleared after take
        assert!(!state.has_events());
    }

    #[test]
    fn test_inspector_state_remove_component() {
        let mut state = InspectorState::new();
        let entity_id = Uuid::new_v4();
        state.set_selected_entity(Some(entity_id));

        state.request_remove_component("Camera".to_string());
        assert!(state.has_events());

        let events = state.take_events();
        assert_eq!(events.len(), 1);
        match &events[0] {
            InspectorEvent::RemoveComponent {
                entity_id: eid,
                component_name,
            } => {
                assert_eq!(*eid, entity_id);
                assert_eq!(component_name, "Camera");
            }
            _ => panic!("Expected RemoveComponent event"),
        }
    }

    #[test]
    fn test_inspector_event_clone() {
        let event = InspectorEvent::AddComponent {
            entity_id: Uuid::new_v4(),
            component_type: ComponentType::Camera,
        };
        let cloned = event.clone();
        match cloned {
            InspectorEvent::AddComponent { component_type, .. } => {
                assert_eq!(component_type, ComponentType::Camera);
            }
            _ => panic!("Expected AddComponent event"),
        }
    }
}
