// SPDX-License-Identifier: MIT OR Apache-2.0
//! Strict ASCII interchange for linear elements.
use meshnavo_core::mesh::*;
use std::{
    collections::BTreeMap,
    fmt::Write,
    str::{FromStr, SplitWhitespace},
};

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    V22,
    V41,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub version: Version,
    pub mesh: Mesh,
}

struct Fields<'a>(SplitWhitespace<'a>);
impl<'a> Fields<'a> {
    fn new(line: &'a str) -> Self {
        Self(line.split_whitespace())
    }
    fn get<T: FromStr>(&mut self) -> Result<T> {
        let word = self.0.next().ok_or("missing field")?;
        word.parse().map_err(|_| format!("invalid field {word}"))
    }
    fn point(&mut self) -> Result<Point> {
        Ok([self.get()?, self.get()?, self.get()?])
    }
    fn list<T: FromStr>(&mut self, count: usize) -> Result<Vec<T>> {
        let mut values = Vec::new();
        for _ in 0..count {
            values.push(self.get()?);
        }
        Ok(values)
    }
    fn finish(mut self) -> Result<()> {
        if self.0.next().is_some() {
            Err("extra fields".into())
        } else {
            Ok(())
        }
    }
}

fn kind(code: u32) -> Result<Kind> {
    match code {
        15 => Ok(Kind::Point),
        1 => Ok(Kind::Line),
        2 => Ok(Kind::Triangle),
        3 => Ok(Kind::Quadrilateral),
        4 => Ok(Kind::Tetrahedron),
        _ => Err(format!("unsupported element type {code}")),
    }
}
fn code(k: Kind) -> u8 {
    match k {
        Kind::Point => 15,
        Kind::Line => 1,
        Kind::Triangle => 2,
        Kind::Quadrilateral => 3,
        Kind::Tetrahedron => 4,
    }
}

fn insert<K: Ord + Copy + std::fmt::Debug, V>(map: &mut BTreeMap<K, V>, k: K, v: V) -> Result<()> {
    if map.insert(k, v).is_some() {
        return Err(format!("duplicate tag {k:?}"));
    }
    Ok(())
}

fn nodes22(f: &mut Fields<'_>, m: &mut Mesh) -> Result<()> {
    for _ in 0..f.get::<usize>()? {
        let id = f.get()?;
        insert(
            &mut m.nodes,
            id,
            Node {
                xyz: f.point()?,
                entity: None,
            },
        )?;
    }
    Ok(())
}
fn elements22(f: &mut Fields<'_>, m: &mut Mesh) -> Result<()> {
    for _ in 0..f.get::<usize>()? {
        let id = f.get()?;
        let k = kind(f.get()?)?;
        let count = f.get::<usize>()?;
        if count > 2 {
            return Err(format!("element {id}: unsupported extra tags"));
        }
        let tags = f.list::<i32>(count)?;
        let groups = tags
            .first()
            .copied()
            .filter(|&v| v != 0)
            .into_iter()
            .collect();
        let geometric_tag = tags.get(1).copied().filter(|&v| v != 0);
        insert(
            &mut m.elements,
            id,
            Element {
                kind: k,
                nodes: f.list(k.node_count())?,
                entity: None,
                groups,
                geometric_tag,
            },
        )?;
    }
    Ok(())
}
fn entities(f: &mut Fields<'_>, m: &mut Mesh) -> Result<()> {
    let counts = f.list::<usize>(4)?;
    for (dim, count) in counts.into_iter().enumerate() {
        for _ in 0..count {
            let tag = f.get()?;
            let min = f.point()?;
            let max = if dim == 0 { min } else { f.point()? };
            let n = f.get()?;
            let groups = f.list(n)?;
            let boundary = if dim == 0 {
                vec![]
            } else {
                let n = f.get()?;
                f.list(n)?
            };
            insert(
                &mut m.entities,
                (dim as u8, tag),
                Entity {
                    min,
                    max,
                    groups,
                    boundary,
                },
            )?;
        }
    }
    Ok(())
}

fn blocks(f: &mut Fields<'_>, m: &mut Mesh, nodes: bool) -> Result<()> {
    let blocks = f.get::<usize>()?;
    let total = f.get::<usize>()?;
    let bounds = (f.get::<Id>()?, f.get::<Id>()?);
    let mut seen = 0usize;
    let mut range = (Id::MAX, 0);
    for _ in 0..blocks {
        let key: Key = (f.get()?, f.get()?);
        let mode = f.get::<u32>()?;
        let n = f.get::<usize>()?;
        if !m.entities.contains_key(&key) || n == 0 || n > total - seen {
            return Err(format!("invalid block {key:?}"));
        }
        seen += n;
        if nodes {
            if mode != 0 {
                return Err("parametric nodes unsupported".into());
            }
            for id in f.list::<Id>(n)? {
                range = (range.0.min(id), range.1.max(id));
                insert(
                    &mut m.nodes,
                    id,
                    Node {
                        xyz: f.point()?,
                        entity: Some(key),
                    },
                )?;
            }
        } else {
            let k = kind(mode)?;
            if k.dimension() != key.0 {
                return Err("wrong element block dimension".into());
            }
            for _ in 0..n {
                let id = f.get::<Id>()?;
                range = (range.0.min(id), range.1.max(id));
                insert(
                    &mut m.elements,
                    id,
                    Element {
                        kind: k,
                        nodes: f.list(k.node_count())?,
                        entity: Some(key),
                        groups: vec![],
                        geometric_tag: None,
                    },
                )?;
            }
        }
    }
    if seen != total || bounds != if seen == 0 { (0, 0) } else { range } {
        return Err("count or ID range mismatch".into());
    }
    Ok(())
}

fn names(body: &str, m: &mut Mesh) -> Result<()> {
    let mut lines = body.lines().map(str::trim).filter(|s| !s.is_empty());
    let mut count = Fields::new(lines.next().ok_or("missing count")?);
    let n = count.get::<usize>()?;
    count.finish()?;
    for _ in 0..n {
        let (prefix, name) = lines
            .next()
            .ok_or("missing name")?
            .split_once('"')
            .ok_or("unquoted name")?;
        let mut f = Fields::new(prefix);
        let key = (f.get()?, f.get()?);
        f.finish()?;
        insert(
            &mut m.names,
            key,
            name.strip_suffix('"').ok_or("unterminated name")?.into(),
        )?;
    }
    if lines.next().is_some() {
        return Err("extra names".into());
    }
    Ok(())
}

fn section<'a>(input: &mut &'a str, name: &str) -> Result<&'a str> {
    let (header, tail) = input
        .trim_start()
        .split_once('\n')
        .ok_or_else(|| format!("missing {name}"))?;
    if header.trim() != format!("${name}") {
        return Err(format!("expected {name}, got {header}"));
    }
    let end = format!("$End{name}");
    let mut offset = 0;
    for line in tail.split_inclusive('\n') {
        if line.trim() == end {
            *input = &tail[offset + line.len()..];
            return Ok(&tail[..offset]);
        }
        offset += line.len();
    }
    Err(format!("missing {end}"))
}

pub fn read(mut input: &str) -> Result<Document> {
    let mut m = Mesh::default();
    let mut fmt = Fields::new(section(&mut input, "MeshFormat")?);
    let version = match fmt.0.next() {
        Some("2.2") => Version::V22,
        Some("4.1") => Version::V41,
        _ => return Err("unsupported version".into()),
    };
    if fmt.get::<u8>()? != 0 || fmt.get::<u8>()? != 8 {
        return Err("expected ASCII, width 8".into());
    }
    fmt.finish()?;
    if input.trim_start().starts_with("$PhysicalNames") {
        names(section(&mut input, "PhysicalNames")?, &mut m)
            .map_err(|e| format!("PhysicalNames: {e}"))?;
    }
    let sections: &[&str] = match version {
        Version::V22 => &["Nodes", "Elements"],
        Version::V41 => &["Entities", "Nodes", "Elements"],
    };
    for &name in sections {
        let mut f = Fields::new(section(&mut input, name)?);
        match (version, name) {
            (_, "Entities") => entities(&mut f, &mut m),
            (Version::V22, "Nodes") => nodes22(&mut f, &mut m),
            (Version::V22, _) => elements22(&mut f, &mut m),
            _ => blocks(&mut f, &mut m, name == "Nodes"),
        }
        .and_then(|_| f.finish())
        .map_err(|e| format!("{name}: {e}"))?;
    }
    if !input.trim().is_empty() {
        return Err("unsupported trailing section".into());
    }
    let doc = Document { version, mesh: m };
    doc.validate()?;
    Ok(doc)
}
impl Document {
    pub fn validate(&self) -> Result<()> {
        let m = &self.mesh;
        m.validate()?;
        if m.names.values().any(|s| s.chars().count() > 127) {
            return Err("name too long".into());
        }
        let classified = self.version == Version::V41;
        if (!classified && !m.entities.is_empty())
            || m.nodes.values().any(|n| n.entity.is_some() != classified)
            || m.elements
                .values()
                .any(|e| e.entity.is_some() != classified || e.groups.len() > 1)
        {
            return Err("classification incompatible with requested MSH version".into());
        }
        Ok(())
    }

    pub fn write(&self) -> Result<String> {
        self.validate()?;
        let m = &self.mesh;
        let version = if self.version == Version::V22 {
            "2.2"
        } else {
            "4.1"
        };
        let mut s = format!("$MeshFormat\n{version} 0 8\n$EndMeshFormat\n");
        if !m.names.is_empty() {
            writeln!(s, "$PhysicalNames\n{}", m.names.len()).unwrap();
            for ((d, t), name) in &m.names {
                writeln!(s, "{d} {t} \"{name}\"").unwrap();
            }
            s.push_str("$EndPhysicalNames\n");
        }
        match self.version {
            Version::V22 => {
                writeln!(s, "$Nodes\n{}", m.nodes.len()).unwrap();
                for (id, n) in &m.nodes {
                    let [x, y, z] = n.xyz;
                    writeln!(s, "{id} {x} {y} {z}").unwrap();
                }
                writeln!(s, "$EndNodes\n$Elements\n{}", m.elements.len()).unwrap();
                for (id, e) in &m.elements {
                    write!(
                        s,
                        "{id} {} 2 {} {}",
                        code(e.kind),
                        e.groups.first().unwrap_or(&0),
                        e.geometric_tag.unwrap_or(0)
                    )
                    .unwrap();
                    append(&mut s, &e.nodes);
                    s.push('\n');
                }
            }
            Version::V41 => write41(m, &mut s),
        }
        s.push_str("$EndElements\n");
        Ok(s)
    }
}
fn append<T: std::fmt::Display>(s: &mut String, values: &[T]) {
    for v in values {
        write!(s, " {v}").unwrap();
    }
}
fn header<T>(s: &mut String, n: usize, map: &BTreeMap<Id, T>) {
    let mut keys = map.keys();
    let min = keys.next().copied().unwrap_or(0);
    let max = keys.next_back().copied().unwrap_or(min);
    writeln!(s, "{n} {} {min} {max}", map.len()).unwrap();
}

fn write41(m: &Mesh, s: &mut String) {
    let mut counts = [0; 4];
    for &(d, _) in m.entities.keys() {
        counts[d as usize] += 1usize;
    }
    let [a, b, c, d] = counts;
    writeln!(s, "$Entities\n{a} {b} {c} {d}").unwrap();
    for (&(dim, tag), e) in &m.entities {
        write!(s, "{tag}").unwrap();
        append(s, &e.min);
        if dim != 0 {
            append(s, &e.max);
        }
        write!(s, " {}", e.groups.len()).unwrap();
        append(s, &e.groups);
        if dim != 0 {
            write!(s, " {}", e.boundary.len()).unwrap();
            append(s, &e.boundary);
        }
        s.push('\n');
    }
    s.push_str("$EndEntities\n$Nodes\n");
    let mut ns = BTreeMap::new();
    for (id, n) in &m.nodes {
        ns.entry(n.entity.unwrap())
            .or_insert_with(Vec::new)
            .push((id, n));
    }
    header(s, ns.len(), &m.nodes);
    for ((dim, tag), rows) in ns {
        writeln!(s, "{dim} {tag} 0 {}", rows.len()).unwrap();
        for (id, _) in &rows {
            writeln!(s, "{id}").unwrap();
        }
        for (_, n) in rows {
            let [x, y, z] = n.xyz;
            writeln!(s, "{x} {y} {z}").unwrap();
        }
    }
    s.push_str("$EndNodes\n$Elements\n");
    let mut es = BTreeMap::new();
    for (id, e) in &m.elements {
        es.entry((e.entity.unwrap(), e.kind))
            .or_insert_with(Vec::new)
            .push((id, e));
    }
    header(s, es.len(), &m.elements);
    for (((dim, tag), kind), rows) in es {
        writeln!(s, "{dim} {tag} {} {}", code(kind), rows.len()).unwrap();
        for (id, e) in rows {
            write!(s, "{id}").unwrap();
            append(s, &e.nodes);
            s.push('\n');
        }
    }
}
