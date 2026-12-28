import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

from pack_vistas import entries, pack


class Gallery(unittest.TestCase):
    def test_assets(self):
        root = Path(__file__).resolve().parents[1] / "vistas"
        items = list(entries(root))
        self.assertEqual(len(items), 306)
        self.assertEqual({p for p, _ in items}, set(root.iterdir()))
        for p, name in items:
            if name.endswith(".jpg"):
                with p.open("rb") as image:
                    self.assertEqual(image.read(2), b"\xff\xd8", name)

    def test_archive(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "catalog.json").write_text('[{"id":"lake"}]')
            for name in ("lake.jpg", "lake.small.jpg", "CREDITS.md"):
                (root / name).write_text(name)
            pack(root, root / "out.zip")
            with ZipFile(root / "out.zip") as archive:
                self.assertEqual(archive.read("Vistas/previews/lake.jpg"), b"lake.small.jpg")
                self.assertEqual(archive.read("Vistas/lake.jpg"), b"lake.jpg")
                self.assertIn("Vistas/CREDITS.md", archive.namelist())
            for data in ('[{"id":"../bad"}]', '[{"id":"x"},{"id":"x"}]'):
                (root / "catalog.json").write_text(data)
                with self.assertRaises(ValueError):
                    list(entries(root))
