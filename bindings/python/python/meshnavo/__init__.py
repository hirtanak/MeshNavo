# SPDX-License-Identifier: MIT OR Apache-2.0
"""MeshNavo native interface. Connectivity contains positive node IDs."""
from dataclasses import dataclass, field
import numpy as np
from . import _native

__version__ = _native.version


@dataclass(frozen=True)
class Mesh:
    node_ids: np.ndarray
    nodes: np.ndarray
    lines: np.ndarray
    triangles: np.ndarray
    line_ids: np.ndarray
    triangle_ids: np.ndarray
    boundary_tags: np.ndarray
    region_tags: np.ndarray
    edge_ids: np.ndarray
    quads: np.ndarray = field(default_factory=lambda: np.empty((0, 4), np.uint64))
    quad_ids: np.ndarray = field(default_factory=lambda: np.empty(0, np.uint64))
    quad_region_tags: np.ndarray = field(default_factory=lambda: np.empty(0, np.int32))
    tetrahedra: np.ndarray = field(default_factory=lambda: np.empty((0, 4), np.uint64))
    tetrahedron_ids: np.ndarray = field(default_factory=lambda: np.empty(0, np.uint64))
    tetra_material_ids: np.ndarray = field(default_factory=lambda: np.empty(0, np.int32))


# The private Rust snapshot groups fixed-width records by element kind.
_RECORDS = tuple(np.dtype([
    ("id", np.uint64), ("nodes", np.uint64, (width,)),
    ("physical", np.int32), ("geometric", np.int32),
]) for width in (2, 3, 4, 4))


def _snapshot(raw):
    ids, points, *cells = raw
    lines, triangles, quads, tetrahedra = (
        np.frombuffer(buffer, dtype=dtype)
        for buffer, dtype in zip(cells, _RECORDS, strict=True)
    )
    return Mesh(
        np.frombuffer(ids, np.uint64).copy(),
        np.frombuffer(points, np.float64).reshape(-1, 3).copy(),
        lines["nodes"].copy(), triangles["nodes"].copy(),
        lines["id"].copy(), triangles["id"].copy(),
        lines["physical"].copy(), triangles["physical"].copy(),
        lines["geometric"].copy(), quads["nodes"].copy(),
        quads["id"].copy(), quads["physical"].copy(),
        tetrahedra["nodes"].copy(), tetrahedra["id"].copy(), tetrahedra["physical"].copy(),
    )


def polyline(points, parts, tags):
    """Split each 3D segment by count and assign its physical tag."""
    return _snapshot(_native.polyline(points, parts, tags))


def segment(a, b, parts, tag=1):
    return polyline([a, b], [parts], [tag])


def polygon(vertices, boundary_tags, region=1, levels=0, *, progress=None, target_size=None, recombine=False):
    """Mesh an XY polygon, with one tag per outgoing edge.

    target_size limits edge length in input units. levels is the minimum
    uniform subdivision count. recombine pairs triangles into convex quads
    where possible; triangles without a valid partner are kept.

    A progress callback receives an integer percentage. Return True to
    continue or False to cancel with InterruptedError. Callback exceptions
    propagate to the caller.
    """
    return _snapshot(_native.polygon(vertices, boundary_tags, region, (levels, target_size, recombine), progress))


def tetrahedralize(vertices, faces, boundary_tags, material_id=1, *, levels=0, target_size=None):
    """Mesh one convex closed shell using outward triangles with zero-based vertex indices.

    Returned connectivity uses positive node IDs. Boundary triangles retain their
    tags in region_tags and tetrahedra retain material_id in tetra_material_ids.
    levels sets the minimum uniform refinement count; target_size limits edge length.
    """
    return _snapshot(_native.tetrahedralize(vertices, faces, boundary_tags, material_id, levels, target_size))
