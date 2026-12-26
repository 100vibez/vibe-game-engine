//! The question before a move of a file that something names by its path (REQ-EDITOR-276).

use std::path::{Path, PathBuf};

use egui::RichText;

use super::{Answer, CANCEL};
use crate::session::move_asset::{MovePlan, PathUser, UserPlace};
use crate::shell::icons;
use crate::shell::theme::{self, tokens, ButtonKind};

/// The height of the list, in points: a longer one scrolls.
pub(in crate::shell::dialogs) const LIST_HEIGHT: f32 = 168.0;
/// The height of the list of the files that cannot be read.
pub(in crate::shell::dialogs) const UNREAD_HEIGHT: f32 = 56.0;
/// How many files are named in a sentence; more are counted.
const IN_A_SENTENCE: usize = 3;

/// The places in one file that name one file which moves.
pub(in crate::shell::dialogs) struct Row<'a> {
    file: &'a Path,
    named: &'a Path,
    places: Vec<&'a UserPlace>,
}

/// A move that waits for the answer of the person.
pub(in crate::shell::dialogs) struct Question {
    pub(super) plan: MovePlan,
    /// Rename or Move, as the person asked.
    pub(super) verb: &'static str,
    /// What will happen: the new name, or the folder.
    pub(super) effect: String,
}

pub(super) fn ask(ui: &mut egui::Ui, question: &Question) -> Option<Answer> {
    let Question { plan, verb, effect } = question;
    let name = plan.from().file_name().unwrap_or_default();
    let title = format!("{verb} {}?", name.to_string_lossy());
    theme::dialog_title(ui, icons::WARNING, tokens::STATE_WARNING, &title);
    ui.add_space(tokens::SPACE_2);
    ui.label(effect);
    for words in company(plan) {
        ui.label(words);
    }
    let rows = rows_of(plan.by_path());
    let is_unread = |row: &Row<'_>| matches!(row.places[..], [UserPlace::Unreadable(_)]);
    let (unread, named): (Vec<_>, Vec<_>) = rows.into_iter().partition(is_unread);
    if !named.is_empty() {
        ui.label(count(&named, plan.from()));
        list(ui, &named, plan.from(), LIST_HEIGHT);
    }
    if !unread.is_empty() {
        ui.label(match unread.len() {
            1 => "1 file cannot be read and may name it by its path:".to_owned(),
            n => format!("{n} files cannot be read and may name it by its path:"),
        });
        list(ui, &unread, plan.from(), UNREAD_HEIGHT);
    }
    let is_scene = |user: &PathUser| matches!(user.place, UserPlace::Entity(_));
    if plan.by_path().iter().any(is_scene) {
        let hint = "Open and save a scene first, and it names the file by its identity.";
        ui.label(RichText::new(hint).color(tokens::TEXT_SECONDARY));
    }
    let right = [
        (*verb, ButtonKind::Primary),
        (CANCEL, ButtonKind::Secondary),
    ];
    match theme::button_row(ui, &[], &right) {
        Some(CANCEL) => Some(Answer::Cancel),
        Some(_) => Some(Answer::Move),
        None => None,
    }
}

/// What else changes with the move, in sentences.
fn company(plan: &MovePlan) -> Vec<String> {
    let along: Vec<_> = plan
        .along()
        .iter()
        .map(|(from, _)| from.as_path())
        .collect();
    let relinked: Vec<_> = plan.relinked().iter().map(PathBuf::as_path).collect();
    let mut sentences = Vec::new();
    match along.len() {
        0 => {}
        1 => sentences.push(format!("1 file comes along: {}.", names_of(&along))),
        n => sentences.push(format!("{n} files come along: {}.", names_of(&along))),
    }
    match relinked.len() {
        0 => {}
        1 => sentences.push(format!(
            "The links in 1 model change: {}.",
            names_of(&relinked)
        )),
        n => sentences.push(format!(
            "The links in {n} models change: {}.",
            names_of(&relinked)
        )),
    }
    sentences
}

/// The names of the files, and after the first ones how many more there are.
pub(in crate::shell::dialogs) fn names_of(files: &[&Path]) -> String {
    let first = files.iter().take(IN_A_SENTENCE).map(|file| name_of(file));
    let names = first.collect::<Vec<_>>().join(", ");
    match files.len().saturating_sub(IN_A_SENTENCE) {
        0 => names,
        more => format!("{names} and {more} more"),
    }
}

fn name_of(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// A list, with a bar, and a fade at the edge where it goes on. `asset` is what moves.
pub(in crate::shell::dialogs) fn list(
    ui: &mut egui::Ui,
    rows: &[Row<'_>],
    asset: &Path,
    height: f32,
) {
    let frame = egui::Frame::new()
        .fill(tokens::BG_INPUT)
        .corner_radius(tokens::RADIUS_FIELD)
        .inner_margin(tokens::SPACE_8);
    frame.show(ui, |ui| {
        // The bar shows also while the pointer is elsewhere.
        let mut scroll = ui.spacing().scroll;
        scroll.dormant_handle_opacity = scroll.active_handle_opacity;
        ui.spacing_mut().scroll = scroll;
        let area = egui::ScrollArea::vertical()
            .id_salt(height.to_bits())
            .max_height(height)
            .auto_shrink([false, true]);
        let output = area.show(ui, |ui| {
            for row in rows {
                show_row(ui, row, asset);
            }
        });
        theme::paint_scroll_fades(ui, &output, tokens::BG_INPUT);
    });
}

/// One line of the list: the file, where in it, and what it names when that is not the asset.
fn show_row(ui: &mut egui::Ui, row: &Row<'_>, asset: &Path) {
    let mut words = in_words(&row.places);
    if row.named != asset {
        words = format!("names {}: {words}", name_of(row.named));
    }
    let tip = format!("{}\n{words}", row.file.display());
    let shown = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_8;
        ui.label(name_of(row.file));
        let words = RichText::new(words).color(tokens::TEXT_SECONDARY);
        ui.add(egui::Label::new(words).truncate());
    });
    shown.response.on_hover_text(tip);
}

/// One row for each file and what it names. `users` has the places of one row together.
pub(in crate::shell::dialogs) fn rows_of(users: &[PathUser]) -> Vec<Row<'_>> {
    let rows = users.chunk_by(|a, b| a.file == b.file && a.named == b.named);
    rows.map(|users| Row {
        file: &users[0].file,
        named: &users[0].named,
        places: users.iter().map(|user| &user.place).collect(),
    })
    .collect()
}

/// How many files name what moves.
fn count(rows: &[Row<'_>], asset: &Path) -> String {
    let files = rows.chunk_by(|a, b| a.file == b.file).count();
    let what = if rows.iter().all(|row| row.named == asset) {
        "it by its path"
    } else {
        "it or a file that comes along by the path"
    };
    match files {
        1 => format!("1 file names {what} and will not find it afterwards:"),
        n => format!("{n} files name {what} and will not find it afterwards:"),
    }
}

/// Where a file names the asset: "lines 1 to 5, 9", "entities Wall, Floor".
fn in_words(places: &[&UserPlace]) -> String {
    let (mut lines, mut entities, mut words) = (Vec::new(), Vec::new(), Vec::new());
    for place in places {
        match place {
            UserPlace::Line(line) => lines.push(*line),
            UserPlace::Entity(name) => entities.push(name.as_str()),
            UserPlace::OtherField => words.push("a field that is not known as an asset".to_owned()),
            UserPlace::Link => words.push("a link of the model".to_owned()),
            UserPlace::StartScene => words.push("the project starts with it".to_owned()),
            UserPlace::Unreadable(reason) => words.push(reason.clone()),
        }
    }
    match entities.as_slice() {
        [] => {}
        [only] => words.push(format!("entity {only}")),
        all => words.push(format!("entities {}", all.join(", "))),
    }
    match lines.as_slice() {
        [] => {}
        [only] => words.push(format!("line {only}")),
        all => words.push(format!("lines {}", ranges(all))),
    }
    words.join(", ")
}

/// `lines`, which go up, with each run of three or more as "1 to 5".
fn ranges(lines: &[usize]) -> String {
    let runs = lines.chunk_by(|a, b| *b == a + 1);
    let words = runs.flat_map(|run| match run {
        [first, _, .., last] => vec![format!("{first} to {last}")],
        few => few.iter().map(usize::to_string).collect(),
    });
    words.collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_276_a_file_has_one_row_for_each_file_that_it_names() {
        let user = |file: &str, named: &str, place| PathUser {
            file: file.into(),
            named: named.into(),
            place,
        };
        let mut users = [1, 2, 3, 5, 6, 9]
            .map(|line| user("a.toml", "cart.gltf", UserPlace::Line(line)))
            .to_vec();
        for entity in ["Wall", "Floor"] {
            let place = UserPlace::Entity(entity.to_owned());
            users.push(user("b.vscene", "cart.gltf", place));
        }
        let asset = Path::new("cart.gltf");
        assert_eq!(
            count(&rows_of(&users), asset),
            "2 files name it by its path and will not find it afterwards:"
        );
        users.push(user("b.vscene", "wood.png", UserPlace::OtherField));
        let rows = rows_of(&users);
        let words: Vec<String> = rows.iter().map(|row| in_words(&row.places)).collect();
        let expected = [
            "lines 1 to 3, 5, 6, 9",
            "entities Wall, Floor",
            "a field that is not known as an asset",
        ];
        assert_eq!(words, expected);
        assert_eq!(
            count(&rows, asset),
            "2 files name it or a file that comes along by the path and will not find it afterwards:"
        );
    }

    #[test]
    fn req_editor_276_a_sentence_names_three_files_and_counts_the_others() {
        let files = ["a/1.png", "2.png", "3.png", "4.png", "5.png"].map(Path::new);
        assert_eq!(names_of(&files[..3]), "1.png, 2.png, 3.png");
        assert_eq!(names_of(&files), "1.png, 2.png, 3.png and 2 more");
    }
}
