//! Changes texts in a JSON file and leaves every other byte as it is.

use std::collections::BTreeMap;
use std::ops::Range;

/// The text that is at a place now, and the one that comes there.
type OldAndNew = (String, String);

/// Puts new texts at places of `json`, which is valid JSON. A place is the names of the fields
/// and the numbers in the lists on the way to a text.
///
/// `None` when a place is not in the file, is no text or has another text than the old one.
pub(super) fn with_texts(json: &str, new: &BTreeMap<Vec<String>, OldAndNew>) -> Option<String> {
    let mut reader = Reader {
        json: json.as_bytes(),
        at: 0,
        place: Vec::new(),
        wanted: new,
        found: Vec::new(),
    };
    reader.value()?;
    // Each place once. A field that is written twice has no one text.
    if reader.found.len() != new.len() {
        return None;
    }
    let mut changed = String::with_capacity(json.len());
    let mut copied = 0;
    for (range, (old, new)) in reader.found {
        let text: String = serde_json::from_str(json.get(range.clone())?).ok()?;
        if text != *old {
            return None;
        }
        changed.push_str(json.get(copied..range.start)?);
        changed.push_str(&serde_json::to_string(new).ok()?);
        copied = range.end;
    }
    changed.push_str(json.get(copied..)?);
    Some(changed)
}

/// A walk through a JSON text that knows where it is.
struct Reader<'a> {
    json: &'a [u8],
    at: usize,
    place: Vec<String>,
    wanted: &'a BTreeMap<Vec<String>, OldAndNew>,
    /// The texts at the wanted places, with their quotes, in the order of the file.
    found: Vec<(Range<usize>, &'a OldAndNew)>,
}

impl Reader<'_> {
    /// The next byte that is no space.
    fn next(&mut self) -> Option<u8> {
        while self.json.get(self.at)?.is_ascii_whitespace() {
            self.at += 1;
        }
        self.json.get(self.at).copied()
    }

    fn value(&mut self) -> Option<()> {
        match self.next()? {
            b'{' => self.list(b'}'),
            b'[' => self.list(b']'),
            b'"' => {
                let range = self.text()?;
                if let Some(new) = self.wanted.get(&self.place) {
                    self.found.push((range, new));
                }
                Some(())
            }
            _ => {
                let rest = &self.json[self.at..];
                let is_end = |byte: &u8| b",]}".contains(byte) || byte.is_ascii_whitespace();
                self.at += rest.iter().position(is_end).unwrap_or(rest.len());
                Some(())
            }
        }
    }

    /// The fields of an object or the values of a list, up to `end`.
    fn list(&mut self, end: u8) -> Option<()> {
        self.at += 1;
        let mut index = 0_usize;
        while self.next()? != end {
            let name = if end == b'}' {
                self.field()?
            } else {
                index.to_string()
            };
            self.place.push(name);
            self.value()?;
            self.place.pop();
            index += 1;
            if self.next()? == b',' {
                self.at += 1;
            }
        }
        self.at += 1;
        Some(())
    }

    /// The name of a field, past its colon.
    fn field(&mut self) -> Option<String> {
        let range = self.text()?;
        let name = serde_json::from_slice(&self.json[range]).ok()?;
        (self.next()? == b':').then(|| self.at += 1)?;
        Some(name)
    }

    /// The place of a text with its quotes, past which the walk goes on.
    fn text(&mut self) -> Option<Range<usize>> {
        let start = self.at;
        self.at += 1;
        loop {
            match self.json.get(self.at)? {
                b'\\' => self.at += 2,
                b'"' => break,
                _ => self.at += 1,
            }
        }
        self.at += 1;
        Some(start..self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(place: &str, old: &str, new: &str) -> (Vec<String>, OldAndNew) {
        let place = place.split('/').map(str::to_owned).collect();
        (place, (old.to_owned(), new.to_owned()))
    }

    /// Criterion 6: only the texts at the places change. Spaces, the order of the fields, the
    /// form of the numbers and of other texts stay.
    #[test]
    fn req_editor_299_only_the_texts_at_the_places_change() {
        let json = "{ \"b\" : [1.50, {\"a\\\"b\":\"x\"} ,\"x\"],\r\n\t\"a\":\"\\u0041 \\\\\", \"e\": [], \"n\": null }\n\n";
        let new = BTreeMap::from([at("b/1/a\"b", "x", "new \"name\""), at("a", "A \\", "ä")]);
        let expected = "{ \"b\" : [1.50, {\"a\\\"b\":\"new \\\"name\\\"\"} ,\"x\"],\r\n\t\"a\":\"ä\", \"e\": [], \"n\": null }\n\n";
        assert_eq!(with_texts(json, &new).as_deref(), Some(expected));
        assert_eq!(with_texts(json, &BTreeMap::new()).as_deref(), Some(json));
    }

    #[test]
    fn a_place_that_is_not_there_or_twice_or_has_another_text_changes_nothing() {
        let missing = BTreeMap::from([at("b", "x", "new")]);
        assert_eq!(with_texts(r#"{"a":"x"}"#, &missing), None);
        let twice = BTreeMap::from([at("a", "x", "new")]);
        assert_eq!(with_texts(r#"{"a":"x","a":"y"}"#, &twice), None);
        assert_eq!(with_texts(r#"{"a":1}"#, &twice), None);
        assert_eq!(with_texts(r#"{"a":"y"}"#, &twice), None);
    }
}
