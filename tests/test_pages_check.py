"""Synthetic upload fixtures exercise the Pages retry and integrity boundary."""
from pathlib import Path
import io
import json
import subprocess
import tarfile
import tempfile
import unittest

from tools.pages_check import verify, visible


def pack(items):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w") as archive:
        for key, body in items:
            item = tarfile.TarInfo(key)
            if body is None:
                item.type = tarfile.SYMTYPE
                item.linkname = "./index.html"
                archive.addfile(item)
            else:
                item.size = len(body)
                archive.addfile(item, io.BytesIO(body))
    return buf.getvalue()


def listing(*ids, run=17):
    return json.dumps({"artifacts": [
        {"id": n, "name": "github-pages-2", "expired": False, "size_in_bytes": 48,
         "digest": "sha256:" + "a"*64, "workflow_run": {"id": run}}
        for n in ids
    ]}).encode()


class PagesUpload(unittest.TestCase):
    def test_upload_becomes_visible_before_deployment(self):
        waits = []
        reads = iter([None, listing(), listing(803)])

        def fetch(endpoint):
            self.assertIn("/actions/runs/17/artifacts?name=github-pages-2", endpoint)
            result = next(reads)
            if result is None:
                raise subprocess.TimeoutExpired("gh", 45)
            return result

        r = visible("sample/game", "17", "github-pages-2", "803", fetch, waits.append)
        self.assertEqual((r["id"], waits), (803, [2, 4]))

    def test_no_deploy_for_a_previous_id_or_ambiguous_name(self):
        for data, cause in [
            (listing(802), RuntimeError),
            (listing(802, 803), ValueError),
            (listing(803, run=18), ValueError),
            (listing(), RuntimeError),
            (listing(803).replace(b"sha256:", b""), ValueError),
        ]:
            with self.subTest(data=data), self.assertRaises(cause):
                visible("sample/game", "17", "github-pages-2", "803", lambda _: data, lambda _: None)

    def test_archive_must_be_identical_to_web_build(self):
        expected = [("./index.html", b"start"), ("./wasm/audio.wasm", b"sound")]
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "wasm").mkdir()
            for name, content in expected:
                (root / name).write_bytes(content)
            self.assertEqual(verify(root, pack(expected)), 2)
            for items in [
                expected[:1], expected + [expected[0]], expected + [("./extra", b"bad")],
                expected[:1] + [("./wasm/audio.wasm", b"other")],
                expected[:1] + [("./wasm/audio.wasm", None)],
                expected[:1] + [("/wasm/audio.wasm", b"sound")],
                expected[:1] + [("../wasm/audio.wasm", b"sound")],
            ]:
                with self.subTest(items=items), self.assertRaises(ValueError):
                    verify(root, pack(items))
            with self.assertRaises(ValueError):
                verify(root, b"a"*(2*1024*1024))
