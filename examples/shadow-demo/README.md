# Shadow Demo

Demonstrates shadow mapping techniques in the Vibe game engine.

## Running the Example

From the repository root:

```bash
cargo run --package shadow-demo
```

Or from the example directory:

```bash
cd examples/shadow-demo
cargo run
```

## What This Example Does

This example showcases real-time shadow mapping with a directional light (sun) casting shadows across various objects in a 3D scene.

### Scene Contents

- **Ground Plane** - Large shadow-receiving surface (20x20 units)
- **4 Pillars** - Arranged in a circular pattern, demonstrating shadow angles
- **Archway Structure** - Two pillars with a beam, showing complex shadow patterns
- **Floating Cube** - Red cube suspended at height, showing shadow distance effects
- **Tower** - Tall structure casting long shadows
- **Spheres** - Multiple spheres at varying heights demonstrating curved shadow edges
- **Small Cubes** - Scattered objects showing multiple small shadows

### Lighting Setup

- **Directional Light (Sun)** - Warm sunlight color (1.0, 0.98, 0.9) at 1.5 intensity, angled to create interesting shadow patterns
- **Ambient Light** - Soft blue-tinted fill light (0.2, 0.25, 0.3) at 0.3 intensity to prevent pitch-black shadows

## Features Tested

| Feature | Description |
|---------|-------------|
| Shadow Mapping | Depth-based shadow rendering from directional light |
| Shadow Receivers | Ground plane receives shadows from all objects |
| Shadow Casters | Multiple object types cast shadows |
| Shadow Quality | Varying shadow sharpness based on distance from caster to receiver |
| PBR Materials | Different metallic/roughness values on shadow-casting objects |
| Multiple Bind Groups | Uses 5 bind groups (Camera, Lighting, Model, Shadow, Material) |

## Technical Details

This example exercises the PBR rendering pipeline with shadow mapping:

- **Bind Group 0**: Camera matrices (view, projection)
- **Bind Group 1**: Lighting data (directional light, ambient light)
- **Bind Group 2**: Model transforms (world matrix, normal matrix)
- **Bind Group 3**: Shadow data (shadow map texture, light-space matrix)
- **Bind Group 4**: Material textures (base color, metallic-roughness, normal)

The shadow pass renders the scene from the light's perspective into a depth texture, which is then sampled during the main PBR pass to determine shadow visibility.

## Controls

- Close window to exit

## Screenshot

When running, you should see a scene with multiple objects casting shadows onto a gray ground plane, lit by warm sunlight from above.
