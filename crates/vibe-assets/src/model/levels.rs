//! The levels of detail of a model: which of its nodes belong to which, and at what size on the
//! screen one takes over from the other (REQ-RND-155, ADR-0226).

use std::collections::BTreeMap;
use std::ops::Range;

use super::{Model, PlacedMesh};

/// What stands in the name of a node between the name of the thing and the number of its level.
const ENDING: &str = "_lod";

/// The size at which the first coarser level takes over when nothing says it, as a part of the
/// height of the picture. Each further level takes over at half of the size before.
const FIRST_SIZE: f32 = 0.5;

/// The most levels that a model may have.
const MOST_LEVELS: usize = 16;

/// The name of a thing and its level, from the name of a node such as `oak_LOD2`.
///
/// Modelling programs keep names apart by a number after a point, as in `oak_LOD2.001`. It is
/// then a part of the name of the thing.
fn level_in(name: &str) -> Option<(String, usize)> {
    let copy = name.rfind('.').filter(|point| {
        let number = &name[point + 1..];
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    });
    let (name, copy) = name.split_at(copy.unwrap_or(name.len()));
    let digits = name.bytes().rev().take_while(u8::is_ascii_digit).count();
    let (rest, number) = name.split_at(name.len() - digits);
    let thing = rest.len().checked_sub(ENDING.len())?;
    let ending = rest.get(thing..)?;
    let level = number.parse().ok().filter(|level| *level < MOST_LEVELS)?;
    ending
        .eq_ignore_ascii_case(ENDING)
        .then(|| (format!("{}{copy}", &rest[..thing]), level))
}

impl Model {
    /// How many levels of detail the model has: 1 for a model whose nodes name none.
    #[must_use]
    pub fn level_count(&self) -> usize {
        let levels = self.own_levels().into_iter().flatten();
        levels.map(|(_, level)| level + 1).max().unwrap_or(1)
    }

    /// Of each node, the thing and the level that its name says. What hangs on a node of a level
    /// is a part of that level, whatever its own name, and has `None`.
    fn own_levels(&self) -> Vec<Option<(String, usize)>> {
        let mut hangs: Vec<bool> = Vec::with_capacity(self.nodes.len());
        let mut own: Vec<Option<(String, usize)>> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let parent = node.parent.filter(|parent| *parent < own.len());
            let is_part = parent.is_some_and(|parent| own[parent].is_some() || hangs[parent]);
            let name = node.name.as_deref().filter(|_| !is_part);
            own.push(name.and_then(level_in));
            hangs.push(is_part);
        }
        own
    }

    /// The meshes that the nodes show, each with its place at rest and the levels of detail that
    /// it is a part of, in the order of the nodes.
    ///
    /// A node whose name ends in `_LOD0`, `_LOD1` and so on belongs to that level, with all that
    /// hangs on it. A thing without a node for a coarser level keeps the one before. A node
    /// without such a name belongs to every level.
    #[must_use]
    pub fn meshes_in_levels(&self) -> Vec<(PlacedMesh, Range<usize>)> {
        let own = self.own_levels();
        let named = || own.iter().flatten();
        let count = named().map(|(_, level)| level + 1).max().unwrap_or(1);
        let mut things: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (thing, level) in named() {
            things.entry(thing).or_default().push(*level);
        }
        let shown_in = |(thing, level): &(String, usize)| {
            let others = things[thing.as_str()].iter();
            // The finest that there is stands for finer ones that are missing.
            let first = if others.clone().all(|other| other >= level) {
                0
            } else {
                *level
            };
            let next = others.filter(|other| *other > level).min();
            first..next.copied().unwrap_or(count)
        };
        let mut levels: Vec<Option<Range<usize>>> = Vec::with_capacity(self.nodes.len());
        for (node, named) in self.nodes.iter().zip(&own) {
            let parent = node.parent.and_then(|parent| levels.get(parent)?.clone());
            levels.push(parent.or_else(|| named.as_ref().map(shown_in)));
        }
        let places = self
            .places_at_rest()
            .into_iter()
            .zip(self.seen_and_casting());
        let nodes = self.nodes.iter().zip(places).zip(levels);
        nodes
            .filter_map(|((node, (place, (seen, cast_shadows))), levels)| {
                let mesh = PlacedMesh {
                    mesh_index: node.mesh?,
                    transform: place.to_cols_array_2d(),
                    seen,
                    cast_shadows,
                };
                Some((mesh, levels.unwrap_or(0..count)))
            })
            .collect()
    }

    /// The size of the model on the screen, as a part of the height of the picture, below which
    /// each level gives way to the next: one number for each change, and one more if
    /// [`Self::level_sizes`] says when the model is not drawn at all.
    #[must_use]
    pub fn changes_of_level(&self) -> Vec<f32> {
        let changes = self.level_count() - 1;
        let given = self.level_sizes.iter().copied().take(changes + 1);
        let mut sizes: Vec<f32> = given.collect();
        while sizes.len() < changes {
            sizes.push(sizes.last().map_or(FIRST_SIZE, |last| last / 2.0));
        }
        sizes
    }
}

/// Whether sizes of the import settings can be used: numbers above 0, each smaller than the one
/// before.
#[must_use]
pub fn are_level_sizes(sizes: &[f32]) -> bool {
    sizes.iter().all(|size| size.is_finite() && *size > 0.0)
        && sizes.windows(2).all(|pair| pair[1] < pair[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ModelNode, NodeShadow};
    use glam::Mat4;

    /// A model with these nodes: their names, what each hangs on, and whether it has a mesh.
    /// The number of the mesh is that of the node.
    fn model(nodes: &[(&str, Option<usize>, bool)]) -> Model {
        let mut model = Model::default();
        for (index, (name, parent, has_mesh)) in nodes.iter().enumerate() {
            model.nodes.push(ModelNode {
                name: (!name.is_empty()).then(|| (*name).to_owned()),
                parent: *parent,
                mesh: has_mesh.then_some(index),
                transform: Mat4::IDENTITY.to_cols_array_2d(),
                shadow: NodeShadow::Casts,
            });
        }
        model
    }

    /// The meshes of the model with their levels.
    fn levels(nodes: &[(&str, Option<usize>, bool)]) -> Vec<(usize, Range<usize>)> {
        let meshes = model(nodes).meshes_in_levels().into_iter();
        meshes.map(|(mesh, at)| (mesh.mesh_index, at)).collect()
    }

    // REQ-RND-155, criterion 1
    #[test]
    fn req_rnd_155_the_name_of_a_node_says_its_level() {
        let some = |thing: &str, level| Some((thing.to_owned(), level));
        for (name, expected) in [
            ("oak_LOD0", some("oak", 0)),
            ("oak_lod12", some("oak", 12)),
            ("oak_LOD2.001", some("oak.001", 2)),
            ("_LOD1", some("", 1)),
            ("oak", None),
            ("oak_LOD", None),
            ("oak_LOD1_trunk", None),
            ("oak_LOD99", None),
            ("oak.001", None),
            ("1", None),
            ("ß1", None),
        ] {
            assert_eq!(level_in(name), expected, "{name}");
        }
    }

    // REQ-RND-155, criterion 1
    #[test]
    fn req_rnd_155_nodes_are_shared_out_among_the_levels() {
        assert_eq!(levels(&[("rock", None, true)]), [(0, 0..1)]);
        // Three levels of a tree with a part that hangs on one, a stone with two levels, and a
        // stump that every level has.
        let nodes = [
            ("tree_LOD0", None, true),
            ("leaves", Some(0), true),
            ("tree_LOD1", None, true),
            ("tree_LOD2", None, true),
            ("stone_LOD0", None, true),
            ("stone_LOD1", None, true),
            ("stump", None, true),
        ];
        let expected = [
            (0, 0..1),
            (1, 0..1),
            (2, 1..2),
            (3, 2..3),
            (4, 0..1),
            (5, 1..3),
            (6, 0..3),
        ];
        assert_eq!(levels(&nodes), expected);
        // What the model shows without a choice of level is the finest.
        let finest = model(&nodes).placed_meshes();
        let finest: Vec<usize> = finest.iter().map(|mesh| mesh.mesh_index).collect();
        assert_eq!(finest, [0, 1, 4, 6]);
        // An empty node as the last level draws nothing there, and missing fine levels are
        // those of the first that there is.
        let nodes = [("fern_LOD1", None, true), ("fern_LOD3", None, false)];
        assert_eq!(levels(&nodes), [(0, 0..3)]);
        assert_eq!(model(&nodes).level_count(), 4);
    }

    // REQ-RND-155, criterion 1
    #[test]
    fn req_rnd_155_a_part_of_a_level_ends_no_other_thing() {
        // The stone that hangs on the finest tree says nothing about the stone beside it.
        let nodes = [
            ("tree_LOD0", None, true),
            ("stone_LOD15", Some(0), true),
            ("tree_LOD1", None, true),
            ("stone_LOD0", None, true),
        ];
        assert_eq!(levels(&nodes), [(0, 0..1), (1, 0..1), (2, 1..2), (3, 0..2)]);
        assert_eq!(model(&nodes).level_count(), 2);
        // With an empty finest level the model shows the first that has a mesh.
        let nodes = [
            ("fern_LOD0", None, false),
            ("fern_LOD1", None, true),
            ("fern_LOD2", None, true),
        ];
        let shown = model(&nodes).placed_meshes();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].mesh_index, 1);
    }

    // REQ-RND-155, criterion 2
    #[test]
    fn req_rnd_155_sizes_that_are_not_given_are_halves() {
        let mut model = model(&[("a_LOD0", None, true), ("a_LOD3", None, true)]);
        assert_eq!(model.changes_of_level(), [0.5, 0.25, 0.125]);
        model.level_sizes = vec![0.8, 0.1];
        assert_eq!(model.changes_of_level(), [0.8, 0.1, 0.05]);
        // The fourth number is the size below which nothing is drawn, and a fifth has no use.
        model.level_sizes = vec![0.8, 0.4, 0.1, 0.02, 0.01];
        assert_eq!(model.changes_of_level(), [0.8, 0.4, 0.1, 0.02]);
        model.nodes.clear();
        model.level_sizes = vec![0.01];
        assert_eq!(
            (model.level_count(), model.changes_of_level()),
            (1, vec![0.01])
        );

        assert!(are_level_sizes(&[]) && are_level_sizes(&[0.5, 0.2]));
        for wrong in [vec![0.2, 0.5], vec![0.5, 0.5], vec![0.0], vec![f32::NAN]] {
            assert!(!are_level_sizes(&wrong), "{wrong:?}");
        }
    }
}
