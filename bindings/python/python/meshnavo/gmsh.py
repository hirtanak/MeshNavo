# SPDX-License-Identifier: MIT OR Apache-2.0
"""Small Gmsh-compatible planar API. One active session per thread."""
from threading import local
from operator import index
import numpy as np
from . import polygon

_state = local()


def isInitialized():
    return int(hasattr(_state, "active"))


def initialize():
    if isInitialized():
        raise RuntimeError("session already initialized")
    _state.active = None


def finalize():
    if not isInitialized():
        raise RuntimeError("initialize first")
    del _state.active


def _current(synchronized=False):
    m = getattr(_state, "active", None)
    if m is None:
        raise RuntimeError("initialize and add a model first")
    if synchronized and not m.ready:
        raise RuntimeError("call model.geo.synchronize first")
    return m


class _Data:
    def __init__(self, name):
        self.name = name
        self.points, self.lines, self.loops, self.faces = {}, {}, {}, {}
        self.groups = {1: {}, 2: {}}
        self.ready = False
        self.output = None

    def add(self, table, tag, value):
        tag = index(tag)
        if tag <= 0:
            tag = max(table, default=0) + 1
        if tag in table or tag > 2147483647:
            raise ValueError(f"duplicate or out-of-range tag {tag}")
        table[tag] = value
        self.ready = False
        self.output = None
        return tag


class _Geo:
    def addPoint(self, x, y, z, meshSize=0., tag=-1):
        m = _current()
        if z != 0 or meshSize != 0:
            raise NotImplementedError("XY only, without point size constraints")
        if not np.isfinite([x, y]).all():
            raise ValueError("nonfinite point")
        return m.add(m.points, tag, (float(x), float(y)))

    def addLine(self, startTag, endTag, tag=-1):
        m = _current()
        if startTag == endTag or startTag not in m.points or endTag not in m.points:
            raise ValueError("line requires two different known points")
        return m.add(m.lines, tag, (startTag, endTag))

    def addCurveLoop(self, curveTags, tag=-1, reorient=False):
        m = _current()
        if reorient:
            raise NotImplementedError("automatic reorientation")
        edges = {}
        for raw in curveTags:
            t = index(raw)
            if abs(t) not in m.lines:
                raise ValueError(f"unknown curve {t}")
            a, b = m.lines[abs(t)]
            if t < 0:
                a, b = b, a
            if a in edges:
                raise ValueError("ambiguous outgoing edge")
            edges[a] = (b, t)
        if len(edges) < 3:
            raise ValueError("at least three lines required")
        first = point = next(iter(edges))
        loop = []
        while point in edges:
            nxt, t = edges.pop(point)
            loop.append((point, t))
            point = nxt
        if point != first or edges:
            raise ValueError("not a single closed directed loop")
        return m.add(m.loops, tag, loop)

    def addPlaneSurface(self, wireTags, tag=-1):
        m = _current()
        if len(wireTags) != 1 or m.faces:
            raise NotImplementedError("one surface without holes")
        if wireTags[0] not in m.loops:
            raise ValueError("unknown curve loop")
        return m.add(m.faces, tag, m.loops[wireTags[0]])

    def synchronize(self):
        _current().ready = True


def _output():
    out = _current(True).output
    if out is None:
        raise RuntimeError("generate a mesh first")
    return out


class _Mesh:
    def generate(self, dim):
        m = _current(True)
        m.output = None
        if dim != 2 or len(m.faces) != 1:
            raise NotImplementedError("generate(2) requires one plane surface")
        face, loop = next(iter(m.faces.items()))
        if len(m.points) != len(loop) or len(m.lines) != len(loop):
            raise NotImplementedError("unused points or curves")

        def group(d, t):
            return next((g for g, (members, _) in m.groups[d].items() if t in members), 1)

        curves = [abs(t) for _, t in loop]
        out = polygon([m.points[p] for p, _ in loop],
                      [group(1, t) for t in curves], group(2, face))
        for i, (_, t) in enumerate(loop):
            if t < 0:
                out.lines[i] = out.lines[i, ::-1].copy()
        m.output = (out, np.array(curves, np.int32), face)

    def getNodes(self, dim=-1, tag=-1, includeBoundary=False, returnParametricCoord=True):
        if dim >= 0 or tag >= 0 or includeBoundary:
            raise NotImplementedError("only global getNodes() is supported")
        out, _, _ = _output()
        return out.node_ids.copy(), out.nodes.flatten(), np.empty(0, np.float64)

    def getElements(self, dim=-1, tag=-1):
        out, curves, face = _output()
        if dim not in (-1, 1, 2) or (dim == -1 and tag >= 0):
            raise NotImplementedError("only line and triangle elements")
        types, ids, nodes = [], [], []
        for d, entities, cell_ids, conn in (
                (1, curves, out.line_ids, out.lines),
                (2, np.full(len(out.triangles), face), out.triangle_ids, out.triangles)):
            if dim in (-1, d):
                mask = entities == tag if tag >= 0 else slice(None)
                if not cell_ids[mask].size:
                    raise ValueError(f"unknown entity {dim}:{tag}")
                types.append(d)
                ids.append(cell_ids[mask].copy())
                nodes.append(conn[mask].flatten())
        return np.array(types, np.int32), ids, nodes


class _Model:
    geo = _Geo()
    mesh = _Mesh()

    def add(self, name):
        if not isInitialized():
            raise RuntimeError("initialize first")
        if _state.active is not None:
            raise NotImplementedError("one model per session")
        _state.active = _Data(name)

    def addPhysicalGroup(self, dim, tags, tag=-1, name=""):
        m = _current(True)
        if dim not in m.groups:
            raise NotImplementedError("only curves and surfaces")
        groups = m.groups[dim]
        members = set(map(index, tags))
        tag = index(tag)
        if tag < 0:
            tag = max(groups, default=0) + 1
        if not 0 < tag <= 2147483647 or tag in groups or not members or not members.issubset(
                m.lines if dim == 1 else m.faces):
            raise ValueError("invalid physical group")
        if any(members & old for old, _ in groups.values()):
            raise NotImplementedError("multiple memberships")
        groups[tag] = (members, name)
        m.output = None
        return tag

    def getPhysicalGroups(self, dim=-1):
        return sorted((d, t) for d, groups in _current(True).groups.items()
                      if dim in (-1, d) for t in groups)

    def getPhysicalName(self, dim, tag):
        return _current(True).groups[dim][tag][1]

    def getEntitiesForPhysicalGroup(self, dim, tag):
        return np.array(sorted(_current(True).groups[dim][tag][0]), np.int32)


model = _Model()
