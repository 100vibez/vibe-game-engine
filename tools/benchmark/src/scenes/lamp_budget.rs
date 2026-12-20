//! REQ-RND-024 criterion 4. Keep this pair separate from the historical benchmark scenes.

use super::{objects, PointLight, Scene, SceneBuilderExt, Vec3};
use crate::{measure, Options, Report};
use vibe_engine::advanced::Uuid;

const RANGE: f32 = 3.375;

/// Measure one side of the pair and retain every frame time in path order.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let lit = match args {
        [n] if n == "0" => false,
        [n] if n == "1024" => true,
        _ => return Err("usage: vibe-benchmark lamp-budget <0|1024>".into()),
    };
    let options = Options::read(&[])?;
    let mut report = Report::new(1920, 1080, options.lighting, options.encoder);
    let (run, times) = measure(fixture(lit), &options, &mut report)?;
    report.runs.push(run);
    let ns: Vec<_> = times.iter().map(std::time::Duration::as_nanos).collect();
    println!("{}", serde_json::json!({"report":report, "ns":ns}));
    Ok(())
}

fn fixture(lit: bool) -> Scene {
    let mut scene = objects(2_500);
    if lit {
        scene.name = "lamp-budget-1024";
        let light = PointLight::new(Vec3::new(1.0, 0.8, 0.6), RANGE).with_intensity(20.0);
        // Alternate 2 m and 4 m steps to centre each lamp over three columns and two rows.
        for j in 0..32 {
            for i in 0..32 {
                let x = -46 + 3 * i - i % 2;
                let z = -47 + 3 * j + j % 2;
                let _ = scene
                    .document
                    .spawn("Lamp")
                    .position(x as f32, 3.0, z as f32)
                    .component("PointLight", &light)
                    .build();
            }
        }
    } else {
        scene.name = "lamp-budget-0";
    }
    // The field has no references between entities. Keep IDs identical across processes.
    scene.document.id = Uuid::from_u128(1);
    for (i, entity) in scene.document.entities.iter_mut().enumerate() {
        entity.id = Uuid::from_u128(i as u128 + 2);
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_engine::math::Quat;
    use vibe_engine::renderer::{Mesh, MeshData, MeshSource, PrimitiveType};
    use vibe_engine::scene::EntityData;

    fn shape(entity: &EntityData) -> PrimitiveType {
        let mesh: Mesh = entity
            .get_component("Mesh")
            .expect("mesh")
            .to_value()
            .expect("valid mesh");
        let MeshSource::Primitive(kind) = mesh.source else {
            panic!("expected a primitive");
        };
        kind
    }

    // Every mesh lies in its unit box. A vertex strictly in range proves a surface hit.
    // Refuse ambiguous box intersections instead of counting them as hits.
    fn check_reach(place: Vec3, objects: &[(Vec3, &MeshData)]) {
        let mut expected = Vec::new();
        for x in [-2.0, 0.0, 2.0] {
            for z in [-1.0, 1.0] {
                expected.push(Vec3::new(x, 3.0, z));
            }
        }
        for (centre, mesh) in objects {
            let offset = place - *centre;
            if (offset.abs() - Vec3::splat(0.5)).max(Vec3::ZERO).length() > RANGE {
                continue;
            }
            assert!(mesh
                .vertices
                .iter()
                .any(|v| Vec3::from(v.position).distance(offset) < RANGE));
            let index = expected
                .iter()
                .position(|v| *v == offset)
                .expect("each hit must occupy a distinct expected offset");
            expected.swap_remove(index);
        }
        assert!(expected.is_empty(), "missing hits at {place:?}");
    }

    fn field_meshes<'a>(
        field: &[EntityData],
        cube: &'a MeshData,
        sphere: &'a MeshData,
    ) -> Vec<(Vec3, &'a MeshData)> {
        let mut objects = Vec::new();
        for e in &field[3..] {
            assert!(e.enabled && e.parent.is_none());
            assert_eq!(e.transform.scale, Vec3::ONE);
            assert_eq!(e.transform.rotation, Quat::IDENTITY);
            let mesh = match shape(e) {
                PrimitiveType::Cube => cube,
                PrimitiveType::Sphere { subdivisions: 16 } => sphere,
                _ => panic!("unexpected field shape"),
            };
            objects.push((e.transform.position, mesh));
        }
        objects
    }

    #[test]
    fn req_rnd_024_only_the_lamps_differ_and_each_reaches_six_objects() {
        let a = fixture(false);
        let mut b = fixture(true);
        assert_eq!(a.path, b.path);
        let lamps = b.document.entities.split_off(a.document.entities.len());
        assert_eq!(a.document, b.document);
        let field = &a.document.entities;
        assert!(field
            .iter()
            .all(|e| e.get_component("PointLight").is_none()
                && e.get_component("SpotLight").is_none()));
        assert_eq!(field.len(), 2_503);
        assert_eq!(shape(&field[2]), PrimitiveType::Plane);
        let floor = field[2].transform.position.y;
        assert_eq!(field[2].transform.rotation, Quat::IDENTITY);
        let cube = MeshData::from_primitive(&PrimitiveType::Cube);
        let sphere = MeshData::from_primitive(&PrimitiveType::Sphere { subdivisions: 16 });
        for mesh in [&cube, &sphere] {
            assert!(mesh
                .vertices
                .iter()
                .all(|v| Vec3::from(v.position).abs().max_element() <= 0.5));
        }
        let objects = field_meshes(field, &cube, &sphere);
        assert_eq!(lamps.len(), 1_024);
        for lamp in lamps {
            let light: PointLight = lamp
                .get_component("PointLight")
                .expect("lamp")
                .to_value()
                .expect("valid light");
            assert!(lamp.enabled && lamp.parent.is_none() && !light.cast_shadows);
            assert_eq!(light.color, Vec3::new(1.0, 0.8, 0.6));
            assert_eq!(light.intensity.to_bits(), 20.0_f32.to_bits());
            assert_eq!(light.range.to_bits(), RANGE.to_bits());
            let place = lamp.transform.position;
            assert!(place.y - floor > RANGE);
            check_reach(place, &objects);
        }
    }
}
