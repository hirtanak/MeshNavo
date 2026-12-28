// SPDX-License-Identifier: MIT OR Apache-2.0
//! Piecewise linear, open 3D paths. Input vertex indices are zero based.
use meshnavo_core::{generation::*, mesh::*};

pub fn segment(a: Point, b: Point, parts: usize, tag: i32) -> Result<Mesh> {
    polyline(&[a, b], &[parts], &[tag])
}
pub fn polyline(points: &[Point], parts: &[usize], tags: &[i32]) -> Result<Mesh> {
    generate(points, parts, tags, &mut |_| true)
}
pub fn generate(
    points: &[Point],
    parts: &[usize],
    tags: &[i32],
    report: Progress<'_>,
) -> Result<Mesh> {
    checkpoint(report, 0)?;
    if points.len() < 2 || points.len() - 1 != parts.len() || parts.len() != tags.len() {
        return Err(Error::Invalid {
            index: 0,
            reason: "expected one count and tag per segment",
        });
    }
    let mut total = 0usize;
    for (i, &n) in parts.iter().enumerate() {
        if n == 0 || tags[i] <= 0 || points[i] == points[i + 1] {
            return Err(Error::Invalid {
                index: i,
                reason: "zero length, nonpositive count or tag",
            });
        }
        total = total
            .checked_add(n)
            .filter(|&v| v <= MAX_ELEMENTS)
            .ok_or(Error::Limit)?;
    }
    for (index, p) in points.iter().enumerate() {
        if p.iter().any(|x| !x.is_finite()) {
            return Err(Error::Invalid {
                index,
                reason: "nonfinite vertex",
            });
        }
    }
    let mut mesh = Mesh::default();
    mesh.nodes.insert(
        1,
        Node {
            xyz: points[0],
            entity: None,
        },
    );
    let mut done = 0usize;
    for (i, pair) in points.windows(2).enumerate() {
        for j in 1..=parts[i] {
            if done.is_multiple_of(1024) {
                checkpoint(report, (done * 90 / total) as u8)?;
            }
            let t = j as f64 / parts[i] as f64;
            let xyz = if j == parts[i] {
                pair[1]
            } else {
                std::array::from_fn(|k| pair[0][k] + t * (pair[1][k] - pair[0][k]))
            };
            done += 1;
            let id = done as Id;
            mesh.nodes.insert(id + 1, Node { xyz, entity: None });
            mesh.elements.insert(
                id,
                Element {
                    kind: Kind::Line,
                    nodes: vec![id, id + 1],
                    entity: None,
                    groups: vec![tags[i]],
                    geometric_tag: Some(i as i32 + 1),
                },
            );
        }
    }
    checkpoint(report, 95)?;
    mesh.validate().map_err(Error::Validation)?;
    checkpoint(report, 100)?;
    Ok(mesh)
}
