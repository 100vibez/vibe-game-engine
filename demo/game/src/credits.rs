//! The End (REQ-DEMO-017): thanks, the authors of the content and the way back to the title.
//!
//! `Scenes/End.vscene` has a menu with a [`Credits`] component. Its last label shows one page
//! of the credits, which the demo writes from the manifest of the content,
//! `scripts/fetch_demo_content.json`: the list that `demo/project/CREDITS.md` is written
//! from too. The manifest is part of the program, so the credits are the same without the
//! fetched content and in a build without the repository. Next and Previous turn the pages
//! only when the player presses them; Main menu returns to the title. A manifest that cannot
//! be read gives one page that says so, and the End works as ever.

use vibe_engine::advanced::serde::{Deserialize, Serialize};
use vibe_engine::ecs::{Entity, EventReader, Without};
use vibe_engine::prelude::*;
use vibe_engine::ui::MenuItem;
use vibe_engine::Staged;

use crate::mode::Mode;

/// The manifest of the content, as the program was built.
pub const MANIFEST: &str = include_str!("../../../scripts/fetch_demo_content.json");

/// The button that shows the next page of the credits.
pub const NEXT: &str = "credits_next";
/// The button that shows the page before.
pub const PREVIOUS: &str = "credits_previous";

/// The most characters of a line of the credits; a longer text is broken between words.
pub const LINE_LENGTH: usize = 80;

/// The most lines of a page, with the line that numbers it. An entry is never split.
pub const PAGE_LINES: usize = 17;

/// A menu whose last label shows the credits, a page at a time. Named in the End scene.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct Credits {}
vibe_engine::component!(Credits);

/// The page of the credits that a [`Credits`] menu shows, counted from 0. Kept by the demo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CreditsPage(pub usize);
vibe_engine::component!(CreditsPage);

/// One item of the manifest, as the credits name it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct Credit {
    /// The name of the content.
    pub name: String,
    /// The authors, as the manifest writes them.
    pub author: String,
    /// A notice that goes with the authors, if the item has one.
    #[serde(default)]
    pub notice: Option<String>,
    /// Where the content comes from.
    pub source: String,
    /// The licence, by its identifier, such as `CC0-1.0`.
    pub licence: String,
}

#[derive(Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
struct Manifest {
    items: Vec<Credit>,
}

impl Credit {
    /// The lines that show the item: its name, its authors, its notice, and its licence with
    /// its source, each broken at [`LINE_LENGTH`].
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut lines = wrap(&self.name);
        lines.extend(wrap(&format!("by {}", self.author)));
        if let Some(notice) = &self.notice {
            lines.extend(wrap(notice));
        }
        lines.extend(wrap(&format!("{}  {}", self.licence, self.source)));
        lines
    }
}

/// The items of a manifest, in its order.
///
/// # Errors
///
/// When the manifest is no JSON, or an item lacks a name, author, source or licence.
pub fn read_credits(manifest: &str) -> Result<Vec<Credit>, String> {
    let manifest: Manifest = serde_json::from_str(manifest).map_err(|error| error.to_string())?;
    Ok(manifest.items)
}

/// The pages of the credits that a manifest gives: the [`pages`] of its items, or else one
/// page that says why they cannot be shown, when the manifest cannot be read or has no items.
#[must_use]
pub fn manifest_pages(manifest: &str) -> Vec<String> {
    match read_credits(manifest) {
        Ok(credits) if !credits.is_empty() => pages(&credits),
        Ok(_) => vec![unreadable("it lists no content")],
        Err(error) => vec![unreadable(&error)],
    }
}

/// The pages of the credits of the demo, from [`MANIFEST`].
#[must_use]
pub fn demo_pages() -> Vec<String> {
    manifest_pages(MANIFEST)
}

/// The start of the page that the End shows when it cannot show the credits.
pub const UNREADABLE: &str = "The authors of the content cannot be listed:";

/// The page that says why the credits cannot be shown, within [`PAGE_LINES`].
fn unreadable(why: &str) -> String {
    let text = format!("{UNREADABLE} the list built into the game is damaged ({why}).");
    let lines = std::iter::once("Credits".to_owned()).chain(wrap(&text));
    lines.take(PAGE_LINES).collect::<Vec<_>>().join("\n")
}

/// The pages of the credits: entries in order, a blank line between two, each page under a
/// line that numbers it, at most [`PAGE_LINES`] lines in all.
#[must_use]
pub fn pages(credits: &[Credit]) -> Vec<String> {
    let mut groups: Vec<Vec<String>> = Vec::new();
    for credit in credits {
        let lines = credit.lines();
        let fits = groups
            .last()
            .is_some_and(|page| 1 + page.len() + 1 + lines.len() <= PAGE_LINES);
        match groups.last_mut() {
            Some(page) if fits => {
                page.push(String::new());
                page.extend(lines);
            }
            _ => groups.push(lines),
        }
    }
    let count = groups.len();
    let numbered = groups.into_iter().enumerate().map(|(index, lines)| {
        let head = format!("Credits {} of {count}", index + 1);
        std::iter::once(head)
            .chain(lines)
            .collect::<Vec<_>>()
            .join("\n")
    });
    numbered.collect()
}

/// Breaks a text between words into lines of at most [`LINE_LENGTH`] characters. A word
/// longer than that is a line of its own.
fn wrap(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= LINE_LENGTH => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// The pages of the credits that the End shows, made once: those of [`MANIFEST`], unless a
/// game is given others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditPages(pub Vec<String>);
vibe_engine::resource!(CreditPages);

impl CreditPages {
    /// The pages of the credits that `manifest` gives ([`manifest_pages`]).
    #[must_use]
    pub fn from_manifest(manifest: &str) -> Self {
        Self(manifest_pages(manifest))
    }
}

impl Default for CreditPages {
    fn default() -> Self {
        Self(demo_pages())
    }
}

/// The End is shown: a level that has a [`Credits`] menu is the End, which is not played.
pub(crate) fn enter_ending(
    mut mode: ResMut<Mode>,
    menus: Query<(), (With<Credits>, Without<Staged>)>,
) {
    if *mode == Mode::Playing && !menus.is_empty() {
        *mode = Mode::Ending;
    }
}

/// Writes the page of each [`Credits`] menu, staged ones as well so that the first picture
/// of the End shows the credits, and turns the pages when Next or Previous is pressed.
pub(crate) fn turn_pages(
    mode: Res<Mode>,
    pages: Res<CreditPages>,
    mut pressed: EventReader<MenuPressed>,
    mut menus: Query<(Entity, &mut Menu, Option<&mut CreditsPage>), With<Credits>>,
    mut commands: Commands,
) {
    let step = pressed
        .read()
        .fold(0_isize, |step, press| match press.button.as_str() {
            NEXT => step + 1,
            PREVIOUS => step - 1,
            _ => step,
        });
    let step = if *mode == Mode::Ending { step } else { 0 };
    let last = pages.0.len().saturating_sub(1);
    for (entity, mut menu, page) in menus.iter_mut() {
        let at = match page {
            Some(mut page) => {
                let turned = page.0.saturating_add_signed(step).min(last);
                if page.0 != turned {
                    page.0 = turned;
                }
                turned
            }
            None => {
                commands.insert(entity, CreditsPage(0));
                0
            }
        };
        let Some(text) = pages.0.get(at) else {
            continue;
        };
        if shown(&menu) != Some(text.as_str()) {
            show(&mut menu, text);
        }
    }
}

/// The text of the last label of the menu, where the credits are.
#[must_use]
pub fn shown(menu: &Menu) -> Option<&str> {
    menu.items.iter().rev().find_map(|item| match item {
        MenuItem::Label { text } => Some(text.as_str()),
        MenuItem::Button { .. } => None,
    })
}

/// Puts the page into the last label of the menu.
pub fn show(menu: &mut Menu, page: &str) {
    let label = menu.items.iter_mut().rev().find_map(|item| match item {
        MenuItem::Label { text } => Some(text),
        MenuItem::Button { .. } => None,
    });
    if let Some(label) = label {
        page.clone_into(label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_demo_017_credits_of_a_damaged_manifest_say_so() {
        for manifest in ["{ \"items\": [", "{ \"items\": [] }", "{ \"items\": [{}] }"] {
            let pages = manifest_pages(manifest);
            assert_eq!(pages.len(), 1, "{pages:?}");
            let mut lines = pages[0].lines();
            assert_eq!(lines.next(), Some("Credits"));
            assert!(lines
                .next()
                .is_some_and(|line| line.starts_with(UNREADABLE)));
            assert!(pages[0]
                .lines()
                .all(|line| line.chars().count() <= LINE_LENGTH));
            assert!(pages[0].lines().count() <= PAGE_LINES);
        }
        assert!(demo_pages()[0].starts_with("Credits 1 of "));
    }
}
