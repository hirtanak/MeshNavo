# SPDX-License-Identifier: MIT OR Apache-2.0
import gc
import unittest
from concurrent.futures import ThreadPoolExecutor
import numpy as np
import meshnavo as mn
from meshnavo import gmsh as g

L = [(0., 0.), (3., 0.), (3., 1.), (1., 1.), (1., 2.), (0., 2.)]
TAGS = [11, 12, 13, 14, 15, 16]


def build():
    g.initialize()
    g.model.add("elbow")
    geo = g.model.geo
    points = [geo.addPoint(x, y, 0., tag=10 + i) for i, (x, y) in enumerate(L)]
    lines = [geo.addLine(p, points[(i + 1) % 6], 30 + i) for i, p in enumerate(points)]
    loop = geo.addCurveLoop([lines[i] for i in [0, 3, 1, 4, 2, 5]])
    geo.addPlaneSurface([loop], 101)
    geo.synchronize()
    for curve, tag in zip(lines, TAGS):
        g.model.addPhysicalGroup(1, [curve], tag, str(tag))
    g.model.addPhysicalGroup(2, [101], 7, "材料")
    g.model.mesh.generate(2)
    return g.model.mesh


class TestNative(unittest.TestCase):
    def tearDown(self):
        if g.isInitialized():
            g.finalize()

    def test_equivalence(self):
        mesh = build()
        ids, xyz, param = mesh.getNodes()
        kinds, cells, conn = mesh.getElements()
        m = mn.polygon(np.array(L), np.array(TAGS), region=7)
        np.testing.assert_array_equal(ids, m.node_ids)
        np.testing.assert_array_equal(xyz, m.nodes.ravel())
        self.assertEqual(param.size, 0)
        np.testing.assert_array_equal(kinds, [1, 2])
        for j, (expected_ids, expected_conn) in enumerate(
                [(m.line_ids, m.lines), (m.triangle_ids, m.triangles)]):
            np.testing.assert_array_equal(cells[j], expected_ids)
            np.testing.assert_array_equal(conn[j], expected_conn.ravel())
        self.assertEqual(g.model.getPhysicalName(2, 7), "材料")
        self.assertEqual(len(g.model.getPhysicalGroups()), 7)
        for i, tag in enumerate(m.boundary_tags):
            entity = g.model.getEntitiesForPhysicalGroup(1, tag)[0]
            np.testing.assert_array_equal(mesh.getElements(1, entity)[2][0], m.lines[i])
        np.testing.assert_array_equal(mesh.getElements(2, 101)[1][0], m.triangle_ids)
        self.assertTrue((m.region_tags == 7).all())

    def test_lifetime(self):
        mesh = build()
        ids, xyz, _ = mesh.getNodes()
        conn = mesh.getElements()[2][1]
        original = conn.copy()
        xyz[:] = 99
        self.assertNotEqual(mesh.getNodes()[1][0], 99.)
        mesh.generate(2)
        g.finalize()
        gc.collect()
        np.testing.assert_array_equal(conn, original)
        self.assertEqual(ids.dtype, np.uint64)
        self.assertEqual(xyz.dtype, np.float64)
        self.assertTrue(conn.flags.owndata)
        self.assertEqual(ids.sum(), 21)

    def test_native_ownership(self):
        data = np.array(L)
        m = mn.polygon(data, TAGS, 7, 1)
        data[:] = 99
        points, triangles = m.nodes, m.triangles
        del m
        gc.collect()
        self.assertTrue(points.flags.owndata and triangles.flags.owndata)
        self.assertEqual(triangles.shape, (16, 3))
        self.assertEqual(points.max(), 3.)

    def test_path(self):
        path = mn.polyline([[0.,0.,0.],[3.,0.,0.],[3.,2.,0.]], [3,2], [7,8])
        self.assertEqual(path.nodes.shape, (6,3))
        self.assertEqual(path.triangles.shape, (0,3))
        np.testing.assert_array_equal(path.boundary_tags, [7,7,7,8,8])
        np.testing.assert_array_equal(mn.segment([0]*3,[1]*3,2).lines, [[1,2],[2,3]])

    def test_errors(self):
        with self.assertRaises(RuntimeError):
            g.model.add("missing session")
        with self.assertRaises(ValueError):
            mn.polygon([(0.,0.)]*3, [1]*3)
        with self.assertRaises(ValueError):
            mn.segment([0]*3,[1]*3,0)
        mesh = build()
        with self.assertRaises(NotImplementedError):
            mesh.generate(3)
        with self.assertRaises(RuntimeError):
            mesh.getNodes()
        mesh.generate(2)
        self.assertEqual(len(mesh.getNodes()[0]), 6)
        with self.assertRaises(NotImplementedError):
            g.model.geo.addPoint(0,0,0,0.1)
        with self.assertRaises(ValueError):
            g.model.geo.addPoint(0,0,0,tag=10)

    def test_signed_loop(self):
        g.initialize()
        g.model.add("triangle")
        geo = g.model.geo
        for p in [(0,0),(1,0),(0,1)]:
            geo.addPoint(*p,0)
        for a,b in [(1,2),(3,2),(3,1)]:
            geo.addLine(a,b)
        with self.assertRaises(ValueError):
            geo.addCurveLoop([1,2,3])
        geo.addPlaneSurface([geo.addCurveLoop([1,-2,3])])
        with self.assertRaises(RuntimeError):
            g.model.mesh.generate(2)
        geo.synchronize()
        g.model.mesh.generate(2)
        np.testing.assert_array_equal(g.model.mesh.getElements(1,2)[2][0],[3,2])

    def test_thread_local_sessions(self):
        def worker(_):
            try:
                return build().getNodes()[1]
            finally:
                g.finalize()
        with ThreadPoolExecutor(2) as pool:
            first, second = pool.map(worker, range(2))
        np.testing.assert_array_equal(first, second)
        self.assertFalse(g.isInitialized())
