//! The fields that the types of the components declare as assets are those from which a build
//! takes its assets (REQ-EDITOR-299, criterion 1). So an editor that goes by the declarations
//! forgets no field of the engine.

use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::assets::{AssetReader, AssetRoot};
use vibe_engine::scene::{ComponentData, EntityData, FieldKind, SceneDocument, SceneSources};
use vibe_engine::{assets_of_scenes, component_registry};

const ASSET: &str = "Content/only this.asset";

/// Whether a build takes the asset from a component `name` with the data `data`: it is among
/// the assets of the scene, or the build says that it cannot read it.
fn build_takes(name: &str, data: Value) -> bool {
    let entity = EntityData::with_id(Uuid::new_v4(), "Entity").with_component(
        name,
        ComponentData::from_value(&data).expect("the component"),
    );
    let mut scene = SceneDocument::new("Scene");
    scene.entities = vec![entity];
    let sources = SceneSources::new(move |_| Ok(scene.clone()));
    let nothing = AssetReader::new(|_| Err(std::io::ErrorKind::NotFound.into()));
    let root = AssetRoot::new("");
    match assets_of_scenes(&["scene.vscene"], &sources, &root, &nothing) {
        Ok(assets) => {
            let found = assets.names().any(|name| name == ASSET);
            found
        }
        Err(error) => error.to_string().contains(ASSET),
    }
}

/// `data` with the asset at `path`. The name of a variant, which begins with a capital, takes
/// the place of the variant that is there.
fn with_asset(data: &Value, path: &[String]) -> Value {
    let Some((field, inner)) = path.split_first() else {
        return json!(ASSET);
    };
    let value = with_asset(&data[field], inner);
    if field.starts_with(char::is_uppercase) {
        return json!({ field: value });
    }
    let mut data = data.as_object().cloned().unwrap_or_default();
    data.insert(field.clone(), value);
    Value::from(data)
}

/// The paths of the fields of `data` that could hold a text: a text, or nothing.
fn texts(data: &Value, path: &[String], found: &mut Vec<Vec<String>>) {
    match data {
        Value::String(_) | Value::Null => found.push(path.to_vec()),
        Value::Object(fields) => {
            for (name, value) in fields {
                let inner: Vec<String> = path.iter().chain([name]).cloned().collect();
                texts(value, &inner, found);
            }
        }
        _ => {}
    }
}

#[test]
fn req_editor_299_the_declared_assets_are_those_that_a_build_takes() {
    let types = component_registry().component_types();
    let mut declared = 0;
    let mut wrong = Vec::new();
    for kind in &types.components {
        let mut fields = Vec::new();
        texts(&kind.default, &[], &mut fields);
        let named = kind.fields.keys();
        fields.extend(named.map(|path| path.split('.').map(str::to_owned).collect()));
        fields.sort();
        fields.dedup();
        for path in fields {
            let is_declared =
                matches!(kind.kind_of(&path.join(".")), Some(FieldKind::Asset { .. }));
            declared += usize::from(is_declared);
            if build_takes(&kind.name, with_asset(&kind.default, &path)) != is_declared {
                wrong.push(format!("{}.{}", kind.name, path.join(".")));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "declared or taken, and not both: {wrong:?}"
    );
    assert_eq!(declared, 19, "the number of declared fields changed");
}
