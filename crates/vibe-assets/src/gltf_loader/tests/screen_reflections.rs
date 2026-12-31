//! What a material says about the reflections of the screen in its `extras` (REQ-RND-175).

use super::load;

/// Whether a material with these `extras` is left out of the reflections of the screen.
fn is_left_out(extras: &str) -> bool {
    let file = format!(r#""materials":[{{"name":"rock"{extras}}}]"#);
    load(&file).materials[0].skip_screen_reflections
}

// REQ-RND-175, criterion 5
#[test]
fn req_rnd_175_a_file_leaves_a_material_out_of_the_reflections_of_the_screen() {
    assert!(is_left_out(r#","extras":{"screen_reflections":false}"#));
    for keeps in [
        "",
        r#","extras":{"screen_reflections":true}"#,
        r#","extras":{"other":1}"#,
        r#","extras":7"#,
        // Not a yes or a no: it is reported, and the material keeps its reflections.
        r#","extras":{"screen_reflections":"no"}"#,
        r#","extras":{"screen_reflections":0}"#,
    ] {
        assert!(!is_left_out(keeps), "{keeps}");
    }
}
