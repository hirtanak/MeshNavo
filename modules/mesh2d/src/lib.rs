// SPDX-License-Identifier: MIT OR Apache-2.0
//! Deterministic meshing of a single simple XY polygon.
use meshnavo_core::{generation::*, mesh::*};
use std::collections::HashMap;
type XY = [f64; 2];
type Face = [usize; 3];
type Edge = (usize, usize);
const EPS: f64 = 64.0 * f64::EPSILON;

fn turn(a: XY, b: XY, c: XY) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn edge(a: usize, b: usize) -> Edge {
    (a.min(b), a.max(b))
}
fn intersects(a: XY, b: XY, c: XY, d: XY) -> bool {
    if (0..2)
        .any(|k| a[k].max(b[k]) + EPS < c[k].min(d[k]) || c[k].max(d[k]) + EPS < a[k].min(b[k]))
    {
        return false;
    }
    let separated = |x: f64, y: f64| x.min(y) > EPS || x.max(y) < -EPS;
    !separated(turn(a, b, c), turn(a, b, d)) && !separated(turn(c, d, a), turn(c, d, b))
}

fn normalized(input: &[XY]) -> Result<Vec<XY>> {
    let mut lo = input[0];
    let mut hi = lo;
    for (index, p) in input.iter().enumerate() {
        for k in 0..2 {
            if !p[k].is_finite() {
                return Err(Error::Invalid {
                    index,
                    reason: "nonfinite vertex",
                });
            }
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let scale = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    if scale == 0. || !scale.is_finite() {
        return Err(Error::Invalid {
            index: 0,
            reason: "invalid extent",
        });
    }
    Ok(input
        .iter()
        .map(|p| [(p[0] - lo[0]) / scale, (p[1] - lo[1]) / scale])
        .collect())
}

fn triangulate(p: &[XY], report: Progress<'_>) -> Result<Vec<Face>> {
    let n = p.len();
    let mut area = 0.;
    for i in 0..n {
        if i.is_multiple_of(32) {
            checkpoint(report, (i * 20 / n) as u8)?;
        }
        let a = p[i];
        let b = p[(i + 1) % n];
        let c = p[(i + 2) % n];
        if (b[0] - a[0]).hypot(b[1] - a[1]) <= EPS
            || (turn(a, b, c).abs() <= EPS
                && (b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1]) <= 0.)
        {
            return Err(Error::Invalid {
                index: i,
                reason: "collapsed or backtracking edge",
            });
        }
        area += turn(p[0], a, b);
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if intersects(a, b, p[j], p[(j + 1) % n]) {
                return Err(Error::Intersection {
                    first: i,
                    second: j,
                });
            }
        }
    }
    if area.abs() <= EPS {
        return Err(Error::Invalid {
            index: 0,
            reason: "degenerate polygon",
        });
    }
    let mut ring: Vec<_> = (0..n).collect();
    if area < 0. {
        ring.reverse();
    }
    let mut out = Vec::with_capacity(n - 2);
    while ring.len() > 3 {
        let m = ring.len();
        checkpoint(report, (20 + (n - m) * 30 / n) as u8)?;
        let mut selected = None;
        for i in 0..m {
            let tri = [ring[(i + m - 1) % m], ring[i], ring[(i + 1) % m]];
            let [a, b, c] = tri.map(|v| p[v]);
            if turn(a, b, c) <= EPS {
                continue;
            }
            // Points on the proposed diagonal must also block an ear.
            if ring.iter().any(|&j| {
                !tri.contains(&j)
                    && turn(a, b, p[j]) >= -EPS
                    && turn(b, c, p[j]) >= -EPS
                    && turn(c, a, p[j]) >= -EPS
            }) {
                continue;
            }
            selected = Some((i, tri));
            break;
        }
        let (i, tri) = selected.ok_or(Error::Invalid {
            index: ring[0],
            reason: "no stable ear",
        })?;
        out.push(tri);
        ring.remove(i);
    }
    if turn(p[ring[0]], p[ring[1]], p[ring[2]]) <= EPS {
        return Err(Error::Invalid {
            index: ring[0],
            reason: "degenerate final face",
        });
    }
    out.push([ring[0], ring[1], ring[2]]);
    Ok(out)
}

pub fn polygon(vertices: &[XY], boundary_tags: &[i32], region: i32, levels: u8) -> Result<Mesh> {
    generate(vertices, boundary_tags, region, levels, &mut |_| true)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub levels: u8,
    pub target_size: Option<f64>,
    pub recombine: bool,
}

pub fn generate(
    vertices: &[XY],
    boundary_tags: &[i32],
    region: i32,
    levels: u8,
    report: Progress<'_>,
) -> Result<Mesh> {
    generate_with_options(
        vertices,
        boundary_tags,
        region,
        Options {
            levels,
            ..Options::default()
        },
        report,
    )
}

fn length(a: XY, b: XY) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

fn half_edge(faces: &[Face], index: usize) -> Face {
    let face = faces[index / 3];
    let side = index % 3;
    [face[side], face[(side + 1) % 3], face[(side + 2) % 3]]
}

fn positive_turn(a: XY, b: XY, c: XY) -> Option<f64> {
    let corner = turn(a, b, c);
    (corner.is_finite() && corner > 0.).then_some(corner)
}

fn convex_corners([a, b, c, d]: [XY; 4]) -> Option<[f64; 4]> {
    // Stop at the first invalid corner. A candidate that passes still
    // uses all four original signed turns in the score.
    Some([
        positive_turn(a, b, c)?,
        positive_turn(b, c, d)?,
        positive_turn(c, d, a)?,
        positive_turn(d, a, b)?,
    ])
}

fn quad_side_length([x, y]: XY, [u, v]: XY) -> f64 {
    let (dx, dy) = (u - x, v - y);
    // On an axis-aligned edge, hypot reduces to the other component's
    // magnitude. Keep hypot for oblique edges.
    if dx == 0. {
        dy.abs()
    } else if dy == 0. {
        dx.abs()
    } else {
        dx.hypot(dy)
    }
}

fn quad_score(pts: &[XY], quad: [usize; 4]) -> f64 {
    let points = quad.map(|node| pts[node]);
    let Some(corners) = convex_corners(points) else {
        return 0.;
    };
    let [a, b, c, d] = points;
    let lengths = [
        quad_side_length(a, b),
        quad_side_length(b, c),
        quad_side_length(c, d),
        quad_side_length(d, a),
    ];
    (0..4)
        .map(|k| {
            let sine = corners[k] / lengths[k] / lengths[(k + 1) % 4];
            if sine.is_finite() { sine } else { 0. }
        })
        .fold(1.0_f64, f64::min)
}

fn shared_edges(faces: &[Face], report: Progress<'_>) -> Result<Vec<(usize, usize)>> {
    let mut edges = Vec::with_capacity(3 * faces.len());
    for (i, &[a, b, c]) in faces.iter().enumerate() {
        if i.is_multiple_of(1024) {
            checkpoint(report, 80 + (i * 5 / faces.len()) as u8)?;
        }
        for (side, (a, b)) in [(a, b), (b, c), (c, a)].into_iter().enumerate() {
            let (low, high) = edge(a, b);
            // The generation limit bounds vertex indices below 2^32.
            let key = ((low as u64) << 32) | high as u64;
            edges.push((key, 3 * i + side));
        }
    }
    edges.sort_unstable();

    let mut shared = Vec::new();
    for group in edges.chunk_by(|a, b| a.0 == b.0) {
        match group {
            [(_, earlier), (_, later)] => shared.push((*earlier, *later)),
            [_] => (),
            _ => {
                return Err(Error::Validation(
                    "more than two triangles share an edge".into(),
                ));
            }
        }
    }
    Ok(shared)
}

fn recombine(
    faces: &[Face],
    pts: &[XY],
    report: Progress<'_>,
) -> Result<(Vec<bool>, Vec<[usize; 4]>)> {
    let shared = shared_edges(faces, report)?;
    let shared_count = shared.len();
    let mut candidates = Vec::new();
    for (i, (earlier, later)) in shared.into_iter().enumerate() {
        if i.is_multiple_of(1024) {
            checkpoint(report, 85 + (i * 5 / shared_count) as u8)?;
        }
        let [start, end, d] = half_edge(faces, earlier);
        let [a, b, c] = half_edge(faces, later);
        if (start, end) != (b, a) {
            return Err(Error::Validation(format!(
                "inconsistent triangle edge {:?}",
                edge(a, b)
            )));
        }
        let score = quad_score(pts, [a, d, b, c]);
        if score > EPS {
            candidates.push((score, earlier, later));
        }
    }
    // Keep the original triangle order for equal scores.
    candidates.sort_unstable_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| (a.1 / 3, a.2 / 3).cmp(&(b.1 / 3, b.2 / 3)))
    });
    let mut paired = vec![false; faces.len()];
    let mut quads = Vec::new();
    let candidate_count = candidates.len();
    for (index, (_, earlier, later)) in candidates.into_iter().enumerate() {
        if index.is_multiple_of(1024) {
            checkpoint(report, 90 + (index * 3 / candidate_count) as u8)?;
        }
        let (a, b) = (earlier / 3, later / 3);
        if !paired[a] && !paired[b] {
            paired[a] = true;
            paired[b] = true;
            let [u, v, w] = half_edge(faces, later);
            let [_, _, opposite] = half_edge(faces, earlier);
            quads.push([u, opposite, v, w]);
        }
    }
    Ok((paired, quads))
}

pub fn generate_with_options(
    vertices: &[XY],
    boundary_tags: &[i32],
    region: i32,
    options: Options,
    report: Progress<'_>,
) -> Result<Mesh> {
    checkpoint(report, 0)?;
    let n = vertices.len();
    if n < 3 || boundary_tags.len() != n || region <= 0 {
        return Err(Error::Invalid {
            index: 0,
            reason: "expected a polygon, one tag per edge and positive region",
        });
    }
    if let Some(index) = boundary_tags.iter().position(|&v| v <= 0) {
        return Err(Error::Invalid {
            index,
            reason: "nonpositive boundary tag",
        });
    }
    if n > 4096 {
        return Err(Error::Limit);
    }
    if options
        .target_size
        .is_some_and(|size| !size.is_finite() || size <= 0.)
    {
        return Err(Error::Invalid {
            index: 0,
            reason: "target size must be finite and positive",
        });
    }
    let mut faces = triangulate(&normalized(vertices)?, report)?;
    let mut longest = if options.target_size.is_some() {
        faces
            .iter()
            .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
            .map(|(a, b)| length(vertices[a], vertices[b]))
            .fold(0.0_f64, f64::max)
    } else {
        0.
    };
    let mut levels = 0;
    let mut count = n - 2;
    let mut lines = n;
    while levels < options.levels || options.target_size.is_some_and(|size| longest > size) {
        levels += 1;
        longest *= 0.5;
        count *= 4;
        lines *= 2;
        if count + lines > MAX_ELEMENTS {
            return Err(Error::Limit);
        }
    }
    let mut pts = vertices.to_vec();
    let mut boundary: Vec<_> = (0..n).map(|i| (i, (i + 1) % n, i)).collect();
    for level in 0..levels {
        let edge_count = (3 * faces.len() + boundary.len()) / 2;
        let mut mids = HashMap::with_capacity(edge_count);
        pts.reserve(edge_count);
        let mut next = Vec::with_capacity(faces.len() * 4);
        for (i, [a, b, c]) in faces.into_iter().enumerate() {
            if i.is_multiple_of(1024) {
                checkpoint(report, 50 + level * 3)?;
            }
            let mut mid = |x: usize, y: usize| {
                *mids.entry(edge(x, y)).or_insert_with(|| {
                    let q = std::array::from_fn(|k| pts[x][k].midpoint(pts[y][k]));
                    pts.push(q);
                    pts.len() - 1
                })
            };
            let (u, v, w) = (mid(a, b), mid(b, c), mid(c, a));
            next.extend([[a, u, w], [u, b, v], [w, v, c], [u, v, w]]);
        }
        faces = next;
        let mut split = Vec::with_capacity(boundary.len() * 2);
        for (a, b, i) in boundary {
            let &m = mids
                .get(&edge(a, b))
                .ok_or_else(|| Error::Validation(format!("lost edge {i}")))?;
            split.extend([(a, m, i), (m, b, i)]);
        }
        boundary = split;
    }
    checkpoint(report, 80)?;
    let (paired, quads) = if options.recombine {
        recombine(&faces, &pts, report)?
    } else {
        (vec![false; faces.len()], Vec::new())
    };
    let nodes = pts
        .iter()
        .enumerate()
        .map(|(i, &[x, y])| {
            (
                i as Id + 1,
                Node {
                    xyz: [x, y, 0.],
                    entity: None,
                },
            )
        })
        .collect();
    let mut elements = Vec::with_capacity(count - quads.len() + boundary.len());
    let mut add = |kind, indices: &[usize], group, tag| {
        elements.push((
            elements.len() as Id + 1,
            Element {
                kind,
                nodes: indices.iter().map(|&i| i as Id + 1).collect(),
                entity: None,
                groups: vec![group],
                geometric_tag: Some(tag),
            },
        ));
    };
    let edge_count = (3 * count - 2 * quads.len() + boundary.len()) / 2;
    let mut incidence = HashMap::<Edge, usize>::with_capacity(edge_count);
    let mut area = 0.;
    let triangles = faces
        .iter()
        .zip(paired)
        .filter(|(_, used)| !used)
        .map(|(tri, _)| (Kind::Triangle, tri.as_slice()));
    let quads = quads
        .iter()
        .map(|quad| (Kind::Quadrilateral, quad.as_slice()));
    let validation_start = if options.recombine { 93 } else { 80 };
    for (i, (kind, nodes)) in triangles.chain(quads).enumerate() {
        if i.is_multiple_of(2048) {
            checkpoint(
                report,
                validation_start + (i * usize::from(94 - validation_start) / count) as u8,
            )?;
        }
        let twice: f64 = (1..nodes.len() - 1)
            .map(|k| turn(pts[nodes[0]], pts[nodes[k]], pts[nodes[k + 1]]))
            .sum();
        if twice <= 0. || !twice.is_finite() {
            return Err(Error::Invalid {
                index: i,
                reason: "invalid face orientation",
            });
        }
        area += twice;
        for (a, b) in nodes.iter().zip(nodes.iter().cycle().skip(1)) {
            if options
                .target_size
                .is_some_and(|size| length(pts[*a], pts[*b]) / size > 1. + 1e-12)
            {
                return Err(Error::Invalid {
                    index: i,
                    reason: "face edge exceeds target size",
                });
            }
            *incidence.entry(edge(*a, *b)).or_default() += 1;
        }
        add(kind, nodes, region, 1);
    }
    for (a, b, i) in boundary {
        if incidence.remove(&edge(a, b)) != Some(1) {
            return Err(Error::Validation(format!("boundary mismatch {i}")));
        }
        add(Kind::Line, &[a, b], boundary_tags[i], i as i32 + 1);
    }
    let expected = (1..n - 1)
        .map(|i| turn(pts[0], pts[i], pts[i + 1]))
        .sum::<f64>()
        .abs();
    if !expected.is_finite()
        || !area.is_finite()
        || (area - expected).abs() > expected * 1e-9
        || incidence.values().any(|&v| v != 2)
    {
        return Err(Error::Validation("area or internal edge mismatch".into()));
    }
    checkpoint(report, 95)?;
    let mesh = Mesh {
        nodes,
        elements: elements.into_iter().collect(),
        ..Mesh::default()
    };
    mesh.validate().map_err(Error::Validation)?;
    checkpoint(report, 100)?;
    Ok(mesh)
}
