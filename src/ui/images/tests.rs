//! Tests of `images.rs`.

use super::*;

#[test]
fn same_size_keeps_pixels() {
    let rgba = [
        10, 20, 30, 255, 1, 2, 3, 0, 40, 50, 60, 255, 70, 80, 90, 255,
    ];
    assert_eq!(
        scale(&rgba, (2, 2), 2, false),
        [
            30, 20, 10, 255, 0, 0, 0, 0, 60, 50, 40, 255, 90, 80, 70, 255
        ]
    );
    assert_eq!(scale(&rgba, (2, 2), 2, true)[4..8], [255, 255, 255, 255]);
}

#[test]
fn plain_colours_survive_scaling() {
    let rgba = [200, 100, 50, 255].repeat(16);
    for size in [1, 3, 4, 9] {
        let scaled = scale(&rgba, (4, 4), size, false);
        assert_eq!(scaled, [50, 100, 200, 255].repeat(size * size));
    }
}
