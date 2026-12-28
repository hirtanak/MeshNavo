// SPDX-License-Identifier: MIT OR Apache-2.0
//! Sparse external IDs are never used as array offsets.
use std::collections::{BTreeMap, BTreeSet};

pub type Point = [f64; 3];
pub type Id = u64;
/// Dimension, positive tag.
pub type Key = (u8, i32);

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub xyz: Point,
    pub entity: Option<Key>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    pub min: Point,
    pub max: Point,
    pub groups: Vec<i32>,
    pub boundary: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Point,
    Line,
    Triangle,
    Tetrahedron,
    Quadrilateral,
}

impl Kind {
    pub fn node_count(self) -> usize {
        match self {
            Self::Quadrilateral => 4,
            _ => usize::from(self.dimension()) + 1,
        }
    }

    pub fn dimension(self) -> u8 {
        match self {
            Self::Point => 0,
            Self::Line => 1,
            Self::Triangle | Self::Quadrilateral => 2,
            Self::Tetrahedron => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub kind: Kind,
    pub nodes: Vec<Id>,
    pub entity: Option<Key>,
    pub geometric_tag: Option<i32>,
    /// Local physical labels for formats without entity-level membership.
    pub groups: Vec<i32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub nodes: BTreeMap<Id, Node>,
    pub elements: BTreeMap<Id, Element>,
    pub entities: BTreeMap<Key, Entity>,
    pub names: BTreeMap<Key, String>,
}

fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn cross([a, b, c]: Point, [x, y, z]: Point) -> Point {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
fn norm([a, b, c]: Point) -> f64 {
    a.hypot(b).hypot(c)
}

pub fn triangle_area(a: Point, b: Point, c: Point) -> f64 {
    norm(cross(sub(b, a), sub(c, a))) * 0.5
}

pub fn signed_volume(a: Point, b: Point, c: Point, d: Point) -> f64 {
    let [x, y, z] = cross(sub(b, a), sub(c, a));
    let [u, v, w] = sub(d, a);
    (x * u + y * v + z * w) / 6.0
}

fn quad_area(points: [Point; 4]) -> f64 {
    let [a, b, c, d] = points;
    let first = cross(sub(b, a), sub(c, a));
    let second = cross(sub(c, a), sub(d, a));
    let normal: Point = std::array::from_fn(|i| first[i] + second[i]);
    let magnitude = norm(normal);
    if !magnitude.is_finite() || magnitude == 0. {
        return 0.;
    }
    let unit = normal.map(|x| x / magnitude);
    for i in 0..4 {
        let corner = cross(
            sub(points[(i + 1) % 4], points[i]),
            sub(points[(i + 2) % 4], points[i]),
        );
        let projection: f64 = (0..3).map(|k| unit[k] * corner[k]).sum();
        if !projection.is_finite() || projection <= 0. {
            return 0.;
        }
    }
    magnitude * 0.5
}

fn valid_groups(tags: &[i32]) -> bool {
    tags.iter().all(|t| *t > 0)
        && (tags.len() < 2 || tags.iter().collect::<BTreeSet<_>>().len() == tags.len())
}

impl Mesh {
    pub fn physical_groups(&self, id: Id) -> Option<&[i32]> {
        let e = self.elements.get(&id)?;
        Some(match e.entity {
            Some(key) => &self.entities.get(&key)?.groups,
            None => &e.groups,
        })
    }

    /// Inverse incidence, including isolated nodes.
    pub fn incidence(&self) -> Result<BTreeMap<Id, Vec<Id>>, String> {
        self.validate()?;
        let mut result: BTreeMap<_, _> = self.nodes.keys().map(|&n| (n, Vec::new())).collect();
        for (&id, e) in &self.elements {
            for n in &e.nodes {
                result.get_mut(n).expect("validated node").push(id);
            }
        }
        Ok(result)
    }

    pub fn validate(&self) -> Result<(), String> {
        for (&(d, t), name) in &self.names {
            if d > 3 || t <= 0 || name.contains(['"', '\r', '\n', '\0']) {
                return Err(format!("invalid group ({d},{t})"));
            }
        }
        for (&(d, t), entity) in &self.entities {
            if d > 3
                || t <= 0
                || !valid_groups(&entity.groups)
                || (0..3).any(|i| {
                    !entity.min[i].is_finite()
                        || !entity.max[i].is_finite()
                        || entity.min[i] > entity.max[i]
                })
                || (d == 0 && (entity.min != entity.max || !entity.boundary.is_empty()))
                || entity.boundary.iter().any(|b| {
                    b.checked_abs()
                        .is_none_or(|v| !self.entities.contains_key(&(d.saturating_sub(1), v)))
                })
            {
                return Err(format!("invalid entity ({d},{t})"));
            }
        }
        for (&id, n) in &self.nodes {
            if id == 0
                || n.xyz.iter().any(|v| !v.is_finite())
                || n.entity.is_some_and(|k| !self.entities.contains_key(&k))
            {
                return Err(format!("invalid node {id}"));
            }
        }
        for (&id, e) in &self.elements {
            let d = e.kind.dimension();
            if id == 0
                || e.geometric_tag
                    .is_some_and(|v| v <= 0 || e.entity.is_some())
                || e.nodes.len() != e.kind.node_count()
                || !valid_groups(&e.groups)
                || e.entity.is_some_and(|k| {
                    k.0 != d || !self.entities.contains_key(&k) || !e.groups.is_empty()
                })
            {
                return Err(format!("invalid element {id}"));
            }
            let mut p = [[0.; 3]; 4];
            for (i, n) in e.nodes.iter().enumerate() {
                p[i] = self
                    .nodes
                    .get(n)
                    .ok_or_else(|| format!("element {id}: missing node {n}"))?
                    .xyz;
            }
            let [a, b, c, f] = p;
            let measure = match e.kind {
                Kind::Point => 1.,
                Kind::Line => norm(sub(b, a)),
                Kind::Triangle => triangle_area(a, b, c),
                Kind::Quadrilateral => quad_area(p),
                Kind::Tetrahedron => signed_volume(a, b, c, f),
            };
            if !measure.is_finite() || measure <= 0. {
                return Err(format!(
                    "element {id}: degenerate, inverted or out of range"
                ));
            }
        }
        Ok(())
    }
}
