// SPDX-License-Identifier: MIT OR Apache-2.0
use meshnavo::{mesh1d, mesh2d};
use std::time::Instant;
fn main() {
    for trial in 0..6 {
        let t = Instant::now();
        let line = mesh1d::segment([0.; 3], [1., 0., 0.], 10000, 1).unwrap();
        let us = t.elapsed().as_micros();
        assert_eq!(line.elements.len(), 10000);
        drop(line);
        let t = Instant::now();
        let shape = [[0., 0.], [3., 0.], [3., 1.], [1., 1.], [1., 2.], [0., 2.]];
        let m = mesh2d::polygon(&shape, &[1, 2, 3, 4, 5, 6], 7, 6).unwrap();
        assert_eq!(m.elements.len(), 16384 + 384);
        println!(
            "trial={trial} line_us={us} polygon_us={}",
            t.elapsed().as_micros()
        );
    }
}
