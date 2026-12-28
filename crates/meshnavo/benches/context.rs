// SPDX-License-Identifier: MIT OR Apache-2.0
use meshnavo::Engine;
use std::{hint::black_box, time::Instant};
fn main() {
    let iterations = 1_000_000;
    let start = Instant::now();
    for _ in 0..iterations {
        black_box(Engine::new(black_box(Default::default())));
    }
    println!(
        "context iterations={iterations} elapsed_ns={}",
        start.elapsed().as_nanos()
    );
}
