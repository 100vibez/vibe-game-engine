//! Reading the nodes of a glTF file (REQ-ASSET-043).

use std::collections::HashMap;

use crate::model::{ModelNode, NodeShadow};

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
            shadow: shadow_of(node),
        });
        for child in node.children() {
            self.add(&child, Some(place));
        }
    }
}

/// What a node says about shadows (REQ-RND-157): `"shadow"` in its `extras` with `casts`,
/// `none` or `only`. Modelling programs write the properties that an author gives an object
/// there. A node that says nothing casts, and so does one with another value, which is
/// reported.
fn shadow_of(node: &gltf::Node) -> NodeShadow {
    let extras = node.extras().as_ref();
    let extras: Option<serde_json::Value> =
        extras.and_then(|extras| serde_json::from_str(extras.get()).ok());
    let Some(says) = extras.as_ref().and_then(|extras| extras.get("shadow")) else {
        return NodeShadow::Casts;
    };
    let read = says.as_str().and_then(NodeShadow::named);
    if read.is_none() {
        let name = node.name().unwrap_or("without a name");
        log::warn!("The node {name} has the shadow {says}, which is not casts, none or only");
    }
    read.unwrap_or_default()
}
