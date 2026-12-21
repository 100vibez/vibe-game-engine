"""REQ-DEMO-013. Local fixtures only, including the first fetch."""
import hashlib
import io
import json
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

import fetch_demo_content as tool


def material(mode="BLEND", texture=1, alpha=None, transmission=None):
    pbr = {}
    if texture is not None:
        pbr["baseColorTexture"] = {"index": texture}
    if alpha is not None:
        pbr["baseColorFactor"] = [1, 1, 1, alpha]
    result = {"alphaMode": mode, "pbrMetallicRoughness": pbr}
    if transmission is not None:
        result["extensions"] = {"KHR_materials_transmission": {
            "transmissionFactor": transmission, "transmissionTexture": {"index": 1}}}
    return result


def files():
    model = {
        "materials": [dict(material(), name="pane"), material(alpha=1, transmission=0),
                      material("OPAQUE"), material("MASK"), material(alpha=0.8),
                      material(transmission=0.1), material(texture=None),
                      material(texture=0), material(texture=0, transmission=0),
                      dict(material(texture=None), emissiveTexture={"index": 1})],
        "meshes": [{"primitives": [{"material": 0}, {"material": 0}]}],
        "textures": [{"source": 1}, {"source": 0}],
        "images": [{"uri": "alpha.png"}, {"uri": "opaque.jpg"}],
    }
    return {"lamp.gltf": json.dumps(model).encode(), "alpha.png": b"\xff\xd8\xff\xe0",
            "opaque.jpg": b"\x89PNG\r\n\x1a\n"}


class Coverage(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.start = files()
        entries = [dict(path=name, size=len(data), url=name,
                        sha256=hashlib.sha256(data).hexdigest())
                   for name, data in self.start.items()]
        manifest = {"items": [dict(name="lamp", author="fixture", licence="CC0",
                                   use="test", source="fixture", files=entries)],
                    "licences": {"CC0": {"url": "fixture"}}}
        self.enterContext(patch.object(tool, "read_manifest", return_value=manifest))
        self.enterContext(redirect_stdout(io.StringIO()))
        self.enterContext(patch.object(tool.urllib.request, "urlopen",
                                       side_effect=AssertionError("network")))

    def verify(self, operation):
        warnings = io.StringIO()
        with redirect_stderr(warnings):
            operation(self.root)
        lines = warnings.getvalue().splitlines()
        self.assertEqual(len(lines), 2)
        for label, line in zip(["pane", "material 1"], lines):
            for part in ["lamp.gltf", label, "alpha.png", "JPEG supplies no alpha",
                         "opaque", "coverage", "verified", "RGBA PNG"]:
                self.assertIn(part, line)
        for name, data in self.start.items():
            self.assertEqual((self.root / name).read_bytes(), data)

    def test_req_demo_013_fetch_cache_and_check(self):
        def write(url, path, entry):
            path.write_bytes(self.start[url])
        with patch.object(tool, "download", side_effect=write):
            self.verify(tool.fetch)
        with patch.object(tool, "download", side_effect=AssertionError("download")):
            self.verify(tool.fetch)
            self.verify(tool.check)
        (self.root / "lamp.gltf").unlink()
        (self.root / "alpha.png").write_bytes(b"bad")
        with redirect_stdout(io.StringIO()) as out, self.assertRaises(SystemExit):
            tool.check(self.root)
        self.assertIn("missing: lamp.gltf", out.getvalue())
        self.assertIn("differs: alpha.png", out.getvalue())

    def test_req_demo_013_credits_without_models(self):
        with patch.object(tool, "ROOT", self.root), patch.object(
                tool, "CREDITS", self.root / "credits.md"):
            tool.write_credits()
            tool.check_credits()
