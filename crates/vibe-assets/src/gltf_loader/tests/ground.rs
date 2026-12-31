//! The layers of ground in the `extras` of a material (REQ-RND-167).

use super::load;
use crate::model::{GroundLayer, GroundLayers, ModelMaterial};

/// The material of a file with three textures whose `extras` are `extras`.
fn material(extras: &str) -> ModelMaterial {
    let content = format!(
        r#""materials":[{{"extras":{extras}}}],
        "textures":[{{"source":0}},{{"source":0}},{{"source":0}}],
        "images":[{{"uri":"my%20image.png"}}]"#
    );
    load(&content).materials.remove(0)
}

#[test]
fn req_rnd_167_the_layers_of_a_material_are_read() {
    let read = material(
        r#"{"layers":{"mask":2,"tone":0.25,"channels":[0,1,1,0],"set":[
            {"colour":0,"detail":1,"metres":2.0},{"colour":1,"detail":0,"metres":1.6}]}}"#,
    );
    let layer = |colour, detail, metres| GroundLayer {
        colour,
        detail,
        metres,
    };
    let expected = GroundLayers {
        mask: 2,
        channels: [0, 1, 1, 0],
        tone: 0.25,
        set: vec![layer(0, 1, 2.0), layer(1, 0, 1.6)],
    };
    assert_eq!(read.layers, Some(expected));
}

#[test]
fn req_rnd_167_layers_that_cannot_be_drawn_are_left_out() {
    let set = r#"[{"colour":0,"detail":1,"metres":2.0}]"#;
    let layers = |mask: &str, channels: &str, set: &str| {
        format!(r#"{{"layers":{{"mask":{mask},"channels":{channels},"set":{set}}}}}"#)
    };
    let whole = material(&layers("2", "[0,0,0,0]", set)).layers;
    assert_eq!(whole.expect("it can be drawn").tone, 1.0);
    for broken in [
        "{}".to_string(),
        r#"{"layers":{}}"#.to_string(),
        layers("3", "[0,0,0,0]", set),
        layers("2", "[0,0,0,1]", set),
        layers("2", "[0,0,0]", set),
        layers("2", "[0,0,0,0]", "[]"),
        layers("2", "[0,0,0,0]", r#"[{"colour":0,"detail":1}]"#),
        layers(
            "2",
            "[0,0,0,0]",
            r#"[{"colour":0,"detail":7,"metres":2.0}]"#,
        ),
    ] {
        assert_eq!(material(&broken).layers, None, "{broken}");
    }
}
