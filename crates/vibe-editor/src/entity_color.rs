//! The colour in which the viewport draws an entity.

use vibe_scene::EntityData;

/// The colour of an entity without a `Material`.
const NO_MATERIAL: [f32; 4] = [0.5, 0.5, 0.5, 1.0];
/// The default of `base_color` in the scene format.
const DEFAULT_BASE_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// The colour of `entity` in the viewport, as red, green, blue and alpha.
///
/// It is the `base_color` of the entity's `Material`, which is the colour field that a game
/// reads. A `Material` without a usable `base_color` gives white, the default of the field,
/// and an entity without a `Material` gives grey.
pub(crate) fn entity_color(entity: &EntityData) -> [f32; 4] {
    let Some(material) = entity.components.get("Material") else {
        return NO_MATERIAL;
    };
    material
        .get("base_color")
        .and_then(serde_json::Value::as_array)
        .and_then(|parts| {
            let mut color = DEFAULT_BASE_COLOR;
            if parts.len() != color.len() {
                return None;
            }
            for (channel, part) in color.iter_mut().zip(parts) {
                *channel = part.as_f64()? as f32;
            }
            Some(color)
        })
        .unwrap_or(DEFAULT_BASE_COLOR)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use vibe_scene::ComponentData;

    use super::*;

    fn with_material(material: serde_json::Value) -> EntityData {
        let mut entity = EntityData::new("Crate");
        entity
            .components
            .insert("Material".to_string(), ComponentData::from(material));
        entity
    }

    #[test]
    fn req_editor_061_the_colour_is_the_base_color_of_the_material() {
        let entity = with_material(json!({ "base_color": [1.0, 0.2, 0.2, 1.0] }));
        assert_eq!(entity_color(&entity), [1.0, 0.2, 0.2, 1.0]);
    }

    #[test]
    fn req_editor_061_a_material_without_base_color_is_white() {
        let entity = with_material(json!({ "metallic": 1.0 }));
        assert_eq!(entity_color(&entity), [1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn req_editor_061_an_entity_without_a_material_is_grey() {
        assert_eq!(
            entity_color(&EntityData::new("Empty")),
            [0.5, 0.5, 0.5, 1.0]
        );
    }

    #[test]
    fn req_editor_061_the_field_color_is_not_read() {
        let entity = with_material(json!({ "color": [1.0, 0.0, 0.0, 1.0] }));
        assert_eq!(entity_color(&entity), [1.0, 1.0, 1.0, 1.0]);
    }
}
