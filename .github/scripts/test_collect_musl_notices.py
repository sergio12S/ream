#!/usr/bin/env python3
"""Offline fixtures for the musl notice collector; no packages or runners required."""
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
import collect_musl_notices as m

TOOLCHAIN = "1.100.1-x86_64-unknown-linux-gnu"
TARGET = "x86_64-unknown-linux-musl"


class TestCollector(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="ream-musl-notice-test-")
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.docs = self.root / "docs"
        for pkg in m.PACKAGES:
            (self.docs / pkg).mkdir(parents=True)
            (self.docs / pkg / "copyright").write_bytes(("fixture-" + pkg).encode())
        self.sysroot = self.root / "sysroot"
        self.lib = self.sysroot / "lib/rustlib" / TARGET / "lib/self-contained/libc.a"
        self.lib.parent.mkdir(parents=True)
        self.lib.write_bytes(b"fixture archive; no link claim")
        self.source = self.root / "source"
        self.extracted = self.root / "extracted"
        self.record = m.package_record

    def command(self, *args):
        if args[0] == "rustup":
            if args[-1] == "-Vv":
                return chr(10).join(("rustc fixture", "release: 1.100.1", "host: x86_64-unknown-linux-gnu"))
            return str(self.sysroot)
        if args[0] == "dpkg-query" and args[1] == "-W":
            return f"ii 	{args[-1]}	1.2.4-2	amd64"
        if args[0] == "dpkg-query" and args[1] == "-L":
            return str(self.docs / args[-1] / "copyright")
        raise AssertionError(args)

    def collect(self, toolchain=TOOLCHAIN):
        with patch.object(m, "command", self.command), patch.object(
            m, "package_record", lambda pkg, _, out: self.record(pkg, self.docs, out)
        ):
            m.collect(toolchain, TARGET, self.source)

    def copies(self):
        self.collect()
        shutil.copytree(self.source, self.extracted)

    def test_positive_and_archive_roundtrip(self):
        self.copies()
        manifest = json.loads((self.source / "manifest.json").read_text(encoding="utf8"))
        self.assertEqual(manifest["rust_self_contained_libc"]["sha256"], m.sha(self.lib))
        self.assertEqual([p["name"] for p in manifest["packages"]], list(m.PACKAGES))
        for pkg in m.PACKAGES:
            self.assertEqual((self.source / f"{pkg}.copyright").read_bytes(), (self.docs / pkg / "copyright").read_bytes())
        m.verify(self.source, self.extracted)

    def test_tamper_rejected(self):
        self.copies()
        (self.extracted / "musl.copyright").write_bytes(b"changed")
        with self.assertRaises(SystemExit):
            m.verify(self.source, self.extracted)

    def test_missing_rejected(self):
        self.copies()
        (self.extracted / "musl-dev.copyright").unlink()
        with self.assertRaises(SystemExit):
            m.verify(self.source, self.extracted)

    def test_extra_rejected(self):
        self.copies()
        (self.extracted / "extra").write_text("unexpected")
        with self.assertRaises(SystemExit):
            m.verify(self.source, self.extracted)

    def test_manifest_mismatch_rejected(self):
        self.copies()
        p = self.extracted / "manifest.json"
        p.write_bytes(p.read_bytes() + b" ")
        with self.assertRaises(SystemExit):
            m.verify(self.source, self.extracted)

    def test_wrong_toolchain_rejected(self):
        with self.assertRaises(SystemExit):
            self.collect("1.99.0-x86_64-unknown-linux-gnu")

    def test_unlisted_doc_rejected(self):
        out = self.root / "out"
        out.mkdir()
        with patch.object(m, "command", lambda *a: self.command(*a) if a[1] == "-W" else "/unrelated"):
            with self.assertRaises(SystemExit):
                self.record("musl", self.docs, out)

    def test_empty_doc_rejected(self):
        (self.docs / "musl" / "copyright").write_bytes(b"")
        out = self.root / "out"
        out.mkdir()
        with patch.object(m, "command", self.command):
            with self.assertRaises(SystemExit):
                self.record("musl", self.docs, out)

    def test_missing_doc_rejected(self):
        (self.docs / "musl" / "copyright").unlink()
        out = self.root / "out"
        out.mkdir()
        with patch.object(m, "command", self.command):
            with self.assertRaises(FileNotFoundError):
                self.record("musl", self.docs, out)


if __name__ == "__main__":
    unittest.main()
