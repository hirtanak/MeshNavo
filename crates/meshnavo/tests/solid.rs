// SPDX-License-Identifier: MIT OR Apache-2.0
#![cfg(feature = "mesh3d")]

use meshnavo::{
    generation::Error,
    mesh::{Kind, Point, signed_volume},
    mesh3d::generate,
};
use std::collections::BTreeMap;

const BOX: [Point; 8] = [
    [0., 0., 0.],
    [2., 0., 0.],
    [2., 3., 0.],
    [0., 3., 0.],
    [0., 0., 4.],
    [2., 0., 4.],
    [2., 3., 4.],
    [0., 3., 4.],
];
const FACES: [[usize; 3]; 12] = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
];
const TAGS: [i32; 12] = [11, 11, 12, 12, 13, 13, 14, 14, 15, 15, 16, 16];

#[test]
fn volume_boundary_orientation_material_and_determinism() {
    let vertices = BOX.map(|[x, y, z]| [x - y + 10., x + y - 20., z + 30.]);
    let mut progress = Vec::new();
    let mesh = generate(&vertices, &FACES, &TAGS, 23, &mut |p| {
        progress.push(p);
        true
    })
    .unwrap();
    assert_eq!(
        mesh,
        generate(&vertices, &FACES, &TAGS, 23, &mut |_| true).unwrap()
    );
    assert_eq!(progress.first(), Some(&0));
    assert_eq!(progress.last(), Some(&100));
    assert_eq!(mesh.nodes.len(), 9);
    assert_eq!(mesh.elements.len(), 24);

    let mut uses = BTreeMap::<_, Vec<_>>::new();
    let mut volume = 0.;
    let mut key = |[a, b, c]: [u64; 3]| {
        let mut ids = [a, b, c];
        ids.sort_unstable();
        let parity = if (a > b) ^ (b > c) ^ (a > c) { -1 } else { 1 };
        uses.entry(ids).or_default().push(parity);
    };
    for (&id, element) in &mesh.elements {
        if element.kind == Kind::Tetrahedron {
            assert_eq!(mesh.physical_groups(id), Some(&[23][..]));
            let [a, b, c, d] = element.nodes.as_slice().try_into().unwrap();
            let [pa, pb, pc, pd] = [a, b, c, d].map(|id| mesh.nodes[&id].xyz);
            let signed = signed_volume(pa, pb, pc, pd);
            assert!(signed.is_finite() && signed > 0.);
            volume += signed;
            for face in [[b, c, d], [a, d, c], [a, b, d], [a, c, b]] {
                key(face);
            }
        }
    }
    assert!((volume - 48.).abs() < 1e-12);

    for (i, (&face, &tag)) in FACES.iter().zip(&TAGS).enumerate() {
        let id = i as u64 + 1;
        let element = &mesh.elements[&id];
        assert_eq!(element.kind, Kind::Triangle);
        let output = face.map(|v| v as u64 + 1);
        assert_eq!(element.nodes, output);
        assert_eq!(mesh.physical_groups(id), Some(&[tag][..]));
        let [a, b, c] = output;
        let mut sorted = output;
        sorted.sort_unstable();
        let parity = if (a > b) ^ (b > c) ^ (a > c) { -1 } else { 1 };
        assert_eq!(uses.remove(&sorted), Some(vec![parity]));
    }
    assert_eq!(uses.len(), 18);
    assert!(uses.values().all(|f| f.len() == 2 && f[0] == -f[1]));

    #[cfg(feature = "msh")]
    {
        use meshnavo::msh::{Document, Version, read};
        let doc = Document {
            version: Version::V22,
            mesh,
        };
        assert_eq!(read(&doc.write().unwrap()).unwrap(), doc);
    }
}

#[test]
fn rejects_invalid_shells_and_cancels() {
    assert!(generate(&BOX, &FACES[..11], &TAGS[..11], 23, &mut |_| true).is_err());
    let mut faces = FACES;
    faces[0].swap(1, 2);
    assert!(generate(&BOX, &faces, &TAGS, 23, &mut |_| true).is_err());
    faces[0] = FACES[1];
    assert!(generate(&BOX, &faces, &TAGS, 23, &mut |_| true).is_err());
    let mut dent = BOX;
    dent[6] = [1., 1.5, 2.];
    assert!(generate(&dent, &FACES, &TAGS, 23, &mut |_| true).is_err());
    let mut duplicate = BOX;
    duplicate[6] = duplicate[7];
    assert!(generate(&duplicate, &FACES, &TAGS, 23, &mut |_| true).is_err());
    let mut tags = TAGS;
    tags[2] = 0;
    assert!(generate(&BOX, &FACES, &tags, 23, &mut |_| true).is_err());
    assert!(generate(&BOX, &FACES, &TAGS, 0, &mut |_| true).is_err());
    assert!(matches!(
        generate(&BOX, &FACES, &TAGS, 23, &mut |p| p < 80),
        Err(Error::Cancelled)
    ));
}
