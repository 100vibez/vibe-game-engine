//! REQ-DEMO-017, criterion 2: the credits that the End presents are the items of the manifest,
//! each once and in its order, with name, authors, notice, licence and source. The manifest is
//! read here as plain JSON; line breaks of the layout do not count.

use super::common::manifest::{check, expected, presented};
use vibe_demo::credits::{pages, read_credits, MANIFEST};

#[test]
fn req_demo_017_credits_are_the_items_of_the_manifest() {
    let shown = presented(&pages(&read_credits(MANIFEST).expect("the manifest")));
    let items = expected(MANIFEST);
    assert_eq!(items.len(), 36);
    check(&shown, &items).expect("the credits are those of the manifest");
}

/// A changed manifest: one author on two items, a joint credit and a notice. A stale, missing
/// or repeated entry fails the check.
#[test]
fn req_demo_017_credits_follow_a_changed_manifest() {
    let item = |name: &str, author: &str, notice: Option<&str>| {
        let notice = notice.map_or(String::new(), |notice| format!(r#""notice": "{notice}","#));
        format!(
            r#"{{"name": "{name}", "author": "{author}", {notice} "licence": "CC0-1.0",
                "source": "https://example.org/{name}", "kind": "model", "files": []}}"#
        )
    };
    let long = "With sounds in the public domain by three more people whose names make this \
                notice longer than one line of the credits";
    let items = [
        item("First", "Ann Author", None),
        item("Second", "Ann Author, Bo Builder", None),
        item("Third", "Ann Author", Some(long)),
        item("Fourth", "Cy Creator", None),
        item("Fifth", "Di Designer", None),
        item("Sixth", "Ed Editor", None),
    ];
    let manifest = format!(r#"{{"licences": {{}}, "items": [{}]}}"#, items.join(","));
    let pages = pages(&read_credits(&manifest).expect("the fixture"));
    assert!(pages.len() > 1, "{pages:?}");
    let shown = presented(&pages);
    let wanted = expected(&manifest);
    check(&shown, &wanted).expect("the credits of the fixture");
    assert_eq!(shown.iter().filter(|e| e.contains("Ann Author")).count(), 3);

    let mut stale = shown.clone();
    stale[1] = stale[1].replace("Bo Builder", "Bo");
    assert!(check(&stale, &wanted).is_err());
    let missing = shown[1..].to_vec();
    assert!(check(&missing, &wanted).is_err());
    let mut repeated = shown.clone();
    repeated.insert(1, shown[0].clone());
    assert!(check(&repeated, &wanted).is_err());
}
