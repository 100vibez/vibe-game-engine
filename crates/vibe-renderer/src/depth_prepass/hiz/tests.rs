use super::*;

#[test]
fn test_mip_count_calculation() {
    // 1920x1080 -> log2(1920) = 10.9 -> 11 mips
    assert_eq!(HizPyramid::mip_count_for_size(1920, 1080), 11);
    // 2048x2048 -> log2(2048) = 11 -> 12 mips
    assert_eq!(HizPyramid::mip_count_for_size(2048, 2048), 12);
    // 1x1 -> 1 mip
    assert_eq!(HizPyramid::mip_count_for_size(1, 1), 1);
    // 256x256 -> 9 mips
    assert_eq!(HizPyramid::mip_count_for_size(256, 256), 9);
}

#[test]
fn test_hiz_params_size() {
    // Should be 16 bytes (4 u32s)
    assert_eq!(std::mem::size_of::<HizParams>(), 16);
}
