// SPDX-License-Identifier: MIT OR Apache-2.0
use meshnavo_core::mesh::*;
#[test]
fn measures() {
    let [a, b, c, d] = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    assert!((triangle_area(a, b, c) - 0.5).abs() < 1e-12);
    assert!((triangle_area(a, c, d) - 0.5).abs() < 1e-12);
    assert!((signed_volume(a, b, c, d) - 1. / 6.).abs() < 1e-12);
    assert!((signed_volume(a, c, b, d) + 1. / 6.).abs() < 1e-12);
    assert_eq!(triangle_area(a, b, b), 0.);
}
#[test]
fn isolated_node() {
    let mut m = Mesh::default();
    m.nodes.insert(
        u64::MAX,
        Node {
            xyz: [0.; 3],
            entity: None,
        },
    );
    assert!(m.incidence().unwrap()[&u64::MAX].is_empty());
}
