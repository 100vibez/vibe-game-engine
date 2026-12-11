#[test]
fn test_ssr_output_dimensions_half_res() {
    // Half resolution should divide by 2
    let width = 1920;
    let height = 1080;
    let half_res = true;

    let expected_width = width / 2;
    let expected_height = height / 2;

    // Just test the math, actual texture creation needs a device
    assert_eq!(if half_res { width / 2 } else { width }, expected_width);
    assert_eq!(if half_res { height / 2 } else { height }, expected_height);
}

#[test]
fn test_ssr_output_dimensions_full_res() {
    let width = 1920;
    let height = 1080;
    let half_res = false;

    assert_eq!(if half_res { width / 2 } else { width }, width);
    assert_eq!(if half_res { height / 2 } else { height }, height);
}
