//! Reading the nodes of a glTF file (REQ-ASSET-043).

use std::collections::HashMap;

use crate::model::ModelNode;

/// The nodes of the scene that is read.
#[derive(Default)]
pub(super) struct Nodes {
    /// The nodes, each after the one that it hangs on.
    pub list: Vec<ModelNode>,
    /// Where the node with an index in the file is in `list`.
    pub place_of: HashMap<usize, usize>,
}

/// The nodes of the scene that the file names, or of its first one.
pub(super) fn of(document: &gltf::Document) -> Nodes {
    let mut nodes = Nodes::default();
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next());
    for node in scene.iter().flat_map(gltf::Scene::nodes) {
        nodes.add(&node, None);
    }
    nodes
}

impl Nodes {
    /// Adds a node and all that hangs on it.
    fn add(&mut self, node: &gltf::Node, parent: Option<usize>) {
        let place = self.list.len();
        self.place_of.insert(node.index(), place);
        self.list.push(ModelNode {
            name: node.name().map(String::from),
            parent,
            mesh: node.mesh().map(|mesh| mesh.index()),
            transform: node.transform().matrix(),
            cast_shadows: casts_shadows(node),
        });
        for child in node.children() {
            self.add(&child, Some(place));
        }
    }
}

/// Whether a node casts a shadow (REQ-RND-157). It does unless its `extras` say
/// `"cast_shadows": false`; modelling programs write the properties that an author gives an
/// object there. Anything else than `false` is read as yes.
fn casts_shadows(node: &gltf::Node) -> bool {
    let Some(extras) = node.extras() else {
        return true;
    };
    let extras: Option<serde_json::Value> = serde_json::from_str(extras.get()).ok();
    let says = extras
        .as_ref()
        .and_then(|extras| extras.get("cast_shadows"));
    says.and_then(serde_json::Value::as_bool) != Some(false)
}
