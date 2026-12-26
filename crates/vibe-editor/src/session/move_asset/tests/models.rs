//! A glTF model and its files stay together (criterion 2).

use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::{Desk, FailingDisk, MoveError, UserPlace};
use crate::session::move_asset::models::Model;

const CART: &str = "Content/Models/cart.gltf";

impl Desk {
    /// Two models in one folder: they share a buffer and a picture, and the cart has a picture
    /// of its own in a folder, whose link is escaped.
    pub(super) fn with_models(&self) {
        for folder in ["Content/Models/own files", "Content/Shared"] {
            fs::create_dir_all(self.path(folder)).expect("a folder");
        }
        self.write("Content/Models/both.bin", "both");
        self.write("Content/Models/own files/wood ä.png", "wood");
        self.write("Content/Models/wheel.bin", "wheel");
        self.write("Content/Shared/rust.png", "rust");
        let cart = "{ \"buffers\" : [{\"uri\":\"both.bin\", \"byteLength\":4.0},{\"uri\":\"wheel.bin\"}],\n\
             \"images\":[{\"uri\":\"own%20files/wood%20%C3%A4.png\"},{\"uri\":\"../Shared/rust.png\"},\
             {\"uri\":\"data:image/png;base64,AQID\"},{\"uri\":\"gone.png\"}]}\n";
        self.write(CART, cart);
        let barrow = r#"{"buffers":[{"uri":"both.bin"}],"images":[{"uri":"../Shared/rust.png"}]}"#;
        self.write("Content/Models/barrow.gltf", barrow);
    }

    /// What the files say that a model names.
    pub(super) fn read_by(&self, model: &str) -> Vec<String> {
        let model = Model::read(&self.path(model)).expect("a model");
        let read = |file: &&Path| fs::read_to_string(file).expect("the file");
        let mut read: Vec<_> = model.files().iter().map(read).collect();
        read.sort();
        read
    }
}

#[test]
fn req_editor_276_a_model_takes_what_only_it_uses() {
    let mut desk = Desk::new();
    desk.with_models();
    let barrow = fs::read(desk.path("Content/Models/barrow.gltf")).expect("the model");

    desk.move_to(CART, "Content/Art", "wagon.gltf")
        .expect("moved");

    let all = ["both", "rust", "wheel", "wood"];
    assert_eq!(desk.read_by("Content/Art/wagon.gltf"), all);
    assert_eq!(desk.read_by("Content/Models/barrow.gltf"), ["both", "rust"]);
    let after = fs::read(desk.path("Content/Models/barrow.gltf")).expect("the model");
    assert_eq!(after, barrow, "a model whose files stay is not written");
    for file in ["wheel.bin", "own files/wood ä.png"] {
        assert!(desk.path("Content/Art").join(file).is_file(), "{file}");
        assert!(!desk.path("Content/Models").join(file).exists(), "{file}");
    }
    let text = fs::read_to_string(desk.path("Content/Art/wagon.gltf")).expect("the model");
    let start = "{ \"buffers\" : [{\"uri\":\"../Models/both.bin\", \"byteLength\":4.0},{\"uri\":\"wheel.bin\"}],\n";
    assert!(text.starts_with(start), "{text}");
    assert!(text.contains("own%20files/wood%20%C3%A4.png"), "{text}");
}

/// A picture that two models use: both name it at its new place.
#[test]
fn req_editor_276_models_follow_a_picture_that_moves() {
    let mut desk = Desk::new();
    desk.with_models();
    let rust = "Content/Shared/rust.png";
    desk.move_to(rust, "Content/Models/own files", "ro st#.png")
        .expect("moved");
    assert_eq!(desk.read_by(CART), ["both", "rust", "wheel", "wood"]);
    assert_eq!(desk.read_by("Content/Models/barrow.gltf"), ["both", "rust"]);
    let text = fs::read_to_string(desk.path(CART)).expect("the model");
    assert!(text.contains("\"own%20files/ro%20st%23.png\""), "{text}");
}

/// A model with a new name in its folder keeps its files and its bytes.
#[test]
fn req_editor_276_a_renamed_model_keeps_its_links() {
    let mut desk = Desk::new();
    desk.with_models();
    let before = fs::read(desk.path(CART)).expect("the model");
    desk.move_to(CART, "Content/Models", "wagon.gltf")
        .expect("moved");
    let after = fs::read(desk.path("Content/Models/wagon.gltf")).expect("the model");
    assert_eq!(after, before);
    assert!(desk.path("Content/Models/wheel.bin").is_file());
}

/// What cannot be kept true is refused or in the list.
#[test]
fn req_editor_276_links_that_cannot_change_stop_the_move() {
    let desk = Desk::new();
    desk.with_models();
    let json = r#"{"images":[{"uri":"../Shared/rust.png"}]}"#;
    let mut glb = b"glTF\x02\0\0\0\0\0\0\0".to_vec();
    glb.extend(u32::try_from(json.len()).expect("small").to_le_bytes());
    glb.extend(b"JSON");
    glb.extend(json.as_bytes());
    fs::write(desk.path("Content/Models/box.glb"), glb).expect("a model");
    let refused = desk.plan("Content/Shared/rust.png", "Content/Art", "rust.png");
    let refused = refused.expect_err("a link in a .glb");
    let reason = "box.glb names rust.png, and a link inside a .glb cannot be changed";
    assert_eq!(refused, reason);

    desk.write("Content/Art/wheel.bin", "taken");
    let refused = desk.plan(CART, "Content/Art", "cart.gltf");
    assert_eq!(refused, Err("wheel.bin exists already".to_owned()));

    desk.write("Content/Models/broken.gltf", "{");
    let refused = desk.plan("Content/Models/broken.gltf", "Content", "b.gltf");
    assert!(refused.is_err(), "its links are not known");
    let plan = desk.plan("Content/hero.png", "Content/Art", "hero.png");
    let plan = plan.expect("free").expect("a move");
    let [user] = plan.by_path() else {
        panic!("{:?}", plan.by_path());
    };
    assert!(user.file.ends_with("broken.gltf"));
    assert!(matches!(user.place, UserPlace::Unreadable(_)));
}

/// Criterion 3: what comes along is known, who names it by its path is in the list with it, and
/// the Console says it after the move.
#[test]
fn req_editor_276_the_files_that_come_along_are_named() {
    let mut desk = Desk::new();
    desk.with_models();
    let wood = "Content/Models/own files/wood ä.png";
    let sheet = format!("picture = \"{wood}\"\nmodel = \"{CART}\"\n");
    desk.write("Content/Art/a.vsheet", &sheet);
    let plan = desk.plan(CART, "Content/Art", "cart.gltf");
    let plan = plan.expect("free").expect("a move");
    let along: Vec<_> = plan.along().iter().map(|(from, _)| from.clone()).collect();
    let expected = [desk.path(wood), desk.path("Content/Models/wheel.bin")];
    assert_eq!(along, expected);
    let named: Vec<_> = (plan.by_path().iter())
        .map(|user| (user.named.clone(), user.place.clone()))
        .collect();
    let expected = [
        (desk.path(CART), UserPlace::Line(2)),
        (desk.path(wood), UserPlace::Line(1)),
    ];
    assert_eq!(named, expected);
    desk.session.take_notices();
    desk.session.move_asset(&plan).expect("moved");
    let notices = desk.session.take_notices();
    let told = "With it came Content/Art/own files/wood ä.png, Content/Art/wheel.bin";
    assert!(
        notices.iter().any(|notice| notice.message.ends_with(told)),
        "{notices:?}"
    );

    let plan = desk.plan("Content/Shared/rust.png", "Content/Art", "rust.png");
    let plan = plan.expect("free").expect("a move");
    let relinked = ["Content/Art/cart.gltf", "Content/Models/barrow.gltf"];
    let mut found = plan.relinked().to_vec();
    found.sort();
    assert_eq!(found, relinked.map(|model| desk.path(model)));
}

/// Criterion 9 for a write: the second of two models cannot be written, and the first gets its
/// old text back.
#[test]
fn req_editor_276_a_write_that_fails_puts_the_files_back() {
    let mut desk = Desk::new();
    desk.with_models();
    let before = desk.files();
    let disk = FailingDisk {
        writes: vec![2],
        ..FailingDisk::default()
    };
    desk.session.set_move_disk(Arc::new(disk));
    let failed = desk.move_to("Content/Shared/rust.png", "Content/Art", "rust.png");
    let Err(MoveError::Failed(failure)) = failed else {
        panic!("{failed:?}");
    };
    assert!(failure.left.is_empty(), "{failure:?}");
    assert_eq!(desk.files(), before);
}
