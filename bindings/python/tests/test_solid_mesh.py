# SPDX-License-Identifier: MIT OR Apache-2.0
import unittest

import numpy as np

import meshnavo


class SolidMeshTest(unittest.TestCase):
    def test_tetrahedron_boundary_volume_and_material(self):
        vertices = [(0., 0., 0.), (1., 0., 0.), (0., 1., 0.), (0., 0., 1.)]
        faces = [(0, 2, 1), (0, 1, 3), (1, 2, 3), (2, 0, 3)]
        mesh = meshnavo.tetrahedralize(vertices, faces, [10, 20, 30, 40], material_id=75)
        np.testing.assert_array_equal(mesh.node_ids, np.arange(1, 6))
        np.testing.assert_array_equal(mesh.triangles, np.asarray(faces) + 1)
        np.testing.assert_array_equal(mesh.region_tags, [10, 20, 30, 40])
        np.testing.assert_array_equal(mesh.tetra_material_ids, [75] * 4)
        np.testing.assert_array_equal(mesh.tetrahedron_ids, [5, 6, 7, 8])
        xyz = mesh.nodes[mesh.tetrahedra - 1]
        signed = np.linalg.det(xyz[:, 1:] - xyz[:, :1]) / 6.
        self.assertTrue(np.all(signed > 0.))
        self.assertAlmostEqual(float(signed.sum()), 1. / 6., places=14)
        self.assertTrue(mesh.tetrahedra.flags.owndata)
        self.assertEqual(meshnavo.segment((0., 0., 0.), (1., 0., 0.), 1).tetrahedra.shape, (0, 4))
        with self.assertRaises(ValueError):
            meshnavo.tetrahedralize(vertices, [f[::-1] for f in faces], [10] * 4)

    def test_refinement_preserves_volume_and_boundary(self):
        from collections import Counter

        vertices = [(0., 0., 0.), (1., 0., 0.), (0., 1., 0.), (0., 0., 1.)]
        faces = [(0, 2, 1), (0, 1, 3), (1, 2, 3), (2, 0, 3)]
        tags = [10, 20, 30, 40]
        mesh = meshnavo.tetrahedralize(vertices, faces, tags, 75, levels=2, target_size=.36)
        by_level = meshnavo.tetrahedralize(vertices, faces, tags, 75, levels=2)
        self.assertEqual(by_level.tetrahedra.shape, (256, 4))
        self.assertEqual(mesh.tetrahedra.shape, (2048, 4))
        self.assertEqual(mesh.triangles.shape, (256, 3))
        xyz = mesh.nodes[mesh.tetrahedra - 1]
        measures = np.linalg.det(xyz[:, 1:] - xyz[:, :1]) / 6.
        self.assertTrue(np.all(measures > 0))
        self.assertAlmostEqual(float(measures.sum()), 1. / 6., places=14)
        for i in range(4):
            for j in range(i):
                self.assertLessEqual(np.linalg.norm(xyz[:, i] - xyz[:, j], axis=1).max(), .36)
        np.testing.assert_array_equal(mesh.tetra_material_ids, 75)
        self.assertEqual(Counter(mesh.region_tags), {tag: 64 for tag in tags})
        uses = Counter(tuple(sorted(face)) for a, b, c, d in mesh.tetrahedra
                       for face in ((a,b,c), (a,b,d), (a,c,d), (b,c,d)))
        self.assertEqual({face for face, count in uses.items() if count == 1},
                         {tuple(sorted(face)) for face in mesh.triangles})
        self.assertTrue(set(uses.values()) <= {1, 2})
        with self.assertRaises(ValueError):
            meshnavo.tetrahedralize(vertices, faces, tags, target_size=float("nan"))
