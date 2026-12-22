//! REQ-DEMO-017, criterion 2: the credits that the End presents are the items of the manifest,
//! each once and in its order, with name, authors, notice, licence and source. The manifest is
//! read here as plain JSON; line breaks of the layout do not count.

use vibe_demo::credits::{pages, read_credits, MANIFEST};

/// What an item of a manifest must show, as one line of words.
fn expected(manifest: &str) -> Vec<String> {
    let manifest: serde_json::Value = serde_json::from_str(manifest).expect("JSON");
    let items = manifest["items"].as_array().expect("items");
    let field = |item: &serde_json::Value, name: &str| item[name].as_str().map(str::to_owned);
    let entry = |item: &serde_json::Value| {
        let parts = [
            field(item, "name"),
            field(item, "author").map(|author| format!("by {author}")),
            field(item, "notice"),
            field(item, "licence"),
            field(item, "source"),
        ];
        words(&parts.into_iter().flatten().collect::<Vec<_>>().join(" "))
    };
    items.iter().map(entry).collect()
}

/// The entries as the pages present them, each as one line of words, without the lines that
/// number the pages.
fn presented(pages: &[String]) -> Vec<String> {
    let mut entries = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        let mut lines = page.lines();
        let head = format!("Credits {} of {}", index + 1, pages.len());
        assert_eq!(lines.next(), Some(head.as_str()));
        let text = lines.collect::<Vec<_>>().join("\n");
        entries.extend(text.split("\n\n").map(words));
    }
    entries
}

fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the presented entries are those of the manifest.
fn check(presented: &[String], expected: &[String]) -> Result<(), String> {
    if presented.len() != expected.len() {
        return Err(format!(
            "{} entries for {} items",
            presented.len(),
            expected.len()
        ));
    }
    let wrong = presented.iter().zip(expected).position(|(a, b)| a != b);
    wrong.map_or(Ok(()), |at| Err(format!("entry {at}: {:?}", presented[at])))
}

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
