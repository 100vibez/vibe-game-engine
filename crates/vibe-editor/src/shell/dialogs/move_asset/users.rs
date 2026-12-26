//! The question before a move of a file that something names by its path (REQ-EDITOR-276).

use std::path::Path;

use egui::RichText;

use super::{Answer, CANCEL};
use crate::session::move_asset::{MovePlan, PathUser, UserPlace};
use crate::shell::icons;
use crate::shell::theme::{self, tokens, ButtonKind};

/// The height of the list, in points: a longer one scrolls.
const LIST_HEIGHT: f32 = 168.0;

/// A file with the places in it that name the asset.
type FileUses<'a> = (&'a Path, Vec<&'a UserPlace>);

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
    let files = by_file(plan.by_path());
    ui.label(count(&files));
    list(ui, &files);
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

/// The list, with a bar, and a fade at the edge where it goes on.
fn list(ui: &mut egui::Ui, files: &[FileUses<'_>]) {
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
            .max_height(LIST_HEIGHT)
            .auto_shrink([false, true]);
        let output = area.show(ui, |ui| {
            for (file, places) in files {
                row(ui, file, places);
            }
        });
        theme::paint_scroll_fades(ui, &output, tokens::BG_INPUT);
    });
}

/// One line of the list: the file, and where in it.
fn row(ui: &mut egui::Ui, file: &Path, places: &[&UserPlace]) {
    let words = in_words(places);
    let mut tip = format!("{}\n{words}", file.display());
    for place in places {
        if let UserPlace::Unreadable(reason) = place {
            tip = format!("{tip}\n{reason}");
        }
    }
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_8;
        ui.label(file.file_name().unwrap_or_default().to_string_lossy());
        let words = RichText::new(words).color(tokens::TEXT_SECONDARY);
        ui.add(egui::Label::new(words).truncate());
    });
    row.response.on_hover_text(tip);
}

/// The places of each file. `users` has the places of one file together.
fn by_file(users: &[PathUser]) -> Vec<FileUses<'_>> {
    let files = users.chunk_by(|a, b| a.file == b.file);
    files
        .map(|users| {
            let places = users.iter().map(|user| &user.place).collect();
            (users[0].file.as_path(), places)
        })
        .collect()
}

/// How many files name the asset, and how many may.
fn count(files: &[FileUses<'_>]) -> String {
    let is_unread = |place: &&UserPlace| matches!(place, UserPlace::Unreadable(_));
    let unread = files
        .iter()
        .filter(|(_, places)| places.iter().all(is_unread));
    let unread = unread.count();
    let named = match files.len() - unread {
        0 => String::new(),
        1 => "1 file names it by its path and will not find it afterwards.".to_owned(),
        n => format!("{n} files name it by its path and will not find it afterwards."),
    };
    let unread = match unread {
        0 => String::new(),
        1 => "1 file cannot be read and may name it by its path.".to_owned(),
        n => format!("{n} files cannot be read and may name it by its path."),
    };
    format!("{named} {unread}").trim().to_owned()
}

/// Where a file names the asset: "lines 1 to 5, 9", "entities Wall, Floor".
fn in_words(places: &[&UserPlace]) -> String {
    let (mut lines, mut entities, mut words) = (Vec::new(), Vec::new(), Vec::new());
    for place in places {
        match place {
            UserPlace::Line(line) => lines.push(*line),
            UserPlace::Entity(name) => entities.push(name.as_str()),
            UserPlace::OtherField => words.push("a field that is not known as an asset".to_owned()),
            UserPlace::Unreadable(_) => words.push("cannot be read".to_owned()),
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
    fn req_editor_276_a_file_has_one_row_with_its_places() {
        let user = |file: &str, place| PathUser {
            file: file.into(),
            place,
        };
        let mut users = [1, 2, 3, 5, 6, 9]
            .map(|line| user("a.toml", UserPlace::Line(line)))
            .to_vec();
        users.push(user("b.vscene", UserPlace::Entity("Wall".into())));
        users.push(user("b.vscene", UserPlace::Entity("Floor".into())));
        users.push(user("c.glb", UserPlace::Unreadable("no model".into())));
        let files = by_file(&users);
        let rows: Vec<String> = files.iter().map(|(_, places)| in_words(places)).collect();
        let expected = [
            "lines 1 to 3, 5, 6, 9",
            "entities Wall, Floor",
            "cannot be read",
        ];
        assert_eq!(rows, expected);
        assert_eq!(
            count(&files),
            "2 files name it by its path and will not find it afterwards. \
             1 file cannot be read and may name it by its path."
        );
        assert_eq!(
            count(&files[..1]),
            "1 file names it by its path and will not find it afterwards."
        );
    }
}
