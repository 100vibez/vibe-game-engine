# Rendering Architecture Review & Proposal - 2026-01-11

> **Historical record.** The review and recommendations apply to the renderer of 11 January 2026.
> See the [current renderer design](../../../docs/rendering/design.md). [January 2026 collection](README.md)

Historical snapshot: PassManager has since been removed in favor of the RenderGraph executor; see `docs/rendering/design.md` for the current design.

## 1. Introduction

This document provides a comprehensive review of the new pass-based rendering architecture in `vibe-renderer` and its integration with `vibe-engine`. The analysis was prompted by a failure of existing examples, such as `all-features-demo`, to render correctly after a recent migration.

The goal of this review is to:
- Diagnose the root cause of the rendering issues.
- Evaluate the strengths and weaknesses of the current architecture.
- Propose concrete architectural improvements and a plan to fix the immediate issues.

The analysis is based on a thorough code review, static analysis, and a case study of the `all-features-demo` example.

## 2. Executive Summary

The new rendering architecture, centered around a `PassManager` and a series of `Node` implementations, is a significant step towards a modern, modular, and extensible renderer. However, its current integration into the `vibe-engine` has a critical flaw: **rendering pipeline creation is hardcoded to use default settings, providing no mechanism for applications to configure features at startup.**

This flaw is the direct cause of the visual bugs in the examples. The `all-features-demo` scene is built correctly, but the rendering pipeline is not configured to execute the passes (shadows, bloom, SSAO, etc.) that would bring it to life.

**Key Recommendations:**
1.  **Decouple Configuration from Initialization**: Refactor the engine setup to allow `RenderSettings` to be provided as a resource before the `RenderState` and its pipeline are created.
2.  **Adopt a Dependency Graph**: Replace the hardcoded `pass_priority` system with a proper dependency graph compiler to automatically determine pass order based on resource usage. This will make the pipeline more robust and easier to extend.
3.  **Fix the Examples**: Update the `all-features-demo` and other examples to insert a high-quality `RenderSettings` resource, demonstrating the correct way to configure the engine.

## 3. Analysis of the `all-features-demo` Failure

The `all-features-demo` example successfully compiles and runs but fails to render its features as described. An investigation into the engine's initialization flow revealed the following sequence:

1.  `Game::run()` is called by the example.
2.  `Game::run()` adds `DefaultPlugins`, which includes the `RenderPlugin`.
3.  `Game::run()` calls `setup_renderer`.
4.  `setup_renderer` configures a callback that, on the first frame, creates the main `RenderState` resource.
5.  **The Issue**: Inside `RenderState::new`, a new `RenderSettings::default()` is created and immediately used to initialize the entire render pipeline via `create_default_pipeline`.

The example application never has an opportunity to provide its own `RenderSettings`. The default settings have most advanced features disabled, leading to a correctly "running" application that is visually incorrect because the required rendering passes are effectively turned off.

## 4. Architectural Review

### 4.1. Strengths

- **Modularity**: The `pass` system, with its `Node` trait, provides an excellent foundation for a modular and extensible renderer. Each pass is self-contained.
- **Clear Abstractions**: The separation between `vibe-renderer` (the backend) and `vibe-engine` (the integration layer) is well-defined.
- **GPU-Driven Potential**: The architecture shows foresight with its `GpuScene` and indirect rendering stubs (`pbr/indirect.rs`), laying the groundwork for high-performance, GPU-driven pipelines.
- **Centralized Pass Management**: The `PassManager` is a good central point for orchestrating frame rendering, even in its current simple state.

### 4.2. Weaknesses & Areas for Improvement

- **Rigid Pass Execution**: The current implementation in `pass/mod.rs` uses a `pass_priority` function to hardcode the execution order. This is brittle and non-extensible. If a developer adds a custom pass or an example needs a different pass combination, they must manually modify the engine's priority function. This contradicts the goal of a modular system.
- **Coupled Configuration and Initialization**: As identified above, the creation of `RenderSettings` is tightly coupled with `RenderState` initialization. The engine should be configured via resources that are present *before* systems and states are built.
- **Manual Resource Plumbing**: The `PassResources` struct is manually populated in `render_frame`. While functional, this can become a bottleneck and an error-prone process as more resources (G-buffers, compute targets, etc.) are added. A true render graph would manage resource transitions automatically.
- **IBL Manager Integration**: The `IblManager` is created alongside the `PassManager`, but its resulting `BindGroup` must be manually inserted into `PassResources` later. This is an easy-to-miss step that should be automated.

## 5. Proposal for Architectural Improvements

### 5.1. Immediate Fix: Decouple Render Settings

To fix the broken examples and improve the engine's usability, the initialization flow should be inverted.

**Proposed Flow:**
1.  The `Game` builder gets a new method: `render_settings(RenderSettings)`.
2.  This method inserts the provided `RenderSettings` as an ECS resource.
3.  `Game::run()` checks if the `RenderSettings` resource exists. If not, it inserts `RenderSettings::default()`.
4.  `RenderState::new` is modified to *read* the `RenderSettings` resource from the `World` instead of creating its own.
5.  The `all-features-demo` is updated to use this new method: `Game::new().render_settings(RenderSettings::with_preset(QualityPreset::Ultra))...run()`.

This change is non-breaking for simple apps (which will still get the default) but empowers complex applications and examples to declare their rendering needs upfront.

### 5.2. Long-Term Improvement: Implement a True Render Graph

The current `PassManager` is a pass *runner*. A true render graph would offer greater flexibility and safety.

**Proposal:**
- Replace the `pass_priority` system with a dependency graph compiler, as stubbed out in `crates/vibe-renderer/src/graph/`.
- Each `Node` should declare its resource inputs and outputs using handles (`TextureHandle`, `BufferHandle`).
- The `PassManager::compile()` method should perform a topological sort based on these declared dependencies to generate the `execution_order`. This will automatically handle arbitrary pass combinations and detect cycles.
- The render graph should also manage transient resources (like the HDR target, bloom textures, etc.), automatically handling their creation, reuse (aliasing), and barriers. This would simplify the `PassResources` struct and reduce manual setup.

This would evolve the `PassManager` into a more powerful and robust `RenderGraphExecutor`, bringing it in line with modern engine architectures.

## 6. Conclusion

The new rendering architecture is a strong foundation but suffers from a critical, albeit fixable, design flaw in its engine-level integration that prevents applications from configuring it. The immediate priority is to decouple the `RenderSettings` from the `RenderState` initialization.

Following that, evolving the `PassManager` from a simple priority-based runner into a true dependency-graph-based system will unlock the full potential of the modular pass architecture, making the renderer more robust, extensible, and easier to work with.
