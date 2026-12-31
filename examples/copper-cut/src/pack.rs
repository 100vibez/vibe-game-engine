//! Which road the program opens: Fern Weir, whose pack lies beside the program, or the road
//! of the first drive when somebody asks for it. And what is missing, in one line.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The folder of the pack of Fern Weir when `COPPER_ROUTE` names none.
pub const PLACE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fern-weir");
/// What `COPPER_ROUTE` says for the road of the first drive, the 420 m.
pub const FIRST: &str = "first";
/// The files without which a folder is not a pack: its road, what is solid, what is drawn.
const PARTS: [&str; 4] = [
    "collision/route.json",
    "collision/collision.json",
    "collision/collision.bin",
    "copper-cut-420.json",
];
/// The folder of the kits that has the body of the car.
const CAR: &str = "copper-shell-second";

/// The road that is driven: the folder of a pack, or `None` for that of the first drive.
/// `named` is what `COPPER_ROUTE` says, `place` where the pack lies without it, and `kits`
/// where the models of the car are.
///
/// # Errors
///
/// One line for the person who started the program, when the pack or the car is not there.
pub fn chosen(named: Option<&OsStr>, place: &Path, kits: &Path) -> Result<Option<PathBuf>, String> {
    if named == Some(OsStr::new(FIRST)) {
        return Ok(None);
    }
    let folder = named.map_or_else(|| place.to_owned(), PathBuf::from);
    if let Some(part) = PARTS.iter().find(|part| !folder.join(part).is_file()) {
        return Err(format!(
            "The road of Fern Weir is not there: {} has no {part}. Put the folder of the pack \
             there (README, \"Start it\"), or drive the old 420 m with COPPER_ROUTE={FIRST}.",
            folder.display()
        ));
    }
    if !kits.join(CAR).is_dir() {
        return Err(format!(
            "The models of the car are not there: {} has no {CAR}. Unpack them with \
             unpack-kits.py (README, \"Start it\").",
            kits.display()
        ));
    }
    Ok(Some(folder))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A folder of its own for a test, empty at its start.
    fn empty(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("copper-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        folder
    }

    /// A pack and kits, each with the files that are asked for.
    fn whole(at: &Path) -> (PathBuf, PathBuf) {
        let (pack, kits) = (at.join("fern-weir"), at.join("kits"));
        fs::create_dir_all(pack.join("collision")).expect("a folder");
        fs::create_dir_all(kits.join(CAR)).expect("a folder");
        for part in PARTS {
            fs::write(pack.join(part), "{}").expect("a file");
        }
        (pack, kits)
    }

    #[test]
    fn fern_weir_is_driven_when_its_pack_is_in_its_place() {
        let at = empty("whole");
        let (pack, kits) = whole(&at);
        assert_eq!(chosen(None, &pack, &kits), Ok(Some(pack.clone())));
        // Another folder can be named, and the old road by its name.
        let other = at.join("no pack here");
        let named = chosen(Some(pack.as_os_str()), &other, &kits);
        assert_eq!(named, Ok(Some(pack)));
        assert_eq!(chosen(Some(OsStr::new(FIRST)), &other, &other), Ok(None));
        fs::remove_dir_all(at).expect("removed");
    }

    #[test]
    fn what_is_missing_is_said_in_one_line_with_its_place() {
        let at = empty("missing");
        let (pack, kits) = whole(&at);
        let none = at.join("nothing");
        let line = chosen(None, &none, &kits).expect_err("there is no pack");
        assert!(line.contains(&none.display().to_string()), "{line}");
        assert!(line.contains("COPPER_ROUTE=first") && !line.contains('\n'));
        let line = chosen(None, &pack, &none).expect_err("there are no kits");
        assert!(line.contains("unpack-kits.py") && !line.contains('\n'));
        // A pack that was copied in part is not driven either.
        fs::remove_file(pack.join("collision/collision.bin")).expect("removed");
        let line = chosen(None, &pack, &kits).expect_err("the pack is not whole");
        assert!(line.contains("collision/collision.bin"), "{line}");
        fs::remove_dir_all(at).expect("removed");
    }
}
