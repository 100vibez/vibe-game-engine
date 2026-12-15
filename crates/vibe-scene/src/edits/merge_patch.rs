//! JSON merge patches (RFC 7386): the change of the data of a component, field by field.

use serde_json::{Map, Value};

/// The merge patch that changes `before` into `after`: the fields of an object that changed,
/// each as a patch of its own when both sides are objects, `null` for a field that is gone,
/// and `after` whole when either side is not an object.
///
/// [`apply_merge_patch`] of the patch to `before` gives `after`, but for a field whose value
/// after is `null` inside an object: a merge patch removes such a field (RFC 7386, section
/// 1), and the type then reads it as it reads a field that is left out.
#[must_use]
pub fn merge_patch(before: &Value, after: &Value) -> Value {
    let (Value::Object(before), Value::Object(after)) = (before, after) else {
        return after.clone();
    };
    let mut patch = Map::new();
    for (name, value) in after {
        match before.get(name) {
            Some(old) if old == value => {}
            Some(old) => {
                patch.insert(name.clone(), merge_patch(old, value));
            }
            None => {
                patch.insert(name.clone(), value.clone());
            }
        }
    }
    for name in before.keys().filter(|name| !after.contains_key(*name)) {
        patch.insert(name.clone(), Value::Null);
    }
    Value::Object(patch)
}

/// Applies the merge patch `patch` to `target` (RFC 7386, section 2): a field of an object
/// patch is removed when it is `null` and patched otherwise; a patch that is not an object
/// replaces the target.
pub fn apply_merge_patch(target: &mut Value, patch: &Value) {
    let Value::Object(fields) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let Value::Object(target) = target else {
        return;
    };
    for (name, value) in fields {
        if value.is_null() {
            target.remove(name);
        } else {
            apply_merge_patch(target.entry(name.clone()).or_insert(Value::Null), value);
        }
    }
}
