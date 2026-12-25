//! Tests of `scale.rs`.

use super::*;

#[test]
fn scaling_is_only_reduced_if_needed() {
    let client = (1097, 707);
    // Full HD at 100% and 125%.
    assert_eq!(fitting_dpi(96, client, (1904, 973)), 96);
    assert_eq!(fitting_dpi(120, client, (1902, 948)), 120);
    // Full HD at 150%, and 1366 x 768 at 100% and 125%.
    for (dpi, available) in [(144, (1898, 922)), (96, (1350, 661)), (120, (1348, 636))] {
        let reduced = fitting_dpi(dpi, client, available);
        assert!(reduced < dpi);
        assert!(client.0 * reduced / 96 <= available.0);
        assert!(client.1 * reduced / 96 <= available.1);
    }
}
