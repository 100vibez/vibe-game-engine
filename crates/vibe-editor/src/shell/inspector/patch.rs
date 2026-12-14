//! A change of the data shown for several entities, as the places that it changed, and the
//! writing of those places into the data of each entity (ADR-0066).
//!
//! When the eight walls of a courtyard are selected and the user sets the roughness of their
//! material, only the roughness of each changes: the colours, in which they differ, stay.

use serde_json::{Map, Value};

/// The places where `after` differs from `before`, each with its new value: the leaves that
/// changed, and a whole value where the two differ in kind or in the length of a list.
pub(super) fn changes(before: &Value, after: &Value) -> Vec<(Vec<String>, Value)> {
    let mut out = Vec::new();
    collect(before, after, &mut Vec::new(), &mut out);
    out
}

fn collect(
    before: &Value,
    after: &Value,
    path: &mut Vec<String>,
    out: &mut Vec<(Vec<String>, Value)>,
) {
    match (before, after) {
        (Value::Object(before), Value::Object(after)) => {
            for (key, value) in after {
                path.push(key.clone());
                match before.get(key) {
                    Some(old) => collect(old, value, path, out),
                    None => out.push((path.clone(), value.clone())),
                }
                path.pop();
            }
        }
        (Value::Array(old), Value::Array(new)) if old.len() == new.len() => {
            for (index, (old, new)) in old.iter().zip(new).enumerate() {
                path.push(index.to_string());
                collect(old, new, path, out);
                path.pop();
            }
        }
        _ if before != after => out.push((path.clone(), after.clone())),
        _ => {}
    }
}

/// Sets the value at `path` of `data` to `value`. A field on the way that `data` leaves out
/// is taken from `default`, or else made as an object. An index of a list sets that element;
/// an index past the end of the list changes nothing.
pub(super) fn set_at(data: &mut Value, default: Option<&Value>, path: &[String], value: Value) {
    let Some((key, rest)) = path.split_first() else {
        *data = value;
        return;
    };
    let default = default.and_then(|default| default.get(key));
    match data {
        Value::Object(fields) => {
            let field = fields.entry(key.clone()).or_insert_with(|| {
                default
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()))
            });
            set_at(field, default, rest, value);
        }
        Value::Array(items) => {
            let item = key
                .parse::<usize>()
                .ok()
                .and_then(|index| items.get_mut(index));
            if let Some(item) = item {
                set_at(item, None, rest, value);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn path(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn a_field_on_the_way_comes_from_the_default() {
        let mut data = json!({ "text": "Hi" });
        let default = json!({ "text": "", "look": { "font": null, "size": 16 } });
        set_at(
            &mut data,
            Some(&default),
            &path(&["look", "font"]),
            json!("a.ttf"),
        );
        let look = json!({ "font": "a.ttf", "size": 16 });
        assert_eq!(data, json!({ "text": "Hi", "look": look }));
    }

    #[test]
    fn req_editor_124_a_change_is_the_leaves_that_changed() {
        let before = json!({ "color": [1.0, 0.5, 0.25], "roughness": 0.5, "look": { "size": 16 } });
        let after = json!({ "color": [1.0, 0.9, 0.25], "roughness": 0.5, "look": { "size": 12 } });
        assert_eq!(
            changes(&before, &after),
            [
                (path(&["color", "1"]), json!(0.9)),
                (path(&["look", "size"]), json!(12)),
            ]
        );
    }

    #[test]
    fn req_editor_124_only_the_changed_places_are_written() {
        let before = json!({ "color": [1.0, 0.5, 0.25], "roughness": 0.5 });
        let after = json!({ "color": [1.0, 0.5, 0.25], "roughness": 0.8 });
        let mut other = json!({ "color": [0.0, 0.0, 1.0], "roughness": 0.1 });
        for (place, value) in changes(&before, &after) {
            set_at(&mut other, None, &place, value);
        }
        assert_eq!(other, json!({ "color": [0.0, 0.0, 1.0], "roughness": 0.8 }));

        let mut short = json!({ "points": [1] });
        set_at(&mut short, None, &path(&["points", "2"]), json!(5));
        assert_eq!(short, json!({ "points": [1] }), "past the end");
    }

    #[test]
    fn req_editor_124_a_list_of_another_length_is_one_change() {
        let changes = changes(&json!({ "points": [1] }), &json!({ "points": [1, 1] }));
        assert_eq!(changes, [(path(&["points"]), json!([1, 1]))]);
    }
}
