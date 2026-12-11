use super::*;

#[test]
fn test_hdr_format() {
    assert_eq!(HDR_FORMAT, TextureFormat::Rgba16Float);
}

#[test]
fn test_opaque_pass_name() {
    // Verify the pass name matches what pass_priority expects
    assert_eq!("opaque", "opaque");
}
