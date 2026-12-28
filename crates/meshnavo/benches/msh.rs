// SPDX-License-Identifier: MIT OR Apache-2.0
use std::{fmt::Write, time::Instant};
fn main() {
    let count = 10000;
    let mut data = format!(
        "$MeshFormat\n2.2 0 8\n$EndMeshFormat\n$Nodes\n{}\n",
        count + 1
    );
    for i in 0..=count {
        writeln!(data, "{} {i} 0 0", i + 1).unwrap();
    }
    writeln!(data, "$EndNodes\n$Elements\n{count}").unwrap();
    for i in 1..=count {
        writeln!(data, "{i} 1 2 3 4 {i} {}", i + 1).unwrap();
    }
    data.push_str("$EndElements\n");
    let start = Instant::now();
    let doc = meshnavo::msh::read(&data).unwrap();
    let read = start.elapsed();
    let start = Instant::now();
    let text = doc.write().unwrap();
    let write = start.elapsed();
    assert_eq!(text, data);
    println!(
        "lines={count} bytes={} read_us={} write_us={}",
        text.len(),
        read.as_micros(),
        write.as_micros()
    );
}
