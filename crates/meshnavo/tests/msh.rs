// SPDX-License-Identifier: MIT OR Apache-2.0
#![cfg(feature = "msh")]
use meshnavo::msh::{Version, read};
const OLD: &str = r#"$MeshFormat
2.2 0 8
$EndMeshFormat
$PhysicalNames
2
2 9 "inlet face"
3 9 "材料 A"
$EndPhysicalNames
$Nodes
4
42 0 0 0
7 1 0 0
11 0 1 0
95 0 0 1
$EndNodes
$Elements
4
8 15 0 42
12 1 1 6 42 7
21 2 2 9 4 42 7 11
37 4 2 9 3 42 7 11 95
$EndElements
"#;
const NEW: &str = r#"$MeshFormat
4.1 0 8
$EndMeshFormat
$PhysicalNames
2
1 7 "rim"
2 8 "wall top"
$EndPhysicalNames
$Entities
2 1 1 0
1 0 0 0 0
2 1 0 0 0
3 0 0 0 1 0 0 1 7 2 -1 2
9 0 0 0 1 1 0 2 8 10 1 -3
$EndEntities
$Nodes
3 4 2 90
0 1 0 1
90
0 0 0
0 2 0 1
2
1 0 0
2 9 0 2
45
12
1 1 0
0 1 0
$EndNodes
$Elements
2 3 1 100
1 3 1 1
1 90 2
2 9 2 2
100 90 2 45
3 90 45 12
$EndElements
"#;

#[test]
fn ascii_roundtrip() {
    for input in [OLD, NEW] {
        let doc = read(&input.replace('\n', "\r\n")).unwrap();
        let text = doc.write().unwrap();
        assert_eq!(read(&text).unwrap(), doc);
        assert_eq!(read(&text).unwrap().write().unwrap(), text);
        assert_eq!(
            read(&doc.write().unwrap()).unwrap().mesh.incidence(),
            doc.mesh.incidence()
        );
    }
}

#[test]
fn legacy_attributes() {
    let m = read(OLD).unwrap().mesh;
    assert_eq!(m.names[&(3, 9)], "材料 A");
    assert_eq!(m.names[&(2, 9)], "inlet face");
    assert_eq!(m.elements[&21].geometric_tag, Some(4));
    assert_eq!(m.elements[&37].nodes, [42, 7, 11, 95]);
    assert_eq!(m.physical_groups(37).unwrap(), [9]);
    assert_eq!(m.incidence().unwrap()[&42], [8, 12, 21, 37]);
}

#[test]
fn entity_attributes() {
    let m = read(NEW).unwrap().mesh;
    assert_eq!(m.nodes[&45].xyz, [1., 1., 0.]);
    assert_eq!(m.entities[&(1, 3)].boundary, [-1, 2]);
    assert_eq!(m.physical_groups(3).unwrap(), [8, 10]);
    assert_eq!(m.physical_groups(1).unwrap(), [7]);
    assert_eq!(m.incidence().unwrap()[&90], [1, 3, 100]);
}

#[test]
fn invalid_inputs() {
    for (input, from, to) in [
        (OLD, "2.2 0", "2.2 1"),
        (OLD, "2.2", "4.2"),
        (OLD, "95 0 0 1", "95 0 0 NaN"),
        (OLD, "95 0 0 1", "42 0 0 1"),
        (OLD, "37 4", "21 4"),
        (OLD, "21 2", "21 9"),
        (OLD, "11 95", "11 94"),
        (OLD, "11 95", "11 11"),
        (OLD, "42 7 11 95", "7 42 11 95"),
        (OLD, "$EndElements", ""),
        (OLD, "$Nodes\n4", "$Nodes\n999999999999"),
        (NEW, "2 9 0 2", "2 9 1 2"),
        (NEW, "3 4 2 90", "3 4 2 91"),
        (NEW, "2 3 1 100", "2 4 1 100"),
        (NEW, "2 9 2 2", "2 9 1 2"),
        (NEW, "1 -3", "1 -8"),
        (NEW, "2 8 10", "2 8 8"),
        (NEW, "2 9 0 2", "2 5 0 2"),
        (NEW, "$EndElements", "$EndElements\n$NodeData"),
        (NEW, "wall top\"", "wall top"),
    ] {
        let bad = input.replace(from, to);
        assert_ne!(bad, input);
        assert!(read(&bad).is_err(), "accepted {from} -> {to}");
    }
}

#[test]
fn no_lossy_writes() {
    let mut d = read(NEW).unwrap();
    d.version = Version::V22;
    assert!(d.write().is_err());
    d.version = Version::V41;
    d.mesh.nodes.remove(&90);
    assert!(d.write().is_err());
}

#[test]
fn reject_truncations() {
    for text in [OLD.trim(), NEW.trim()] {
        for (i, _) in text.char_indices() {
            assert!(read(&text[..i]).is_err());
        }
    }
}

#[test]
fn quadrilateral_round_trip_and_invalid_order() {
    let quad = NEW.replace("2 3 1 100", "2 2 1 100").replace(
        "2 9 2 2\n100 90 2 45\n3 90 45 12",
        "2 9 3 1\n100 90 2 45 12",
    );
    let doc = read(&quad).unwrap();
    assert_eq!(
        doc.mesh.elements[&100].kind,
        meshnavo::mesh::Kind::Quadrilateral
    );
    assert_eq!(doc.mesh.physical_groups(100).unwrap(), [8, 10]);
    assert_eq!(read(&doc.write().unwrap()).unwrap(), doc);
    assert!(read(&quad.replace("90 2 45 12", "90 45 2 12")).is_err());

    let nodes = OLD.replace("95 0 0 1", "95 1 1 0");
    let quad = nodes.replace("37 4 2 9 3 42 7 11 95", "37 3 2 9 3 42 7 95 11");
    let doc = read(&quad).unwrap();
    assert_eq!(
        doc.mesh.elements[&37].kind,
        meshnavo::mesh::Kind::Quadrilateral
    );
    assert_eq!(read(&doc.write().unwrap()).unwrap(), doc);
}
