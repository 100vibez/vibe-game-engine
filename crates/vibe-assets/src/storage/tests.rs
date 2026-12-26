//! Tests of the store of assets.

use super::*;

#[test]
fn assets_new() {
    let assets: Assets<String> = Assets::new();
    assert_eq!(assets.len(), 0);
    assert!(assets.is_empty());
}

#[test]
fn assets_default() {
    let assets: Assets<String> = Assets::default();
    assert_eq!(assets.len(), 0);
    assert!(assets.is_empty());
}

#[test]
fn assets_add() {
    let mut assets = Assets::new();
    let handle = assets.add("test".to_string());
    assert_eq!(assets.len(), 1);
    assert!(!assets.is_empty());
    assert_eq!(assets.get(&handle), Some(&"test".to_string()));
    assert_eq!(assets.load_state(&handle), LoadState::Loaded);
}

#[test]
fn assets_get() {
    let mut assets = Assets::new();
    let handle = assets.add(42);
    assert_eq!(assets.get(&handle), Some(&42));

    let other_handle = Handle::new(AssetId::generate());
    assert_eq!(assets.get(&other_handle), None);
}

#[test]
fn assets_get_mut() {
    let mut assets = Assets::new();
    let handle = assets.add(42);

    if let Some(value) = assets.get_mut(&handle) {
        *value = 100;
    }

    assert_eq!(assets.get(&handle), Some(&100));
}

#[test]
fn assets_remove() {
    let mut assets = Assets::new();
    let handle = assets.add("test".to_string());
    assert_eq!(assets.len(), 1);

    let removed = assets.remove(&handle);
    assert_eq!(removed, Some("test".to_string()));
    assert_eq!(assets.len(), 0);
    assert!(assets.is_empty());
    assert_eq!(assets.get(&handle), None);
    assert_eq!(assets.load_state(&handle), LoadState::NotLoaded);
}

#[test]
fn a_discarded_asset_is_not_loaded_and_its_data_is_dropped() {
    let mut assets = Assets::new();
    let handle = assets.add(Arc::new(7));
    let data = Arc::clone(assets.get(&handle).expect("the data"));
    assets.take_changes();

    assert!(assets.discard(handle.id()));
    assert_eq!(assets.load_state(&handle), LoadState::NotLoaded);
    assert!(assets.is_empty());
    assert_eq!(Arc::strong_count(&data), 1, "the store dropped its data");
    assert_eq!(assets.take_changes(), vec![handle.id()]);

    assert!(!assets.discard(handle.id()));
    assert!(!assets.has_changes());

    // An asset that failed has a state and no data.
    assets.set_load_state(&handle, LoadState::Failed("no such file".to_string()));
    assert!(assets.discard(handle.id()));
    assert_eq!(assets.load_state(&handle), LoadState::NotLoaded);
}

#[test]
fn assets_load_state() {
    let mut assets = Assets::new();
    let handle = assets.add("test".to_string());

    assert_eq!(assets.load_state(&handle), LoadState::Loaded);

    assets.set_load_state(&handle, LoadState::Loading);
    assert_eq!(assets.load_state(&handle), LoadState::Loading);

    assets.set_load_state(&handle, LoadState::Failed("error".to_string()));
    assert_eq!(
        assets.load_state(&handle),
        LoadState::Failed("error".to_string())
    );

    let other_handle = Handle::new(AssetId::generate());
    assert_eq!(assets.load_state(&other_handle), LoadState::NotLoaded);
}

#[test]
fn assets_set_load_state() {
    let mut assets: Assets<String> = Assets::new();
    let handle = Handle::new(AssetId::generate());

    assets.set_load_state(&handle, LoadState::Loading);
    assert_eq!(assets.load_state(&handle), LoadState::Loading);
}

#[test]
fn assets_iter() {
    let mut assets = Assets::new();
    let handle1 = assets.add(1);
    let handle2 = assets.add(2);
    let handle3 = assets.add(3);

    let mut values: Vec<i32> = assets.iter().map(|(_, v)| *v).collect();
    values.sort_unstable();
    assert_eq!(values, vec![1, 2, 3]);

    let ids: Vec<AssetId> = assets.iter().map(|(id, _)| *id).collect();
    assert!(ids.contains(&handle1.id()));
    assert!(ids.contains(&handle2.id()));
    assert!(ids.contains(&handle3.id()));
}

#[test]
fn assets_len() {
    let mut assets = Assets::new();
    assert_eq!(assets.len(), 0);

    assets.add("a".to_string());
    assert_eq!(assets.len(), 1);

    assets.add("b".to_string());
    assert_eq!(assets.len(), 2);
}

#[test]
fn assets_is_empty() {
    let mut assets = Assets::new();
    assert!(assets.is_empty());

    let handle = assets.add("test".to_string());
    assert!(!assets.is_empty());

    assets.remove(&handle);
    assert!(assets.is_empty());
}

#[test]
fn assets_clear() {
    let mut assets = Assets::new();
    let handle1 = assets.add(1);
    let handle2 = assets.add(2);

    assets.set_load_state(&handle2, LoadState::Loaded);

    assert_eq!(assets.len(), 2);
    assets.clear();
    assert_eq!(assets.len(), 0);
    assert!(assets.is_empty());
    assert_eq!(assets.load_state(&handle1), LoadState::NotLoaded);
    assert_eq!(assets.load_state(&handle2), LoadState::NotLoaded);
}

#[test]
fn assets_contains() {
    let mut assets = Assets::new();
    let handle = assets.add("test".to_string());
    let other_handle = Handle::new(AssetId::generate());

    assert!(assets.contains(&handle));
    assert!(!assets.contains(&other_handle));

    assets.remove(&handle);
    assert!(!assets.contains(&handle));
}

#[test]
fn assets_multiple_types() {
    let mut string_assets = Assets::new();
    let mut int_assets = Assets::new();

    let string_handle = string_assets.add("test".to_string());
    let int_handle = int_assets.add(42);

    assert_eq!(string_assets.get(&string_handle), Some(&"test".to_string()));
    assert_eq!(int_assets.get(&int_handle), Some(&42));
}

#[test]
fn assets_insert_with_id() {
    let mut assets = Assets::new();
    let id = AssetId::new(12345);
    let handle = assets.insert_with_id(id, "test".to_string());

    assert_eq!(handle.id(), id);
    assert_eq!(assets.get(&handle), Some(&"test".to_string()));
    assert_eq!(assets.load_state(&handle), LoadState::Loaded);
}

#[test]
fn assets_get_by_id() {
    let mut assets = Assets::new();
    let id = AssetId::new(99999);
    assets.insert_with_id(id, 42);

    assert_eq!(assets.get_by_id(id), Some(&42));
    assert_eq!(assets.get_by_id(AssetId::new(1)), None);
}

#[test]
fn assets_get_mut_by_id() {
    let mut assets = Assets::new();
    let id = AssetId::new(11111);
    assets.insert_with_id(id, 100);

    if let Some(value) = assets.get_mut_by_id(id) {
        *value = 200;
    }

    assert_eq!(assets.get_by_id(id), Some(&200));
}

#[test]
fn assets_contains_id() {
    let mut assets = Assets::new();
    let id = AssetId::new(55555);
    assets.insert_with_id(id, "test".to_string());

    assert!(assets.contains_id(id));
    assert!(!assets.contains_id(AssetId::new(1)));
}

#[test]
fn assets_insert_with_guid_derived_id() {
    use crate::guid::AssetGuid;

    let mut assets = Assets::new();
    let guid = AssetGuid::from_bytes([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
    let id = AssetId::from_guid(&guid);
    let handle = assets.insert_with_id(id, "asset from guid".to_string());

    // Can retrieve using the same GUID-derived ID
    let same_id = AssetId::from_guid(&guid);
    assert_eq!(
        assets.get_by_id(same_id),
        Some(&"asset from guid".to_string())
    );
    assert_eq!(assets.get(&handle), Some(&"asset from guid".to_string()));
}

// REQ-ASSET-005, criterion 4
#[test]
fn req_asset_005_an_asset_has_data_only_while_it_is_loaded() {
    let mut assets = Assets::new();
    let handle = assets.add("data".to_string());
    assert_eq!(assets.get(&handle), Some(&"data".to_string()));

    assets.set_load_state(&handle, LoadState::Failed("gone".to_string()));
    assert_eq!(assets.get(&handle), None);
    assert_eq!(assets.load_state(&handle).error(), Some("gone"));

    assets.insert_with_id(handle.id(), "again".to_string());
    assert!(assets.load_state(&handle).is_loaded());
    assert_eq!(assets.get(&handle), Some(&"again".to_string()));
}

// REQ-ASSET-006, criteria 3 and 5
#[test]
fn req_asset_006_each_change_of_state_is_remembered_once() {
    let mut assets = Assets::new();
    assert!(assets.take_changes().is_empty());

    let loaded = assets.add(1);
    let failed: Handle<i32> = Handle::new(AssetId::generate());
    assets.set_load_state(&failed, LoadState::Loading);
    assets.set_load_state(&failed, LoadState::Loading);
    assets.set_load_state(&failed, LoadState::Failed("no file".to_string()));

    let changes = assets.take_changes();
    assert_eq!(changes, vec![loaded.id(), failed.id(), failed.id()]);
    assert!(assets.take_changes().is_empty());
}

#[test]
fn shared_data_is_not_copied_and_keeps_its_value() {
    let mut assets = Assets::new();
    let handle = assets.add("first".to_string());
    let shared = assets.share(handle.id()).expect("the data");
    assert!(std::ptr::eq(
        shared.as_ref(),
        assets.get(&handle).expect("the data")
    ));

    assets
        .get_mut(&handle)
        .expect("the data")
        .push_str(", changed");
    assert_eq!(*shared, "first");
    assert_eq!(
        assets.get(&handle).map(String::as_str),
        Some("first, changed")
    );
    assert!(assets.share(AssetId::generate()).is_none());
}

// REQ-ASSET-030, criterion 1
#[test]
fn req_asset_030_the_store_notes_data_that_leaves_or_is_replaced() {
    let mut assets = Assets::new();
    let kept = assets.add(1);
    let seen = assets.outdated();
    // Reading changes nothing, and new data under a new handle makes no copy out of date.
    assert_eq!(assets.get(&kept), Some(&1));
    let other = assets.add(2);
    assert_eq!(assets.outdated(), seen);
    assert!(!assets.is_outdated(kept.id(), seen));
    assert!(!assets.is_outdated(other.id(), seen));

    let steps: [(&str, fn(&mut Assets<i32>, &Handle<i32>)); 5] = [
        ("remove", |assets, handle| {
            assert!(assets.remove(handle).is_some());
        }),
        ("discard", |assets, handle| {
            assert!(assets.discard(handle.id()));
        }),
        ("insert_with_id", |assets, handle| {
            assets.insert_with_id(handle.id(), 3);
        }),
        ("get_mut", |assets, handle| {
            *assets.get_mut(handle).expect("the data") += 1;
        }),
        ("set_load_state", |assets, handle| {
            assets.set_load_state(handle, LoadState::Failed("gone".to_owned()));
        }),
    ];
    for (name, step) in steps {
        let mut assets = Assets::new();
        let (changed, kept) = (assets.add(1), assets.add(2));
        let seen = assets.outdated();
        step(&mut assets, &changed);
        assert_ne!(assets.outdated(), seen, "{name}");
        assert!(assets.is_outdated(changed.id(), seen), "{name}");
        assert!(
            !assets.is_outdated(kept.id(), seen),
            "{name}: the other asset"
        );
        // A copy that is made now is up to date.
        assert_eq!(
            assets.is_outdated(changed.id(), assets.outdated()),
            !assets.contains(&changed),
            "{name}"
        );
    }
}

// REQ-ASSET-030, criterion 1
#[test]
fn req_asset_030_data_put_back_under_its_handle_makes_the_old_copy_out_of_date() {
    let mut assets = Assets::new();
    let handle = assets.add(1);
    let seen = assets.outdated();
    assets.remove(&handle);
    assets.insert_with_id(handle.id(), 2);
    assert!(assets.is_outdated(handle.id(), seen));
    assert!(!assets.is_outdated(handle.id(), assets.outdated()));
}

// REQ-ASSET-030, criterion 1
#[test]
fn req_asset_030_a_store_that_is_cleared_notes_it_and_what_was_never_there_is_no_change() {
    let mut assets = Assets::new();
    let handle = assets.add(1);
    let seen = assets.outdated();
    assets.clear();
    assert_ne!(assets.outdated(), seen);
    assert!(assets.is_outdated(handle.id(), seen));

    let seen = assets.outdated();
    assets.clear();
    assert!(assets.remove(&handle).is_none());
    assert!(!assets.discard(handle.id()));
    assert!(assets.get_mut(&handle).is_none());
    assert_eq!(assets.outdated(), seen, "nothing left the store");
}

// REQ-ASSET-030, criterion 5
#[test]
fn req_asset_030_removing_an_asset_is_a_change_of_its_state() {
    let mut assets = Assets::new();
    let (first, second) = (assets.add(1), assets.add(2));
    assets.take_changes();
    assets.remove(&first);
    assert_eq!(assets.take_changes(), vec![first.id()]);
    assets.clear();
    assert_eq!(assets.take_changes(), vec![second.id()]);
}

// REQ-ASSET-030, criterion 7
#[test]
fn req_asset_030_a_store_in_the_place_of_another_repeats_no_number() {
    let mut first = Assets::new();
    let handle = first.add(1);
    let seen = first.outdated();
    assert!(!first.is_outdated(handle.id(), seen));

    // A game puts a new store in the place of the first, and fills the same handle.
    let mut second = Assets::new();
    second.insert_with_id(handle.id(), 2);
    assert_ne!(second.outdated(), seen);
    assert!(second.is_outdated(handle.id(), seen), "a copy of the 1");

    // Or it takes the store out and leaves an empty one.
    let seen = second.outdated();
    let taken = std::mem::take(&mut second);
    assert_eq!(taken.len(), 1);
    second.insert_with_id(handle.id(), 3);
    assert!(second.is_outdated(handle.id(), seen), "a copy of the 2");
}

// REQ-ASSET-030, criterion 7
#[test]
fn req_asset_030_a_store_that_was_filled_before_is_new_for_a_reader_of_another() {
    let (mut shown, mut prepared) = (Assets::new(), Assets::new());
    let handle = prepared.add(2);
    shown.insert_with_id(handle.id(), 1);
    let seen = shown.outdated();

    std::mem::swap(&mut shown, &mut prepared);
    assert_ne!(shown.outdated(), seen);
    assert!(shown.is_outdated(handle.id(), seen), "a copy of the 1");
    let seen_then = shown.outdated();
    assert!(!shown.is_outdated(handle.id(), seen_then));

    // The first store comes back, unchanged: the copy of the 2 is out of date there.
    std::mem::swap(&mut shown, &mut prepared);
    assert!(shown.is_outdated(handle.id(), seen_then));
    assert!(!shown.is_outdated(handle.id(), seen), "a copy of the 1");
}
