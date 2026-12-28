// SPDX-License-Identifier: MIT OR Apache-2.0
//! First-order tetrahedra for one convex, triangulated, outward-oriented shell.
use meshnavo_core::{
    generation::{Error, Progress, Result, checkpoint},
    mesh::{Element, Kind, Mesh, Node, Point, signed_volume, triangle_area},
};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

mod refine;

/// Uniform refinement levels and optional maximum edge length in input units.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub levels: u8,
    pub target_size: Option<f64>,
}

const DISTANCE_TOLERANCE: f64 = 64. * f64::EPSILON;
// Convexity checks each vertex against each face plane. Bound that work
// independently of the number of output tetrahedra.
const MAX_PLANE_TESTS: usize = 16_000_000;

fn invalid(index: usize, reason: &'static str) -> Error {
    Error::Invalid { index, reason }
}

fn normalize(vertices: &[Point]) -> Result<(Vec<Point>, Point, f64)> {
    let mut lo = vertices[0];
    let mut hi = lo;
    for (i, point) in vertices.iter().enumerate() {
        if point.iter().any(|x| !x.is_finite()) {
            return Err(invalid(i, "nonfinite vertex"));
        }
        for k in 0..3 {
            lo[k] = lo[k].min(point[k]);
            hi[k] = hi[k].max(point[k]);
        }
    }
    let scale = (0..3).map(|i| hi[i] - lo[i]).fold(0., f64::max);
    if !scale.is_finite() || scale == 0. {
        return Err(invalid(0, "invalid extent"));
    }
    let points: Vec<_> = vertices
        .iter()
        .map(|p| std::array::from_fn(|i| (p[i] - lo[i]) / scale))
        .collect();
    let mut order: Vec<_> = (0..points.len()).collect();
    order.sort_unstable_by(|&a, &b| {
        points[a]
            .partial_cmp(&points[b])
            .expect("normalized coordinates are finite")
    });
    if let Some(pair) = order
        .windows(2)
        .find(|pair| points[pair[0]] == points[pair[1]])
    {
        return Err(invalid(pair[1], "coincident vertices"));
    }
    Ok((points, lo, scale))
}

/// Generate one tetrahedron per boundary triangle by joining it to an interior node.
/// Faces use zero-based input vertex indices. Output connectivity uses positive IDs.
/// Boundary tags and the material ID are preserved as dimension-specific physical tags.
/// Coplanar boundary triangles may have different tags.
pub fn generate(
    vertices: &[Point],
    faces: &[[usize; 3]],
    boundary_tags: &[i32],
    material_id: i32,
    report: Progress<'_>,
) -> Result<Mesh> {
    generate_with_options(
        vertices,
        faces,
        boundary_tags,
        material_id,
        Options::default(),
        report,
    )
}

/// Generate and conformingly refine the entire solid and its tagged boundary.
pub fn generate_with_options(
    vertices: &[Point],
    faces: &[[usize; 3]],
    boundary_tags: &[i32],
    material_id: i32,
    options: Options,
    report: Progress<'_>,
) -> Result<Mesh> {
    checkpoint(report, 0)?;
    if options
        .target_size
        .is_some_and(|size| !size.is_finite() || size <= 0.)
    {
        return Err(invalid(0, "target size must be finite and positive"));
    }
    if vertices.len() < 4 || faces.len() < 4 || faces.len() != boundary_tags.len() {
        return Err(invalid(
            0,
            "expected a closed triangular shell and one tag per face",
        ));
    }
    if material_id <= 0 {
        return Err(invalid(0, "material ID must be positive"));
    }
    if vertices.len().saturating_mul(faces.len()) > MAX_PLANE_TESTS {
        return Err(Error::Limit);
    }
    let (points, origin, scale) = normalize(vertices)?;
    let center: Point =
        std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / points.len() as f64);
    let unit_rays: Vec<Point> = points
        .iter()
        .map(|p| {
            let [x, y, z] = std::array::from_fn(|k| p[k] - center[k]);
            let length = x.hypot(y).hypot(z);
            [x / length, y / length, z / length]
        })
        .collect();
    let mut edges = BTreeMap::<(usize, usize), (usize, i32)>::new();
    let mut used = vec![false; points.len()];
    let mut solid_angle = 0.;
    for (i, (&face, &tag)) in faces.iter().zip(boundary_tags).enumerate() {
        if i.is_multiple_of(32) {
            checkpoint(report, (i * 80 / faces.len()) as u8)?;
        }
        if tag <= 0 || face.iter().any(|&v| v >= points.len()) {
            return Err(invalid(i, "invalid boundary tag or vertex index"));
        }
        let [a, b, c] = face.map(|v| points[v]);
        let area = triangle_area(a, b, c);
        if area == 0. {
            return Err(invalid(i, "degenerate boundary triangle"));
        }
        // The signed distance to the outward face is three times volume / area.
        let distance = |p| 3. * signed_volume(a, b, c, p) / area;
        if distance(center) >= -DISTANCE_TOLERANCE {
            return Err(invalid(i, "face must point outward from the interior"));
        }
        if points.iter().any(|&p| distance(p) > DISTANCE_TOLERANCE) {
            return Err(invalid(i, "boundary is not convex"));
        }
        for k in 0..3 {
            let u = face[k];
            let v = face[(k + 1) % 3];
            used[u] = true;
            let (count, orientation) = edges.entry((u.min(v), u.max(v))).or_default();
            *count += 1;
            *orientation += if u < v { 1 } else { -1 };
            if *count > 2 {
                return Err(invalid(i, "nonmanifold boundary edge"));
            }
        }
        // An outward closed fan must cover the unit sphere exactly once.
        // Combined with the edge test and convex support planes, this catches
        // multiple coverings without needing pairwise triangle intersections.
        let [u, v, w] = face.map(|id| unit_rays[id]);
        let dot = |x: Point, y: Point| x.iter().zip(y).map(|(a, b)| a * b).sum::<f64>();
        let determinant = 6. * signed_volume([0.; 3], u, v, w);
        solid_angle += 2. * determinant.atan2(1. + dot(u, v) + dot(v, w) + dot(w, u));
    }
    if let Some(index) = used.iter().position(|&used| !used) {
        return Err(invalid(index, "unused vertex"));
    }
    if edges
        .values()
        .any(|&(count, direction)| count != 2 || direction != 0)
    {
        return Err(invalid(
            0,
            "boundary has an open or inconsistently oriented edge",
        ));
    }
    if !solid_angle.is_finite() || (solid_angle - 2. * TAU).abs() > 1e-8 {
        return Err(invalid(0, "boundary must cover a single closed volume"));
    }

    checkpoint(report, 80)?;
    let mut mesh = Mesh::default();
    for (i, &xyz) in vertices.iter().enumerate() {
        mesh.nodes.insert(i as u64 + 1, Node { xyz, entity: None });
    }
    let interior = vertices.len() as u64 + 1;
    mesh.nodes.insert(
        interior,
        Node {
            xyz: std::array::from_fn(|k| origin[k] + scale * center[k]),
            entity: None,
        },
    );
    for (i, (&face, &tag)) in faces.iter().zip(boundary_tags).enumerate() {
        let ids = face.map(|v| v as u64 + 1);
        let id = i as u64 + 1;
        mesh.elements.insert(
            id,
            Element {
                kind: Kind::Triangle,
                nodes: ids.to_vec(),
                entity: None,
                geometric_tag: None,
                groups: vec![tag],
            },
        );
        mesh.elements.insert(
            id + faces.len() as u64,
            Element {
                kind: Kind::Tetrahedron,
                nodes: [interior, ids[0], ids[1], ids[2]].to_vec(),
                entity: None,
                geometric_tag: None,
                groups: vec![material_id],
            },
        );
    }
    let mesh = refine::refine(mesh, options, report)?;
    mesh.validate().map_err(Error::Validation)?;
    checkpoint(report, 100)?;
    Ok(mesh)
}
