// SPDX-License-Identifier: MIT OR Apache-2.0
use meshnavo_core::{
    generation::{Error, MAX_ELEMENTS, Progress, Result, checkpoint},
    mesh::{Element, Id, Kind, Mesh, Node, signed_volume},
};
use std::collections::{BTreeMap, btree_map::Entry};

use super::Options;

fn length(mesh: &Mesh, a: Id, b: Id) -> f64 {
    let [x, y, z] = std::array::from_fn(|k| mesh.nodes[&a].xyz[k] - mesh.nodes[&b].xyz[k]);
    x.hypot(y).hypot(z)
}

fn edges([a, b, c, d]: [Id; 4]) -> [(Id, Id); 6] {
    [(a, b), (a, c), (a, d), (b, c), (b, d), (c, d)]
}

fn longest_edge(mesh: &Mesh) -> f64 {
    mesh.elements
        .values()
        .filter(|e| e.kind == Kind::Tetrahedron)
        .flat_map(|e| edges(tetrahedron(e)))
        .map(|(a, b)| length(mesh, a, b))
        .fold(0., f64::max)
}

fn tetrahedron(e: &Element) -> [Id; 4] {
    e.nodes
        .as_slice()
        .try_into()
        .expect("generated tetrahedron")
}

fn add(mesh: &mut Mesh, parent: &Element, nodes: Vec<Id>) {
    mesh.elements.insert(
        mesh.elements.len() as Id + 1,
        Element {
            kind: parent.kind,
            nodes,
            entity: parent.entity,
            geometric_tag: parent.geometric_tag,
            groups: parent.groups.clone(),
        },
    );
}

fn split(mut mesh: Mesh, report: Progress<'_>, percent: u8) -> Result<Mesh> {
    let old = std::mem::take(&mut mesh.elements);
    let count: usize = old
        .values()
        .map(|e| if e.kind == Kind::Triangle { 4 } else { 8 })
        .sum();
    if count > MAX_ELEMENTS {
        return Err(Error::Limit);
    }
    let mut midpoints = BTreeMap::new();
    for (i, parent) in old.values().enumerate() {
        if i.is_multiple_of(1024) {
            checkpoint(report, percent)?;
        }
        let mut midpoint = |a: Id, b: Id| {
            let key = (a.min(b), a.max(b));
            match midpoints.entry(key) {
                Entry::Occupied(entry) => *entry.get(),
                Entry::Vacant(entry) => {
                    let id = mesh.nodes.len() as Id + 1;
                    let (a, b) = (mesh.nodes[&a].xyz, mesh.nodes[&b].xyz);
                    let xyz = std::array::from_fn(|k| a[k].midpoint(b[k]));
                    mesh.nodes.insert(id, Node { xyz, entity: None });
                    *entry.insert(id)
                }
            }
        };
        if parent.kind == Kind::Triangle {
            let [a, b, c] = parent
                .nodes
                .as_slice()
                .try_into()
                .expect("generated triangle");
            let (ab, bc, ca) = (midpoint(a, b), midpoint(b, c), midpoint(c, a));
            for nodes in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
                add(&mut mesh, parent, nodes.to_vec());
            }
            continue;
        }
        let [a, b, c, d] = tetrahedron(parent);
        let [ab, ac, ad, bc, bd, cd] = edges([a, b, c, d]).map(|(u, v)| midpoint(u, v));
        // The octahedron has three possible diagonals between opposite edge
        // midpoints. Its boundary triangulation is independent of the choice.
        let (u, v, ring) = [
            (ab, cd, [ac, ad, bd, bc]),
            (ac, bd, [ab, ad, cd, bc]),
            (ad, bc, [ab, ac, cd, bd]),
        ]
        .into_iter()
        .min_by(|a, b| length(&mesh, a.0, a.1).total_cmp(&length(&mesh, b.0, b.1)))
        .expect("octahedron has diagonals");
        let corners = [
            [a, ab, ac, ad],
            [ab, b, bc, bd],
            [ac, bc, c, cd],
            [ad, bd, cd, d],
        ];
        let middle = std::array::from_fn::<_, 4, _>(|i| [u, v, ring[i], ring[(i + 1) % 4]]);
        for mut nodes in corners.into_iter().chain(middle) {
            let [a, b, c, d] = nodes.map(|id| mesh.nodes[&id].xyz);
            if signed_volume(a, b, c, d) < 0. {
                nodes.swap(2, 3);
            }
            add(&mut mesh, parent, nodes.to_vec());
        }
    }
    Ok(mesh)
}

pub(super) fn refine(mut mesh: Mesh, options: Options, report: Progress<'_>) -> Result<Mesh> {
    let mut level = 0;
    while level < options.levels
        || options
            .target_size
            .is_some_and(|target| longest_edge(&mesh) / target > 1. + 1e-12)
    {
        mesh = split(mesh, report, 81 + level.min(17))?;
        level += 1;
    }
    Ok(mesh)
}
