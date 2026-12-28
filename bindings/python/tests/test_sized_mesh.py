# SPDX-License-Identifier: MIT OR Apache-2.0
import unittest

import meshnavo
import numpy as np


class SizedMeshTest(unittest.TestCase):
    rectangle = [(0., 0.), (30., 0.), (30., 10.), (0., 10.)]
    tags = [11, 12, 13, 14]

    def test_size_and_recombination(self):
        mesh = meshnavo.polygon(self.rectangle, self.tags, 7, target_size=10., recombine=True)
        self.assertEqual(mesh.quads.shape, (16, 4))
        self.assertEqual(mesh.triangles.shape, (0, 3))
        np.testing.assert_array_equal(mesh.quad_region_tags, [7] * 16)
        for column in (mesh.nodes, mesh.quads, mesh.quad_ids, mesh.quad_region_tags):
            self.assertTrue(column.flags.owndata)
            self.assertTrue(column.flags.writeable)
            self.assertTrue(column.flags.c_contiguous)
        self.assertEqual(len(set(mesh.quad_ids) | set(mesh.line_ids)), 32)
        xyz = mesh.nodes[mesh.quads - 1]
        edges = np.roll(xyz, -1, axis=1) - xyz
        self.assertLessEqual(np.linalg.norm(edges, axis=2).max(), 10.)
        self.assertTrue(np.all(np.cross(edges, np.roll(edges, -1, axis=1))[:, :, 2] > 0))
        a, b, c, d = xyz.transpose(1, 0, 2)
        area = np.cross(b-a, c-a)[:, 2] + np.cross(c-a, d-a)[:, 2]
        self.assertAlmostEqual(area.sum() / 2, 300.)
        for tag in self.tags:
            self.assertEqual(np.count_nonzero(mesh.boundary_tags == tag), 4)
        for tag, edge in zip(mesh.boundary_tags, mesh.lines):
            i = tag - 11
            axis = i % 2
            np.testing.assert_array_equal(mesh.nodes[edge - 1, 1 - axis],
                                          [self.rectangle[i][1 - axis]] * 2)

    def test_fallback_limits_and_cancel(self):
        concave = [(0., 0.), (2., 0.), (0.5, 0.5), (0., 2.)]
        mesh = meshnavo.polygon(concave, self.tags, recombine=True)
        self.assertEqual(mesh.triangles.shape, (2, 3))
        self.assertEqual(mesh.quads.shape, (0, 4))
        for size in (0., -1., float("inf"), float("nan"), 1e-30):
            with self.assertRaises(ValueError):
                meshnavo.polygon(self.rectangle, self.tags, target_size=size, recombine=True)
        with self.assertRaises(InterruptedError):
            meshnavo.polygon(self.rectangle, self.tags, target_size=10., recombine=True,
                             progress=lambda percent: percent < 90)
        mesh = meshnavo.polygon(self.rectangle, self.tags, target_size=10.)
        self.assertEqual(mesh.triangles.shape, (32, 3))
