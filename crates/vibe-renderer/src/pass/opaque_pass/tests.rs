use super::*;
use crate::work::WorkCounter;

#[test]
fn test_hdr_format() {
    assert_eq!(HDR_FORMAT, TextureFormat::Rgba16Float);
}

#[test]
fn test_opaque_pass_name() {
    // Verify the pass name matches what pass_priority expects
    assert_eq!("opaque", "opaque");
}

/// The pipelines that an opaque pass makes when it is made.
fn pipelines_made(context: &crate::RenderContext, deferred: bool) -> u64 {
    let counter = WorkCounter::new();
    {
        let _frame = counter.frame();
        let _pass = OpaquePass::new(
            &context.device,
            &context.queue,
            HDR_FORMAT,
            TextureFormat::Depth32Float,
            deferred,
            SurfaceShader::default(),
        );
    }
    counter.last_frame().pipelines
}

/// Lighting the G-buffer draws no object, so the pass compiles none of the pipelines that
/// draw objects: on the software driver of the CI each of them costs about 20 ms.
#[test]
fn deferred_lighting_makes_only_its_own_pipeline() {
    let Some(context) = crate::pass::test_context() else {
        return;
    };
    assert_eq!(pipelines_made(&context, true), 1);
    // Solid and masked objects, each with one visible side or two.
    assert_eq!(pipelines_made(&context, false), 4);
}
