//! The layers of ground that a material names in its `extras` (REQ-RND-167).

use gltf::json::Value;

use crate::model::{GroundLayer, GroundLayers, LAYERS_OF_A_SET, MIXED_LAYERS};

/// Reads `"layers"` in the `extras` of a material: the texture of the mask, the layer of each of
/// its channels, how much `tone` of the baked colour the layers take (all of it if the file does
/// not say), and the set with the two textures and the metres of each layer. `textures` is
/// how many the file has. What cannot be read is reported and left out, and the material keeps
/// its baked maps.
pub(super) fn of(material: &gltf::Material, textures: usize) -> Option<GroundLayers> {
    let extras: Value = serde_json::from_str(material.extras().as_ref()?.get()).ok()?;
    let says = extras.get("layers")?;
    let read = read(says, textures);
    if let Err(reason) = &read {
        let name = material.name().unwrap_or("unnamed");
        log::warn!("The layers of ground of material '{name}' are left out: {reason}");
    }
    read.ok()
}

fn read(says: &Value, textures: usize) -> Result<GroundLayers, String> {
    let number = |value: Option<&Value>| usize::try_from(value?.as_u64()?).ok();
    let texture = |of: &Value, key: &str| {
        let index = number(of.get(key)).ok_or(format!("'{key}' is no number of a texture"))?;
        let known = (index < textures).then_some(index);
        known.ok_or(format!("the file has no texture {index}"))
    };
    let list = |key: &str| says.get(key).and_then(Value::as_array);
    let set = list("set").ok_or("they have no 'set'")?;
    if set.is_empty() || set.len() > LAYERS_OF_A_SET {
        return Err(format!("a set has 1 to {LAYERS_OF_A_SET} layers"));
    }
    let layer = |of: &Value| {
        let metres = of.get("metres").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        if !(metres.is_finite() && metres > 0.0) {
            return Err("a layer needs 'metres' above 0".to_string());
        }
        Ok(GroundLayer {
            colour: texture(of, "colour")?,
            detail: texture(of, "detail")?,
            metres,
        })
    };
    let set = set.iter().map(layer).collect::<Result<Vec<_>, _>>()?;
    let channels = list("channels").ok_or("they have no 'channels'")?;
    let channels: Vec<_> = channels.iter().map(|of| number(Some(of))).collect();
    let known = |of: &Option<usize>| of.filter(|layer| *layer < set.len());
    let channels: Option<Vec<usize>> = channels.iter().map(known).collect();
    let channels: Option<[usize; MIXED_LAYERS]> = channels.and_then(|all| all.try_into().ok());
    let tone = says.get("tone").and_then(Value::as_f64).unwrap_or(1.0) as f32;
    Ok(GroundLayers {
        tone: tone.clamp(0.0, 1.0),
        mask: texture(says, "mask")?,
        channels: channels.ok_or(format!("'channels' names {MIXED_LAYERS} layers of the set"))?,
        set,
    })
}
