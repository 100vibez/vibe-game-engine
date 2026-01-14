//! Render graph compilation and dependency analysis.
//!
//! This module provides the [`compile()`] function that takes a [`RenderGraph`]
//! and produces a [`CompiledGraph`] ready for execution. Compilation includes:
//!
//! - Building a dependency graph from resource read/write declarations
//! - Topological sorting for correct execution order
//! - Cycle detection with clear error messages
//! - Resource lifetime analysis for aliasing opportunities
//!
//! # Algorithm
//!
//! 1. **Dependency Building**: For each pass, we determine which other passes
//!    must execute before it by analyzing which passes write to resources
//!    that this pass reads.
//!
//! 2. **Topological Sort**: Using Kahn's algorithm, we find an execution order
//!    that respects all dependencies. This algorithm also detects cycles.
//!
//! 3. **Lifetime Analysis**: We track when each resource is first used and
//!    last used to determine its lifetime. This enables memory aliasing.
//!
//! # Example
//!
//! ```ignore
//! let graph = RenderGraph::new();
//! // ... add passes ...
//!
//! let compiled = graph.compile()?;
//! compiled.execute(&device, &queue);
//! ```

use std::collections::{HashMap, VecDeque};

use thiserror::Error;
use wgpu::{BufferUsages, TextureUsages};

use super::graph::{PassNode, RenderGraph};
use super::handle::{BufferHandle, TextureHandle};

/// Errors that can occur during graph compilation.
#[derive(Debug, Error)]
pub enum CompileError {
    /// The graph contains a dependency cycle.
    ///
    /// This error includes the names of passes involved in the cycle
    /// to help diagnose the issue.
    #[error("Cyclic dependency detected involving passes: {}", .passes.join(", "))]
    CyclicDependency {
        /// Names of passes involved in the cycle.
        passes: Vec<String>,
    },

    /// A pass references a resource that doesn't exist in the graph.
    #[error("Pass '{pass_name}' references missing {resource_type} resource")]
    MissingResource {
        /// Name of the pass with the missing reference.
        pass_name: String,
        /// Type of resource that's missing ("texture" or "buffer").
        resource_type: &'static str,
    },

    /// A resource is written by multiple passes without proper ordering.
    #[error("Resource '{resource_name}' is written by multiple passes: {}", .pass_names.join(", "))]
    MultipleWriters {
        /// Name of the resource.
        resource_name: String,
        /// Names of passes that write to it.
        pass_names: Vec<String>,
    },

    /// A resource is used with incompatible usage flags.
    #[error(
        "Pass '{pass_name}' uses {resource_type} '{resource_name}' with missing usage {required}"
    )]
    InvalidUsage {
        /// Name of the pass with the invalid usage.
        pass_name: String,
        /// Name of the resource.
        resource_name: String,
        /// Resource type ("texture" or "buffer").
        resource_type: &'static str,
        /// Required usage flags.
        required: String,
    },

    /// The graph is empty (no passes).
    #[error("Graph has no passes to compile")]
    EmptyGraph,
}

/// A compiled render graph ready for execution.
///
/// The compiled graph contains the execution order determined by dependency
/// analysis, along with resource allocations and lifetime information.
///
/// # Execution
///
/// Call [`execute()`](CompiledGraph::execute) to run all passes in order.
/// The compiled graph can be executed multiple times.
#[derive(Debug)]
pub struct CompiledGraph {
    /// Passes in execution order.
    pub(super) passes: Vec<PassNode>,
    /// Indices into `passes` in execution order.
    pub(super) execution_order: Vec<usize>,
    /// Resource allocations (maps virtual handles to physical resources).
    pub(super) resource_allocations: ResourceAllocations,
    /// Lifetime information for resources.
    pub(super) resource_lifetimes: ResourceLifetimes,
    /// The original graph's imported textures.
    pub(super) imported_textures: HashMap<TextureHandle, super::graph::ImportedTexture>,
    /// The original graph's imported buffers.
    pub(super) imported_buffers: HashMap<BufferHandle, super::graph::ImportedBuffer>,
    /// The original graph's transient textures.
    pub(super) transient_textures: HashMap<TextureHandle, super::graph::TransientTexture>,
    /// The original graph's transient buffers.
    pub(super) transient_buffers: HashMap<BufferHandle, super::graph::TransientBuffer>,
}

impl CompiledGraph {
    /// Returns the passes in execution order.
    #[must_use]
    pub fn execution_order(&self) -> impl Iterator<Item = &PassNode> {
        self.execution_order.iter().map(|&i| &self.passes[i])
    }

    /// Returns the number of passes.
    #[must_use]
    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }

    /// Returns the execution order indices.
    #[must_use]
    pub fn execution_order_indices(&self) -> &[usize] {
        &self.execution_order
    }

    /// Returns a reference to all passes.
    #[must_use]
    pub fn passes(&self) -> &[PassNode] {
        &self.passes
    }

    /// Returns the resource allocations.
    #[must_use]
    pub fn resource_allocations(&self) -> &ResourceAllocations {
        &self.resource_allocations
    }

    /// Returns the resource lifetimes.
    #[must_use]
    pub fn resource_lifetimes(&self) -> &ResourceLifetimes {
        &self.resource_lifetimes
    }
}

/// Resource allocation information.
///
/// Maps virtual handles (used in passes) to physical resource indices
/// in the resource pool.
#[derive(Debug, Default, Clone)]
pub struct ResourceAllocations {
    /// Texture handle to pool index mapping.
    pub texture_slots: HashMap<TextureHandle, u32>,
    /// Buffer handle to pool index mapping.
    pub buffer_slots: HashMap<BufferHandle, u32>,
}

/// Resource lifetime information.
///
/// Tracks when each resource is first and last used, enabling
/// memory aliasing between non-overlapping resources.
#[derive(Debug, Default, Clone)]
pub struct ResourceLifetimes {
    /// Texture lifetimes: (`first_use_pass`, `last_use_pass`).
    pub texture_lifetimes: HashMap<TextureHandle, (usize, usize)>,
    /// Buffer lifetimes: (`first_use_pass`, `last_use_pass`).
    pub buffer_lifetimes: HashMap<BufferHandle, (usize, usize)>,
}

impl ResourceLifetimes {
    /// Records a texture usage at a given pass index.
    pub fn record_texture_use(&mut self, handle: TextureHandle, pass_index: usize) {
        let entry = self
            .texture_lifetimes
            .entry(handle)
            .or_insert((pass_index, pass_index));
        entry.0 = entry.0.min(pass_index);
        entry.1 = entry.1.max(pass_index);
    }

    /// Records a buffer usage at a given pass index.
    pub fn record_buffer_use(&mut self, handle: BufferHandle, pass_index: usize) {
        let entry = self
            .buffer_lifetimes
            .entry(handle)
            .or_insert((pass_index, pass_index));
        entry.0 = entry.0.min(pass_index);
        entry.1 = entry.1.max(pass_index);
    }

    /// Checks if two texture lifetimes overlap.
    #[must_use]
    pub fn textures_overlap(&self, a: TextureHandle, b: TextureHandle) -> bool {
        if let (Some(&(a_start, a_end)), Some(&(b_start, b_end))) = (
            self.texture_lifetimes.get(&a),
            self.texture_lifetimes.get(&b),
        ) {
            !(a_end < b_start || b_end < a_start)
        } else {
            false
        }
    }

    /// Checks if two buffer lifetimes overlap.
    #[must_use]
    pub fn buffers_overlap(&self, a: BufferHandle, b: BufferHandle) -> bool {
        if let (Some(&(a_start, a_end)), Some(&(b_start, b_end))) =
            (self.buffer_lifetimes.get(&a), self.buffer_lifetimes.get(&b))
        {
            !(a_end < b_start || b_end < a_start)
        } else {
            false
        }
    }
}

/// Dependency graph for passes.
#[derive(Debug, Default)]
struct DependencyGraph {
    /// Number of nodes (passes).
    node_count: usize,
    /// Edges: from -> [to, ...]
    /// If pass A writes to a resource and pass B reads it, there's an edge A -> B.
    edges: Vec<Vec<usize>>,
    /// Reverse edges for in-degree computation.
    reverse_edges: Vec<Vec<usize>>,
}

impl DependencyGraph {
    fn new(node_count: usize) -> Self {
        Self {
            node_count,
            edges: vec![Vec::new(); node_count],
            reverse_edges: vec![Vec::new(); node_count],
        }
    }

    fn add_edge(&mut self, from: usize, to: usize) {
        if !self.edges[from].contains(&to) {
            self.edges[from].push(to);
            self.reverse_edges[to].push(from);
        }
    }

    /// Performs topological sort using Kahn's algorithm.
    ///
    /// Returns the sorted order, or an error if a cycle is detected.
    fn topological_sort(&self, pass_names: &[String]) -> Result<Vec<usize>, CompileError> {
        // Calculate in-degrees
        let mut in_degree: Vec<usize> = vec![0; self.node_count];
        for edges in &self.edges {
            for &to in edges {
                in_degree[to] += 1;
            }
        }

        // Initialize queue with nodes that have no dependencies
        let mut queue: VecDeque<usize> = in_degree
            .iter()
            .enumerate()
            .filter_map(|(i, &degree)| if degree == 0 { Some(i) } else { None })
            .collect();

        let mut sorted = Vec::with_capacity(self.node_count);

        while let Some(node) = queue.pop_front() {
            sorted.push(node);

            for &neighbor in &self.edges[node] {
                in_degree[neighbor] -= 1;
                if in_degree[neighbor] == 0 {
                    queue.push_back(neighbor);
                }
            }
        }

        // Check for cycles
        if sorted.len() != self.node_count {
            // Find nodes involved in the cycle
            let cycle_nodes: Vec<String> = in_degree
                .iter()
                .enumerate()
                .filter_map(|(i, &degree)| {
                    if degree > 0 {
                        Some(
                            pass_names
                                .get(i)
                                .cloned()
                                .unwrap_or_else(|| format!("Pass {i}")),
                        )
                    } else {
                        None
                    }
                })
                .collect();

            return Err(CompileError::CyclicDependency {
                passes: cycle_nodes,
            });
        }

        Ok(sorted)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AccessType {
    Read,
    Write,
}

#[derive(Default)]
struct HazardState {
    last_write: Option<usize>,
    reads_since_write: Vec<usize>,
}

impl HazardState {
    fn register_access(
        &mut self,
        pass_idx: usize,
        access: AccessType,
        dep_graph: &mut DependencyGraph,
    ) {
        match access {
            AccessType::Read => {
                if let Some(last_write) = self.last_write {
                    dep_graph.add_edge(last_write, pass_idx);
                }
                if !self.reads_since_write.contains(&pass_idx) {
                    self.reads_since_write.push(pass_idx);
                }
            }
            AccessType::Write => {
                if let Some(last_write) = self.last_write {
                    dep_graph.add_edge(last_write, pass_idx);
                }
                for &reader in &self.reads_since_write {
                    dep_graph.add_edge(reader, pass_idx);
                }
                self.reads_since_write.clear();
                self.last_write = Some(pass_idx);
            }
        }
    }
}

fn add_resource_hazard_edges(passes: &[PassNode], dep_graph: &mut DependencyGraph) {
    let mut texture_hazards: HashMap<TextureHandle, HazardState> = HashMap::new();
    let mut buffer_hazards: HashMap<BufferHandle, HazardState> = HashMap::new();

    for (pass_idx, pass) in passes.iter().enumerate() {
        let mut texture_accesses: HashMap<TextureHandle, AccessType> = HashMap::new();
        for &texture in pass.read_textures() {
            texture_accesses.entry(texture).or_insert(AccessType::Read);
        }
        for texture in pass.write_textures() {
            texture_accesses.insert(texture, AccessType::Write);
        }
        for (handle, access) in texture_accesses {
            let state = texture_hazards.entry(handle).or_default();
            state.register_access(pass_idx, access, dep_graph);
        }

        let mut buffer_accesses: HashMap<BufferHandle, AccessType> = HashMap::new();
        for &buffer in pass.read_buffers() {
            buffer_accesses.entry(buffer).or_insert(AccessType::Read);
        }
        for &buffer in pass.write_buffers() {
            buffer_accesses.insert(buffer, AccessType::Write);
        }
        for (handle, access) in buffer_accesses {
            let state = buffer_hazards.entry(handle).or_default();
            state.register_access(pass_idx, access, dep_graph);
        }
    }
}

/// Compiles a render graph into an executable form.
///
/// This function performs dependency analysis and topological sorting to
/// determine the correct execution order for passes.
///
/// # Arguments
///
/// * `graph` - The render graph to compile
///
/// # Returns
///
/// A [`CompiledGraph`] ready for execution, or a [`CompileError`] if
/// compilation fails.
///
/// # Errors
///
/// - [`CompileError::EmptyGraph`] - The graph has no passes
/// - [`CompileError::CyclicDependency`] - The graph contains dependency cycles
/// - [`CompileError::MissingResource`] - A pass references a non-existent resource
pub fn compile(graph: RenderGraph) -> Result<CompiledGraph, CompileError> {
    let pass_count = graph.pass_count();

    // Handle empty graph case - return a valid empty compiled graph
    if pass_count == 0 {
        return Ok(CompiledGraph {
            passes: Vec::new(),
            execution_order: Vec::new(),
            resource_allocations: ResourceAllocations::default(),
            resource_lifetimes: ResourceLifetimes::default(),
            imported_textures: graph.imported_textures().clone(),
            imported_buffers: graph.imported_buffers().clone(),
            transient_textures: graph.transient_textures().clone(),
            transient_buffers: graph.transient_buffers().clone(),
        });
    }

    // Extract data from the graph
    let imported_textures = graph.imported_textures().clone();
    let imported_buffers = graph.imported_buffers().clone();
    let transient_textures = graph.transient_textures().clone();
    let transient_buffers = graph.transient_buffers().clone();
    let passes = graph.into_passes();

    // Collect pass names for error messages
    let pass_names: Vec<String> = passes.iter().map(|p| p.name().to_string()).collect();

    validate_resources(
        &passes,
        &imported_textures,
        &imported_buffers,
        &transient_textures,
        &transient_buffers,
        &pass_names,
    )?;

    // Build dependency graph
    let mut dep_graph = DependencyGraph::new(pass_count);
    add_resource_hazard_edges(&passes, &mut dep_graph);

    // Perform topological sort
    let execution_order = dep_graph.topological_sort(&pass_names)?;

    // Calculate resource lifetimes
    let mut resource_lifetimes = ResourceLifetimes::default();

    for (order_idx, &pass_idx) in execution_order.iter().enumerate() {
        let pass = &passes[pass_idx];

        // Record reads
        for &texture in pass.read_textures() {
            resource_lifetimes.record_texture_use(texture, order_idx);
        }
        for &buffer in pass.read_buffers() {
            resource_lifetimes.record_buffer_use(buffer, order_idx);
        }

        // Record writes
        for texture in pass.write_textures() {
            resource_lifetimes.record_texture_use(texture, order_idx);
        }
        for &buffer in pass.write_buffers() {
            resource_lifetimes.record_buffer_use(buffer, order_idx);
        }
    }

    // Create resource allocations (simple 1:1 mapping for now)
    // The aliasing module will optimize this based on lifetimes
    let mut resource_allocations = ResourceAllocations::default();
    let mut next_texture_slot = 0u32;
    let mut next_buffer_slot = 0u32;

    for &handle in imported_textures.keys() {
        resource_allocations
            .texture_slots
            .insert(handle, next_texture_slot);
        next_texture_slot += 1;
    }
    for &handle in transient_textures.keys() {
        resource_allocations
            .texture_slots
            .insert(handle, next_texture_slot);
        next_texture_slot += 1;
    }

    for &handle in imported_buffers.keys() {
        resource_allocations
            .buffer_slots
            .insert(handle, next_buffer_slot);
        next_buffer_slot += 1;
    }
    for &handle in transient_buffers.keys() {
        resource_allocations
            .buffer_slots
            .insert(handle, next_buffer_slot);
        next_buffer_slot += 1;
    }

    Ok(CompiledGraph {
        passes,
        execution_order,
        resource_allocations,
        resource_lifetimes,
        imported_textures,
        imported_buffers,
        transient_textures,
        transient_buffers,
    })
}

fn validate_resources(
    passes: &[PassNode],
    imported_textures: &HashMap<TextureHandle, super::graph::ImportedTexture>,
    imported_buffers: &HashMap<BufferHandle, super::graph::ImportedBuffer>,
    transient_textures: &HashMap<TextureHandle, super::graph::TransientTexture>,
    transient_buffers: &HashMap<BufferHandle, super::graph::TransientBuffer>,
    pass_names: &[String],
) -> Result<(), CompileError> {
    let is_texture_valid = |handle| {
        imported_textures.contains_key(&handle) || transient_textures.contains_key(&handle)
    };
    let is_buffer_valid =
        |handle| imported_buffers.contains_key(&handle) || transient_buffers.contains_key(&handle);

    let texture_usage = |handle| transient_textures.get(&handle).map(|tex| tex.desc.usage);
    let buffer_usage = |handle| transient_buffers.get(&handle).map(|buf| buf.desc.usage);

    let texture_name = |handle| {
        transient_textures
            .get(&handle)
            .map(|tex| tex.name.to_string())
            .or_else(|| {
                imported_textures
                    .get(&handle)
                    .map(|tex| tex.name.to_string())
            })
            .unwrap_or_else(|| "<unnamed>".to_string())
    };

    let buffer_name = |handle| {
        transient_buffers
            .get(&handle)
            .map(|buf| buf.name.to_string())
            .or_else(|| {
                imported_buffers
                    .get(&handle)
                    .map(|buf| buf.name.to_string())
            })
            .unwrap_or_else(|| "<unnamed>".to_string())
    };

    for (pass_idx, pass) in passes.iter().enumerate() {
        let pass_name = pass_names
            .get(pass_idx)
            .cloned()
            .unwrap_or_else(|| pass.name().to_string());

        match pass {
            PassNode::Render(node) => {
                for attachment in &node.desc.color_attachments {
                    if !is_texture_valid(attachment.texture) {
                        return Err(CompileError::MissingResource {
                            pass_name,
                            resource_type: "texture",
                        });
                    }
                    validate_texture_usage(
                        &pass_name,
                        transient_textures,
                        attachment.texture,
                        TextureUsages::RENDER_ATTACHMENT,
                    )?;
                }

                if let Some(depth) = &node.desc.depth_attachment {
                    if !is_texture_valid(depth.texture) {
                        return Err(CompileError::MissingResource {
                            pass_name,
                            resource_type: "texture",
                        });
                    }
                    validate_texture_usage(
                        &pass_name,
                        transient_textures,
                        depth.texture,
                        TextureUsages::RENDER_ATTACHMENT,
                    )?;
                }

                for &texture in node.desc.read_textures.iter() {
                    if !is_texture_valid(texture) {
                        return Err(CompileError::MissingResource {
                            pass_name,
                            resource_type: "texture",
                        });
                    }
                    if let Some(usage) = texture_usage(texture) {
                        if !usage.intersects(
                            TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                        ) {
                            return Err(CompileError::InvalidUsage {
                                pass_name: pass_name.clone(),
                                resource_name: texture_name(texture),
                                resource_type: "texture",
                                required: format!(
                                    "{:?}",
                                    TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING
                                ),
                            });
                        }
                    }
                }

                for &buffer in node.desc.read_buffers.iter() {
                    if !is_buffer_valid(buffer) {
                        return Err(CompileError::MissingResource {
                            pass_name,
                            resource_type: "buffer",
                        });
                    }
                    if let Some(usage) = buffer_usage(buffer) {
                        if !usage.intersects(BufferUsages::UNIFORM | BufferUsages::STORAGE) {
                            return Err(CompileError::InvalidUsage {
                                pass_name: pass_name.clone(),
                                resource_name: buffer_name(buffer),
                                resource_type: "buffer",
                                required: format!(
                                    "{:?}",
                                    BufferUsages::UNIFORM | BufferUsages::STORAGE
                                ),
                            });
                        }
                    }
                }
            }
            PassNode::Compute(node) => {
                for &texture in node.desc.read_textures.iter() {
                    if !is_texture_valid(texture) {
                        return Err(CompileError::MissingResource {
                            pass_name,
                            resource_type: "texture",
                        });
                    }
                    if let Some(usage) = texture_usage(texture) {
                        if !usage.intersects(
                            TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                        ) {
                            return Err(CompileError::InvalidUsage {
                                pass_name: pass_name.clone(),
                                resource_name: texture_name(texture),
                                resource_type: "texture",
                                required: format!(
                                    "{:?}",
                                    TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING
                                ),
                            });
                        }
                    }
                }

                for &texture in node.desc.write_textures.iter() {
                    if !is_texture_valid(texture) {
                        return Err(CompileError::MissingResource {
                            pass_name,
                            resource_type: "texture",
                        });
                    }
                    validate_texture_usage(
                        &pass_name,
                        transient_textures,
                        texture,
                        TextureUsages::STORAGE_BINDING,
                    )?;
                }

                for &buffer in node.desc.read_buffers.iter() {
                    if !is_buffer_valid(buffer) {
                        return Err(CompileError::MissingResource {
                            pass_name,
                            resource_type: "buffer",
                        });
                    }
                    if let Some(usage) = buffer_usage(buffer) {
                        if !usage.intersects(BufferUsages::UNIFORM | BufferUsages::STORAGE) {
                            return Err(CompileError::InvalidUsage {
                                pass_name: pass_name.clone(),
                                resource_name: buffer_name(buffer),
                                resource_type: "buffer",
                                required: format!(
                                    "{:?}",
                                    BufferUsages::UNIFORM | BufferUsages::STORAGE
                                ),
                            });
                        }
                    }
                }

                for &buffer in node.desc.write_buffers.iter() {
                    if !is_buffer_valid(buffer) {
                        return Err(CompileError::MissingResource {
                            pass_name,
                            resource_type: "buffer",
                        });
                    }
                    if let Some(usage) = buffer_usage(buffer) {
                        if !usage.contains(BufferUsages::STORAGE) {
                            return Err(CompileError::InvalidUsage {
                                pass_name: pass_name.clone(),
                                resource_name: buffer_name(buffer),
                                resource_type: "buffer",
                                required: format!("{:?}", BufferUsages::STORAGE),
                            });
                        }
                    }
                }
            }
        }
    }

    // Validate multiple writers (buffers only).
    let mut buffer_writers: HashMap<BufferHandle, Vec<usize>> = HashMap::new();
    for (pass_idx, pass) in passes.iter().enumerate() {
        for &buffer in pass.write_buffers() {
            buffer_writers.entry(buffer).or_default().push(pass_idx);
        }
    }

    for (handle, writers) in buffer_writers {
        if writers.len() > 1 {
            let pass_names = writers
                .iter()
                .filter_map(|&idx| pass_names.get(idx).cloned())
                .collect::<Vec<_>>();
            let resource_name = buffer_name(handle);
            return Err(CompileError::MultipleWriters {
                resource_name,
                pass_names,
            });
        }
    }

    Ok(())
}

fn validate_texture_usage(
    pass_name: &str,
    transient_textures: &HashMap<TextureHandle, super::graph::TransientTexture>,
    handle: TextureHandle,
    required: TextureUsages,
) -> Result<(), CompileError> {
    if let Some(tex) = transient_textures.get(&handle) {
        if !tex.desc.usage.contains(required) {
            return Err(CompileError::InvalidUsage {
                pass_name: pass_name.to_string(),
                resource_name: tex.name.to_string(),
                resource_type: "texture",
                required: format!("{required:?}"),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::pass::{ComputePassBuilder, RenderPassBuilder};
    use crate::graph::resource::{BufferDesc, TextureDesc};

    #[test]
    fn test_compile_empty_graph() {
        let graph = RenderGraph::new();
        let result = graph.compile();
        // Empty graph should compile successfully
        assert!(result.is_ok());
        let compiled = result.unwrap();
        assert_eq!(compiled.pass_count(), 0);
    }

    #[test]
    fn test_compile_single_pass() {
        let mut graph = RenderGraph::new();
        let color = graph.create_texture("Color", TextureDesc::hdr_target(1920, 1080));

        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Main")
                .add_color_attachment(color, Some([0.0, 0.0, 0.0, 1.0]))
                .build(),
        );

        let compiled = graph.compile().unwrap();
        assert_eq!(compiled.pass_count(), 1);
    }

    #[test]
    fn test_compile_sequential_passes() {
        let mut graph = RenderGraph::new();

        let intermediate =
            graph.create_texture("Intermediate", TextureDesc::hdr_target(1920, 1080));
        let output = graph.create_texture("Output", TextureDesc::hdr_target(1920, 1080));

        // Pass A writes to intermediate
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass A")
                .add_color_attachment(intermediate, Some([0.0, 0.0, 0.0, 1.0]))
                .build(),
        );

        // Pass B reads intermediate, writes to output
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass B")
                .add_color_attachment(output, Some([0.0, 0.0, 0.0, 1.0]))
                .read(intermediate)
                .build(),
        );

        let compiled = graph.compile().unwrap();
        assert_eq!(compiled.pass_count(), 2);

        // Pass A should come before Pass B
        let order: Vec<&str> = compiled.execution_order().map(PassNode::name).collect();
        assert_eq!(order, vec!["Pass A", "Pass B"]);
    }

    #[test]
    fn test_compile_parallel_passes() {
        let mut graph = RenderGraph::new();

        let output_a = graph.create_texture("Output A", TextureDesc::hdr_target(1920, 1080));
        let output_b = graph.create_texture("Output B", TextureDesc::hdr_target(1920, 1080));
        let final_output = graph.create_texture("Final", TextureDesc::hdr_target(1920, 1080));

        // Pass A and B have no dependencies on each other
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass A")
                .add_color_attachment(output_a, Some([0.0, 0.0, 0.0, 1.0]))
                .build(),
        );

        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass B")
                .add_color_attachment(output_b, Some([0.0, 0.0, 0.0, 1.0]))
                .build(),
        );

        // Pass C depends on both A and B
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass C")
                .add_color_attachment(final_output, Some([0.0, 0.0, 0.0, 1.0]))
                .read(output_a)
                .read(output_b)
                .build(),
        );

        let compiled = graph.compile().unwrap();
        assert_eq!(compiled.pass_count(), 3);

        // Pass C should come after both A and B
        let order: Vec<&str> = compiled.execution_order().map(PassNode::name).collect();
        assert!(
            order.iter().position(|&p| p == "Pass C").unwrap()
                > order.iter().position(|&p| p == "Pass A").unwrap()
        );
        assert!(
            order.iter().position(|&p| p == "Pass C").unwrap()
                > order.iter().position(|&p| p == "Pass B").unwrap()
        );
    }

    #[test]
    fn test_compile_orders_reads_before_write() {
        let mut graph = RenderGraph::new();

        let shared = graph.create_texture("Shared", TextureDesc::hdr_target(64, 64));
        let output_a = graph.create_texture("Output A", TextureDesc::hdr_target(64, 64));
        let output_b = graph.create_texture("Output B", TextureDesc::hdr_target(64, 64));

        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass A")
                .add_color_attachment(output_a, Some([0.0, 0.0, 0.0, 1.0]))
                .read(shared)
                .build(),
        );

        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass B")
                .add_color_attachment(output_b, Some([0.0, 0.0, 0.0, 1.0]))
                .read(shared)
                .build(),
        );

        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass C")
                .add_color_attachment(shared, Some([0.0, 0.0, 0.0, 1.0]))
                .build(),
        );

        let compiled = graph.compile().unwrap();
        let order: Vec<&str> = compiled.execution_order().map(|p| p.name()).collect();

        let pass_a = order.iter().position(|&p| p == "Pass A").unwrap();
        let pass_b = order.iter().position(|&p| p == "Pass B").unwrap();
        let pass_c = order.iter().position(|&p| p == "Pass C").unwrap();

        assert!(pass_c > pass_a);
        assert!(pass_c > pass_b);
    }

    #[test]
    fn test_compile_orders_write_after_write() {
        let mut graph = RenderGraph::new();

        let shared = graph.create_texture("Shared", TextureDesc::hdr_target(64, 64));

        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass A")
                .add_color_attachment(shared, Some([0.0, 0.0, 0.0, 1.0]))
                .build(),
        );

        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass B")
                .add_color_attachment(shared, Some([0.0, 0.0, 0.0, 1.0]))
                .build(),
        );

        let compiled = graph.compile().unwrap();
        let order: Vec<&str> = compiled.execution_order().map(|p| p.name()).collect();

        assert_eq!(order, vec!["Pass A", "Pass B"]);
    }

    #[test]
    fn test_compile_complex_dependencies() {
        let mut graph = RenderGraph::new();

        // Create resources
        let shadow_map = graph.create_texture("Shadow Map", TextureDesc::depth_buffer(2048, 2048));
        let gbuffer = graph.create_texture("GBuffer", TextureDesc::hdr_target(1920, 1080));
        let depth = graph.create_texture("Depth", TextureDesc::depth_buffer(1920, 1080));
        let hdr = graph.create_texture("HDR", TextureDesc::hdr_target(1920, 1080));
        let output = graph.create_texture("Output", TextureDesc::hdr_target(1920, 1080));

        // Shadow pass (no deps)
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Shadow")
                .set_depth_attachment(shadow_map, true)
                .build(),
        );

        // GBuffer pass (no deps)
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("GBuffer")
                .add_color_attachment(gbuffer, Some([0.0, 0.0, 0.0, 1.0]))
                .set_depth_attachment(depth, true)
                .build(),
        );

        // Lighting pass (depends on shadow and gbuffer)
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Lighting")
                .add_color_attachment(hdr, Some([0.0, 0.0, 0.0, 1.0]))
                .read(shadow_map)
                .read(gbuffer)
                .build(),
        );

        // Post-process (depends on lighting)
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("PostProcess")
                .add_color_attachment(output, Some([0.0, 0.0, 0.0, 1.0]))
                .read(hdr)
                .build(),
        );

        let compiled = graph.compile().unwrap();
        assert_eq!(compiled.pass_count(), 4);

        let order: Vec<&str> = compiled.execution_order().map(PassNode::name).collect();

        // Lighting must come after Shadow and GBuffer
        let lighting_pos = order.iter().position(|&p| p == "Lighting").unwrap();
        let shadow_pos = order.iter().position(|&p| p == "Shadow").unwrap();
        let gbuffer_pos = order.iter().position(|&p| p == "GBuffer").unwrap();
        let postprocess_pos = order.iter().position(|&p| p == "PostProcess").unwrap();

        assert!(lighting_pos > shadow_pos);
        assert!(lighting_pos > gbuffer_pos);
        assert!(postprocess_pos > lighting_pos);
    }

    #[test]
    fn test_resource_lifetimes() {
        let mut graph = RenderGraph::new();

        let temp = graph.create_texture("Temp", TextureDesc::hdr_target(100, 100));
        let output = graph.create_texture("Output", TextureDesc::hdr_target(100, 100));

        // Pass A writes temp
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass A")
                .add_color_attachment(temp, Some([0.0, 0.0, 0.0, 1.0]))
                .build(),
        );

        // Pass B reads temp, writes output
        graph.add_render_pass_no_callback(
            RenderPassBuilder::new("Pass B")
                .add_color_attachment(output, Some([0.0, 0.0, 0.0, 1.0]))
                .read(temp)
                .build(),
        );

        let compiled = graph.compile().unwrap();
        let lifetimes = compiled.resource_lifetimes();

        // Temp should be used in passes 0 and 1
        let temp_lifetime = lifetimes.texture_lifetimes.get(&temp).unwrap();
        assert_eq!(temp_lifetime, &(0, 1));

        // Output should only be used in pass 1
        let output_lifetime = lifetimes.texture_lifetimes.get(&output).unwrap();
        assert_eq!(output_lifetime, &(1, 1));
    }

    #[test]
    fn test_compile_with_compute_pass() {
        let mut graph = RenderGraph::new();

        let input = graph.create_buffer("Input", BufferDesc::storage(1024));
        let output = graph.create_buffer("Output", BufferDesc::storage(1024));

        graph.add_compute_pass_no_callback(
            ComputePassBuilder::new("Compute")
                .read_buffer(input)
                .write_buffer(output)
                .set_dispatch(64, 1, 1)
                .build(),
        );

        let compiled = graph.compile().unwrap();
        assert_eq!(compiled.pass_count(), 1);
    }

    #[test]
    fn test_lifetimes_no_overlap() {
        let mut lifetimes = ResourceLifetimes::default();
        let a = TextureHandle::new(0, 1);
        let b = TextureHandle::new(1, 1);

        lifetimes.record_texture_use(a, 0);
        lifetimes.record_texture_use(a, 1);
        lifetimes.record_texture_use(b, 2);
        lifetimes.record_texture_use(b, 3);

        // A: [0, 1], B: [2, 3] - no overlap
        assert!(!lifetimes.textures_overlap(a, b));
    }

    #[test]
    fn test_lifetimes_overlap() {
        let mut lifetimes = ResourceLifetimes::default();
        let a = TextureHandle::new(0, 1);
        let b = TextureHandle::new(1, 1);

        lifetimes.record_texture_use(a, 0);
        lifetimes.record_texture_use(a, 2);
        lifetimes.record_texture_use(b, 1);
        lifetimes.record_texture_use(b, 3);

        // A: [0, 2], B: [1, 3] - overlap at 1-2
        assert!(lifetimes.textures_overlap(a, b));
    }

    #[test]
    fn test_dependency_graph_basic() {
        let mut graph = DependencyGraph::new(3);
        graph.add_edge(0, 1); // 0 -> 1
        graph.add_edge(1, 2); // 1 -> 2

        let names = vec!["A".to_string(), "B".to_string(), "C".to_string()];
        let order = graph.topological_sort(&names).unwrap();

        assert_eq!(order, vec![0, 1, 2]);
    }

    #[test]
    fn test_dependency_graph_parallel() {
        let mut graph = DependencyGraph::new(4);
        graph.add_edge(0, 2); // 0 -> 2
        graph.add_edge(1, 2); // 1 -> 2
        graph.add_edge(2, 3); // 2 -> 3

        let names: Vec<String> = (0..4).map(|i| format!("Pass {i}")).collect();
        let order = graph.topological_sort(&names).unwrap();

        // 0 and 1 can be in any order, but must come before 2
        // 2 must come before 3
        assert!(
            order.iter().position(|&x| x == 2).unwrap()
                > order.iter().position(|&x| x == 0).unwrap()
        );
        assert!(
            order.iter().position(|&x| x == 2).unwrap()
                > order.iter().position(|&x| x == 1).unwrap()
        );
        assert!(
            order.iter().position(|&x| x == 3).unwrap()
                > order.iter().position(|&x| x == 2).unwrap()
        );
    }
}
