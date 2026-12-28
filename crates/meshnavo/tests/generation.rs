// SPDX-License-Identifier: MIT OR Apache-2.0
#[cfg(feature = "mesh1d")]
mod paths {
    use meshnavo::{generation::Error, mesh1d};
    #[test]
    fn joints_and_tags() {
        let p = [[1., 2., 3.], [4., 6., 3.], [4., 6., 5.]];
        let m = mesh1d::polyline(&p, &[2, 4], &[21, 22]).unwrap();
        assert_eq!(m.nodes.len(), 7);
        assert_eq!(m.nodes[&1].xyz, p[0]);
        assert_eq!(m.nodes[&2].xyz, [2.5, 4., 3.]);
        assert_eq!(m.nodes[&3].xyz, p[1]);
        assert_eq!(m.nodes[&7].xyz, p[2]);
        assert_eq!(m.incidence().unwrap()[&3], [2, 3]);
        assert_eq!(m.physical_groups(2).unwrap(), [21]);
        assert_eq!(m.physical_groups(3).unwrap(), [22]);
        assert_eq!(mesh1d::polyline(&p, &[2, 4], &[21, 22]).unwrap(), m);
    }
    #[test]
    fn bad_paths() {
        let a = [0.; 3];
        let b = [1.; 3];
        assert!(mesh1d::segment(a, b, 0, 1).is_err());
        assert!(mesh1d::segment(a, a, 1, 1).is_err());
        assert!(mesh1d::segment(a, b, 1, 0).is_err());
        assert!(mesh1d::segment(a, [f64::INFINITY; 3], 1, 1).is_err());
        assert!(mesh1d::polyline(&[a, b], &[], &[1]).is_err());
        assert_eq!(mesh1d::segment(a, b, usize::MAX, 1), Err(Error::Limit));
        assert_eq!(
            mesh1d::generate(&[a, b], &[4096], &[1], &mut |v| v < 20),
            Err(Error::Cancelled)
        );
        assert!(mesh1d::segment(a, b, 1, 1).is_ok());
    }
}
#[cfg(feature = "mesh2d")]
mod surfaces {
    use meshnavo::{generation::Error, mesh::*, mesh2d};
    const L: [[f64; 2]; 6] = [[0., 0.], [3., 0.], [3., 1.], [1., 1.], [1., 2.], [0., 2.]];
    const TAGS: [i32; 6] = [11, 12, 13, 14, 15, 16];
    #[test]
    fn concave_both_orientations() {
        let mut poly = L;
        for _ in 0..2 {
            for level in 0..=3 {
                let m = mesh2d::polygon(&poly, &TAGS, 77, level).unwrap();
                let mut area = 0.;
                let mut lengths = [0.; 6];
                let mut counts = [0; 6];
                let mut triangles = 0;
                for e in m.elements.values() {
                    let a = m.nodes[&e.nodes[0]].xyz;
                    let b = m.nodes[&e.nodes[1]].xyz;
                    if e.kind == Kind::Triangle {
                        triangles += 1;
                        assert_eq!(e.groups, [77]);
                        let c = m.nodes[&e.nodes[2]].xyz;
                        let cross = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                        assert!(cross > 0.);
                        area += cross / 2.;
                    } else {
                        let i = e.geometric_tag.unwrap() as usize - 1;
                        assert_eq!(e.groups, [TAGS[i]]);
                        let j = (i + 1) % 6;
                        for k in 0..2 {
                            let delta = (poly[j][k] - poly[i][k]) / f64::from(1 << level);
                            assert_eq!(a[k], poly[i][k] + delta * f64::from(counts[i]));
                            assert_eq!(b[k], a[k] + delta);
                        }
                        lengths[i] += (a[0] - b[0]).hypot(a[1] - b[1]);
                        counts[i] += 1;
                    }
                }
                assert_eq!(triangles, 4 * 4_i32.pow(level.into()));
                assert_eq!(counts, [1 << level; 6]);
                assert!((area - 4.).abs() < 1e-12);
                assert!((lengths.iter().sum::<f64>() - 10.).abs() < 1e-12);
                assert_eq!(
                    m.nodes.len(),
                    1 + ((6usize << level) + triangles as usize) / 2
                );
            }
            poly.reverse();
        }
    }
    #[test]
    fn reject_invalid() {
        for p in [
            [[0., 0.], [1., 1.], [0., 1.], [1., 0.]],
            [[0., 0.], [1., 0.], [2., 0.], [3., 0.]],
            [[0., 0.], [1., 0.], [1., 0.], [0., 1.]],
            [[0., 0.], [1., 0.], [0., 1.], [0., 0.]],
            [[0., 0.], [1., 0.], [0.5, 0.], [0., 1.]],
            [[0., 0.], [1., 0.], [f64::NAN, 1.], [0., 1.]],
        ] {
            assert!(mesh2d::polygon(&p, &[1; 4], 1, 0).is_err());
        }
        assert!(mesh2d::polygon(&L, &[1], 1, 0).is_err());
        assert!(mesh2d::polygon(&L, &[0; 6], 1, 0).is_err());
        assert_eq!(mesh2d::polygon(&L, &TAGS, 1, 255), Err(Error::Limit));
    }
    #[test]
    fn preserved_collinear_vertex() {
        let p = [[0., 0.], [1., 0.], [2., 0.], [2., 1.], [0., 1.]];
        let m = mesh2d::polygon(&p, &[1; 5], 1, 0).unwrap();
        assert_eq!(m.elements.len(), 8);
        assert_eq!(m.nodes[&2].xyz, [1., 0., 0.]);
    }
    #[test]
    fn repeat_parallel_and_cancel() {
        let mut events = vec![];
        assert_eq!(
            mesh2d::generate(&L, &TAGS, 77, 2, &mut |v| v < 50),
            Err(Error::Cancelled)
        );
        let job = std::thread::spawn(|| mesh2d::polygon(&L, &TAGS, 77, 2).unwrap());
        let m = mesh2d::generate(&L, &TAGS, 77, 2, &mut |v| {
            events.push(v);
            true
        })
        .unwrap();
        assert!(events.is_sorted());
        assert_eq!(events.last(), Some(&100));
        assert_eq!(m, job.join().unwrap());
        assert_eq!(m, mesh2d::polygon(&L, &TAGS, 77, 2).unwrap());
    }
}
#[cfg(all(feature = "msh", feature = "mesh1d", feature = "mesh2d"))]
#[test]
fn generated_mesh_round_trip() {
    use meshnavo::{mesh1d, mesh2d, msh::*};
    for mesh in [
        mesh1d::segment([0.; 3], [1.; 3], 7, 8).unwrap(),
        mesh2d::polygon(&[[0., 0.], [1., 0.], [0., 1.]], &[9, 8, 7], 6, 2).unwrap(),
    ] {
        let doc = Document {
            version: Version::V22,
            mesh,
        };
        assert_eq!(read(&doc.write().unwrap()).unwrap(), doc);
    }
}
