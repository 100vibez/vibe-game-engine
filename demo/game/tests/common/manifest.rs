//! The credits as the manifest of the content asks for them, read here on its own as plain
//! JSON, not through the code of the demo that writes the pages (REQ-DEMO-017, criterion 2).
//! The End's tests and the runs of the whole game compare what the game shows with it; line
//! breaks of the layout do not count.

/// What an item of a manifest must show, as one line of words.
pub fn expected(manifest: &str) -> Vec<String> {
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
pub fn presented(pages: &[String]) -> Vec<String> {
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

pub fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the presented entries are those of the manifest.
pub fn check(presented: &[String], expected: &[String]) -> Result<(), String> {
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
