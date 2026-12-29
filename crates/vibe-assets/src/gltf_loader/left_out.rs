//! What a glTF file has that a model does not carry (REQ-ASSET-018, criterion 8).

use std::collections::{BTreeMap, BTreeSet};

use gltf::animation::Property;
use gltf::mesh::Mode;
use gltf::Semantic;

/// The extensions that the reader takes into a model.
const READ: [&str; 5] = [
    super::clear_coat::NAME,
    super::light_through::EXTENSION,
    "KHR_materials_emissive_strength",
    "KHR_materials_transmission",
    "KHR_texture_transform",
];

/// What the file of `document` has that the reader leaves out of the model, each as a short
/// line such as `animations: 2`, in a fixed order.
pub(super) fn of(document: &gltf::Document) -> Vec<String> {
    let mut found = Vec::new();
    let mut count = |count: usize, what: &str| {
        if count > 0 {
            found.push(format!("{what}: {count}"));
        }
    };
    let channels = || document.animations().flat_map(|clip| clip.channels());
    let shapes = channels().filter(|c| c.target().property() == Property::MorphTargetWeights);
    count(shapes.count(), "animation channels of morph targets");
    count(document.skins().count(), "skins");
    count(document.cameras().count(), "cameras");
    count(
        document.scenes().count().saturating_sub(1),
        "scenes besides the one read",
    );
    let parts = || document.meshes().flat_map(|mesh| mesh.primitives());
    count(
        parts().filter(|p| p.morph_targets().len() > 0).count(),
        "mesh parts with morph targets",
    );
    let not_triangles = parts().filter(|p| p.mode() != Mode::Triangles).count();
    count(not_triangles, "mesh parts that are not lists of triangles");
    let attributes: BTreeSet<String> = parts()
        .flat_map(|part| part.attributes().map(|(semantic, _)| semantic))
        .filter(|s| {
            !matches!(
                s,
                Semantic::Positions | Semantic::Normals | Semantic::TexCoords(0 | 1)
            )
        })
        .map(|semantic| semantic.to_string())
        .collect();
    if !attributes.is_empty() {
        let names: Vec<_> = attributes.into_iter().collect();
        found.push(format!("vertex attributes: {}", names.join(", ")));
    }
    found.extend(of_clear_coats(document));
    let extensions: Vec<_> = document
        .extensions_used()
        .filter(|name| !READ.contains(name))
        .collect();
    if !extensions.is_empty() {
        found.push(format!("extensions: {}", extensions.join(", ")));
    }
    found
}

/// What the clear coats of the file have that a model does not carry, with the number of the
/// materials.
fn of_clear_coats(document: &gltf::Document) -> impl Iterator<Item = String> {
    let mut materials = BTreeMap::new();
    let coats = document.materials().map(|m| super::clear_coat::of(&m));
    for what in coats.flat_map(|coat| coat.left_out) {
        *materials.entry(what).or_insert(0) += 1;
    }
    materials
        .into_iter()
        .map(|(what, count)| format!("{what}: {count}"))
}
