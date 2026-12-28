// SPDX-License-Identifier: MIT OR Apache-2.0
//! Owned snapshots only. The Python layer allocates NumPy arrays.
use meshnavo::{
    generation::Error,
    mesh::{Kind, Mesh},
    mesh1d, mesh2d, mesh3d,
};
use pyo3::{
    exceptions::{PyInterruptedError, PyValueError},
    prelude::*,
    types::PyBytes,
};

/// Native-endian records. Each element has its ID, node IDs, physical tag
/// and geometric tag, grouped by element width for bulk NumPy conversion.
struct Snapshot {
    node_ids: Vec<u8>,
    xyz: Vec<u8>,
    lines: Vec<u8>,
    triangles: Vec<u8>,
    quads: Vec<u8>,
    tetrahedra: Vec<u8>,
}

type PythonSnapshot = (
    Py<PyBytes>,
    Py<PyBytes>,
    Py<PyBytes>,
    Py<PyBytes>,
    Py<PyBytes>,
    Py<PyBytes>,
);

impl Snapshot {
    fn into_python(self, py: Python<'_>) -> PythonSnapshot {
        let bytes = |data| PyBytes::new(py, data).unbind();
        (
            bytes(&self.node_ids),
            bytes(&self.xyz),
            bytes(&self.lines),
            bytes(&self.triangles),
            bytes(&self.quads),
            bytes(&self.tetrahedra),
        )
    }
}

fn snapshot(result: Result<Mesh, Error>) -> PyResult<Snapshot> {
    let mesh = result.map_err(|err| match err {
        Error::Cancelled => PyInterruptedError::new_err(err.to_string()),
        _ => PyValueError::new_err(err.to_string()),
    })?;
    let mut out = Snapshot {
        node_ids: Vec::with_capacity(mesh.nodes.len() * 8),
        xyz: Vec::with_capacity(mesh.nodes.len() * 24),
        lines: Vec::new(),
        triangles: Vec::new(),
        quads: Vec::new(),
        tetrahedra: Vec::new(),
    };
    for (id, node) in mesh.nodes {
        out.node_ids.extend(id.to_ne_bytes());
        for value in node.xyz {
            out.xyz.extend(value.to_ne_bytes());
        }
    }
    for (id, element) in mesh.elements {
        let records = match element.kind {
            Kind::Line => &mut out.lines,
            Kind::Triangle => &mut out.triangles,
            Kind::Quadrilateral => &mut out.quads,
            Kind::Tetrahedron => &mut out.tetrahedra,
            kind => {
                return Err(PyValueError::new_err(format!(
                    "unsupported element {kind:?}"
                )));
            }
        };
        records.extend(id.to_ne_bytes());
        for node in element.nodes {
            records.extend(node.to_ne_bytes());
        }
        records.extend(element.groups[0].to_ne_bytes());
        records.extend(element.geometric_tag.unwrap_or_default().to_ne_bytes());
    }
    Ok(out)
}

#[pyfunction]
fn polyline(
    py: Python<'_>,
    points: Vec<[f64; 3]>,
    parts: Vec<usize>,
    tags: Vec<i32>,
) -> PyResult<PythonSnapshot> {
    let result = py.detach(move || snapshot(mesh1d::polyline(&points, &parts, &tags)))?;
    Ok(result.into_python(py))
}

#[pyfunction]
#[pyo3(signature = (vertices, tags, region, settings, progress=None))]
fn polygon(
    py: Python<'_>,
    vertices: Vec<[f64; 2]>,
    tags: Vec<i32>,
    region: i32,
    settings: (u8, Option<f64>, bool),
    progress: Option<Py<PyAny>>,
) -> PyResult<PythonSnapshot> {
    let (levels, target_size, recombine) = settings;
    let options = mesh2d::Options {
        levels,
        target_size,
        recombine,
    };
    let result = py.detach(move || {
        let Some(progress) = progress else {
            return snapshot(mesh2d::generate_with_options(
                &vertices,
                &tags,
                region,
                options,
                &mut |_| true,
            ));
        };
        let mut callback_error = None;
        let mut previous = None;
        let result =
            mesh2d::generate_with_options(&vertices, &tags, region, options, &mut |percent| {
                if previous == Some(percent) {
                    return true;
                }
                previous = Some(percent);
                match Python::attach(|py| progress.call1(py, (percent,))?.extract::<bool>(py)) {
                    Ok(proceed) => proceed,
                    Err(err) => {
                        callback_error = Some(err);
                        false
                    }
                }
            });
        if let Some(err) = callback_error {
            return Err(err);
        }
        snapshot(result)
    })?;
    Ok(result.into_python(py))
}

#[pyfunction]
fn tetrahedralize(
    py: Python<'_>,
    vertices: Vec<[f64; 3]>,
    faces: Vec<[usize; 3]>,
    boundary_tags: Vec<i32>,
    material_id: i32,
    levels: u8,
    target_size: Option<f64>,
) -> PyResult<PythonSnapshot> {
    let result = py.detach(move || {
        snapshot(mesh3d::generate_with_options(
            &vertices,
            &faces,
            &boundary_tags,
            material_id,
            mesh3d::Options {
                levels,
                target_size,
            },
            &mut |_| true,
        ))
    })?;
    Ok(result.into_python(py))
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("version", meshnavo::VERSION)?;
    m.add_function(wrap_pyfunction!(polyline, m)?)?;
    m.add_function(wrap_pyfunction!(polygon, m)?)?;
    m.add_function(wrap_pyfunction!(tetrahedralize, m)?)?;
    Ok(())
}
