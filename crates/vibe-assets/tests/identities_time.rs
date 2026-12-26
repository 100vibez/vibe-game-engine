//! How long the engine takes to read the identities of many assets (ADR-0189, "When the table
//! is read").

use std::path::{Path, PathBuf};
use std::time::Instant;

use vibe_assets::{AssetRoot, AssetTypeId, ImportSettings, VMeta};

/// Writes the `.vmeta` files of `folders` times `each` pictures under `root`, as the editor
/// writes them.
fn write(root: &Path, folders: usize, each: usize) {
    for folder in 0..folders {
        let folder_path = root.join(format!("{folder:03}"));
        std::fs::create_dir_all(&folder_path).expect("the folder can be made");
        for file in 0..each {
            let mut vmeta = VMeta::generate(AssetTypeId::Texture2D);
            vmeta.import = ImportSettings::texture();
            let name = format!("{}.png.vmeta", folder * each + file);
            vmeta
                .save(folder_path.join(name))
                .expect("the file is written");
        }
    }
}

/// The time of three readings of the `.vmeta` files under the folder that `VIBE_VMETA_FOLDER`
/// names, one after the other in one program. It sets no limit.
///
/// A folder that is not there is made first, with 10,000 files in 100 folders. The test cannot
/// make the system forget the files: for the first reading after the start of a computer, put
/// the folder on a file system that is mounted anew before the run. Run it with
/// `VIBE_VMETA_FOLDER=<folder> cargo test --release -p vibe-assets --test identities_time req_asset_014_time_of_reading_the_identities_under_a_folder -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn req_asset_014_time_of_reading_the_identities_under_a_folder() {
    let Some(folder) = std::env::var_os("VIBE_VMETA_FOLDER").map(PathBuf::from) else {
        println!("VIBE_VMETA_FOLDER names no folder: nothing is measured");
        return;
    };
    if !folder.exists() {
        write(&folder, 100, 100);
        println!("made 10,000 files under {}", folder.display());
    }
    for reading in ["first", "second", "third"] {
        let start = Instant::now();
        let read = AssetRoot::new(&folder).scan_identities();
        let seconds = start.elapsed().as_secs_f64();
        let found = read.expect("the folder can be read").is_some();
        assert!(found, "a folder has identities that come from files");
        println!("{reading} reading: {seconds:.4} s");
    }
}
