//! Writes the results as a page for the browser, and as Markdown for issues.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use crate::compare::{Difference, KnownResult};
use crate::scenes::Scene;

/// What was found for one scene.
pub struct Entry<'a> {
    pub scene: &'a Scene,
    pub difference: Difference,
    /// FLIP: what a person sees of the difference.
    pub seen: f32,
    /// What is left in the reference.
    pub noise: f32,
    pub known: Vec<KnownResult>,
}

const HEADINGS: [&str; 6] = [
    "Scene",
    "Brightness",
    "Mean difference",
    "Squared error",
    "FLIP",
    "Noise of the reference",
];

const LEGEND: &str = "From top to bottom: path tracer, engine, difference. Red is too bright, \
                      blue is too dark, and black is right.";

const STYLE: &str = "body{background:#181818;color:#eee;font:17px/1.5 system-ui;\
                     max-width:1000px;margin:2rem auto;padding:0 1rem}\
                     img{max-width:100%}table{border-collapse:collapse}\
                     td,th{padding:.2rem .8rem;border:1px solid #555;text-align:left}\
                     a{color:#9cf}h2{margin-top:3rem}";

impl Entry<'_> {
    /// The numbers, in the order of the headings.
    fn cells(&self) -> [String; 6] {
        [
            self.scene.name.to_string(),
            format!("{:.1}%", self.difference.brightness * 100.0),
            format!("{:.1}%", self.difference.mean * 100.0),
            format!("{:.4}", self.difference.squared),
            format!("{:.4}", self.seen),
            format!("{:.2}%", self.noise * 100.0),
        ]
    }

    /// One row of a Markdown table.
    pub fn row(&self) -> String {
        format!("| {} |", self.cells().join(" | "))
    }

    /// Places with a known answer, as rows of a table.
    fn known_rows(&self) -> Vec<[String; 4]> {
        let places = self.scene.known.iter().zip(&self.known);
        places
            .map(|(known, result)| {
                [
                    format!("{:?}: {}", known.place, known.reason),
                    format!("{:.3}", result.expected),
                    format!("{:.3}", result.reference),
                    format!("{:.3}", result.engine),
                ]
            })
            .collect()
    }
}

const KNOWN_HEADINGS: [&str; 4] = ["Place", "Known", "Path tracer", "Engine"];

/// Writes both reports into a folder, and returns the path of the page.
pub fn write(folder: &Path, check: &str, entries: &[Entry]) -> Result<PathBuf, String> {
    let page = folder.join("report.html");
    std::fs::write(&page, html(check, entries)).map_err(|err| err.to_string())?;
    std::fs::write(folder.join("report.md"), markdown(check, entries))
        .map_err(|err| err.to_string())?;
    Ok(page)
}

fn markdown(check: &str, entries: &[Entry]) -> String {
    let heading = |names: &[&str]| {
        format!(
            "| {} |\n|{}\n",
            names.join(" | "),
            "---|".repeat(names.len())
        )
    };
    let mut text = format!("# Comparison with a path tracer\n\n{}", heading(&HEADINGS));
    for entry in entries {
        let _ = writeln!(text, "{}", entry.row());
    }
    for entry in entries.iter().filter(|entry| !entry.known.is_empty()) {
        let _ = write!(
            text,
            "\n## {}\n\n{}",
            entry.scene.name,
            heading(&KNOWN_HEADINGS)
        );
        for cells in entry.known_rows() {
            let _ = writeln!(text, "| {} |", cells.join(" | "));
        }
    }
    let _ = write!(
        text,
        "\n## Check of the path tracer\n\n```text\n{check}\n```\n"
    );
    text
}

fn html(check: &str, entries: &[Entry]) -> String {
    let row = |tag: &str, cells: &[String]| {
        let between = format!("</{tag}><{tag}>");
        format!("<tr><{tag}>{}</{tag}></tr>", cells.join(&between))
    };
    let table = |headings: &[&str], rows: Vec<String>| {
        let headings: Vec<_> = headings.iter().map(ToString::to_string).collect();
        format!("<table>{}{}</table>", row("th", &headings), rows.concat())
    };
    let summary = entries.iter().map(|entry| {
        let mut cells = entry.cells();
        cells[0] = format!("<a href=\"#{0}\">{0}</a>", cells[0]);
        row("td", &cells)
    });
    let mut text = format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\">\
         <title>Comparison with a path tracer</title><style>{STYLE}</style>\
         <h1>Comparison with a path tracer</h1>{}<p>{LEGEND}</p>",
        table(&HEADINGS, summary.collect())
    );
    for entry in entries {
        let Scene { name, purpose, .. } = entry.scene;
        let _ = write!(text, "<h2 id=\"{name}\">{name}</h2><p>{purpose}.</p>");
        if !entry.known.is_empty() {
            let rows = entry.known_rows();
            let rows = rows.iter().map(|cells| row("td", cells)).collect();
            text.push_str(&table(&KNOWN_HEADINGS, rows));
        }
        let _ = write!(text, "<p><img src=\"{name}.png\" alt=\"{LEGEND}\"></p>");
    }
    let _ = write!(
        text,
        "<h2>Check of the path tracer</h2><pre>{check}</pre></html>"
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-019, criterion 8
    #[test]
    fn both_reports_have_all_numbers() {
        let scenes = crate::scenes::all(None);
        let scene = scenes.iter().find(|scene| scene.known.len() == 5);
        let entry = Entry {
            scene: scene.expect("a scene with known places"),
            difference: Difference {
                brightness: 0.5,
                mean: 0.25,
                squared: 0.125,
            },
            seen: 0.0625,
            noise: 0.001,
            known: vec![KnownResult {
                expected: 0.111,
                reference: 0.222,
                engine: 0.333,
            }],
        };
        let name = entry.scene.name;
        let entries = [entry];
        for text in [markdown("CHECK OK", &entries), html("CHECK OK", &entries)] {
            for part in [
                name, "50.0%", "25.0%", "0.1250", "0.0625", "0.10%", "0.333", "CHECK OK",
            ] {
                assert!(text.contains(part), "{part} is missing in {text}");
            }
        }
    }
}
