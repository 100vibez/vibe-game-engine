# SSR (Screen-Space Reflections) Issue Analysis and Solution

> **Historical record.** This analysis concerns a fixed defect in the January 2026 demo. The renderer has since replaced that SSR code.
> See [how screen-space reflections work today](../../../../docs/rendering/post-processing.md#ssr). [January 2026 collection](../README.md)

## 1. Summary of the Issue

A visual artifact, described as "stretching," was observed in the Screen-Space Reflections (SSR) implementation, most noticeable in the `ssr-demo`. The reflections appeared distorted and warped, particularly away from the center of the screen.

## 2. Analysis and Findings

The investigation followed these steps:

1.  **Demo Analysis**: The `ssr-demo` in `examples/ssr-demo/src/main.rs` was analyzed. A key finding was a comment indicating a known "stretching issue" and that Temporal Anti-Aliasing (TAA) was disabled to simplify debugging. This pointed towards a fundamental problem in the SSR implementation itself, rather than an issue with temporal reprojection.

2.  **Codebase Investigation**: A search for `ssr` within the `crates/vibe-renderer` crate identified the core SSR implementation files:
    *   `pass/ssr_pass.rs`: The render graph node that orchestrates the SSR effect.
    *   `ssr/pipeline.rs`: The Rust code that sets up the SSR compute pipeline.
    *   `shaders/ssr_raymarch.wgsl`: The WGSL compute shader responsible for the core ray marching logic.

3.  **Shader Analysis**: The `ssr_raymarch.wgsl` shader was identified as the most likely location for a bug causing geometric distortion like stretching.

4.  **Root Cause Identification**: Within the shader, the function `reconstruct_view_position` is responsible for converting a screen position (UV + depth) back into a 3D point in view space. The issue was traced to an incorrect assumption about the depth range of the projection matrix.

    *   The engine uses `glam::Mat4::perspective_rh` to create its projection matrix. For modern graphics APIs like Vulkan, Metal, and WebGPU (which `wgpu` is built on), this function produces a matrix that maps view-space Z to a Normalized Device Coordinate (NDC) Z range of **`[0, 1]`**.

    *   However, the shader code was written with the assumption of an OpenGL-style NDC Z range of **`[-1, 1]`**. This is evident in the line:
        ```wgsl
        // Incorrect assumption for a [0, 1] depth buffer
        let ndc_z = depth * 2.0 - 1.0;
        ```
    *   This mismatch caused an incorrect reconstruction of the 3D position from depth, resulting in the observed stretching artifacts. The further a pixel was from the center of the screen, the more pronounced the error became. A similar issue existed in the `project_to_screen` function.

## 3. Solution

The solution was to correct the shader code in `crates/vibe-renderer/src/shaders/ssr_raymarch.wgsl` to correctly handle the `[0, 1]` depth range provided by the engine's projection matrix.

The following changes were applied:

```diff
--- a/crates/vibe-renderer/src/shaders/ssr_raymarch.wgsl
+++ b/crates/vibe-renderer/src/shaders/ssr_raymarch.wgsl
@@ -83,50 +83,41 @@
 
 /// Reconstructs view-space position from depth and UV.
 fn reconstruct_view_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
-    // Convert UV [0,1] to NDC [-1,1]
-    // UV (0,0) is top-left, NDC (-1,-1) is bottom-left
-    // WebGPU framebuffer has Y-down, NDC has Y-up
+    // Convert UV [0,1] to NDC [-1,1] for XY
+    // WebGPU framebuffer has Y-down, so we flip Y for NDC.
     let ndc_x = uv.x * 2.0 - 1.0;
-    let ndc_y = (1.0 - uv.y) * 2.0 - 1.0;  // UV.y=0 (top) -> NDC.y=+1 (top)
-    // Depth buffer is [0,1] but projection is OpenGL-style (NDC z in [-1,1])
-    let ndc_z = depth * 2.0 - 1.0;
+    let ndc_y = (1.0 - uv.y) * 2.0 - 1.0;
+
+    // In WebGPU/Vulkan, NDC Z is in [0, 1]. The depth buffer value is already the NDC Z.
+    // The previous code `depth * 2.0 - 1.0` incorrectly assumed an OpenGL [-1, 1] range.
+    let ndc_z = depth;
 
     // Create clip-space position (NDC with w=1)
     let clip_pos = vec4<f32>(ndc_x, ndc_y, ndc_z, 1.0);
 
     // Unproject to view space using inverse projection
     let view_pos = camera.inv_projection * clip_pos;
     return view_pos.xyz / view_pos.w;
 }
 
 /// Projects view-space position to screen UV and returns (uv, depth).
 fn project_to_screen(view_pos: vec3<f32>) -> vec3<f32> {
     let clip = camera.projection * vec4<f32>(view_pos, 1.0);
     let ndc = clip.xyz / clip.w;
 
     // Convert from NDC to UV
-    // NDC: (-1,-1) bottom-left, (+1,+1) top-right
-    // UV:  (0,0) top-left, (1,1) bottom-right
-    // Therefore: UV.y = 1 - (ndc.y + 1) / 2 = (1 - ndc.y) / 2
+    // NDC XY is in [-1, 1]
+    // UV is in [0, 1] with (0,0) at the top-left.
     let uv = vec2<f32>(
         (ndc.x + 1.0) * 0.5,
         (1.0 - ndc.y) * 0.5
     );
 
-    // Convert NDC z [-1,1] to depth buffer range [0,1]
-    let depth01 = ndc.z * 0.5 + 0.5;
+    // NDC Z is in [0, 1] for WebGPU, so this is the depth value.
+    // The previous code `ndc.z * 0.5 + 0.5` was for an OpenGL [-1, 1] range.
+    let depth01 = ndc.z;
     return vec3<f32>(uv, depth01);
 }
 
-/// Linearize depth from [0, 1] to view-space Z (negative, looking down -Z)
-fn linearize_depth(depth: f32) -> f32 {
-    let near = camera.camera_position.w;  // Near plane stored in w
-    let far = camera.far_and_pad.x;       // Far plane
-    // Reverse-Z: depth 1 = near, depth 0 = far
-    // Standard:  depth 0 = near, depth 1 = far
-    // Using standard perspective depth formula
-    return near * far / (far - depth * (far - near));
-}
-
 /// Samples the HiZ pyramid at a specific mip level.
 fn sample_hiz(uv: vec2<f32>, mip: f32) -> f32 {
     return textureSampleLevel(hiz_pyramid, hiz_sampler, uv, mip).r;

```

This change aligns the shader's logic with the actual depth range produced by the rendering engine, resolving the root cause of the stretching artifacts.
