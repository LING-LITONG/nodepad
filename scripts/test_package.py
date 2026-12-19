import hashlib
import tarfile
import tempfile
import tomllib
import unittest
import zipfile
from pathlib import Path

from scripts.package import ROOT, package


class PackageTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.target = Path(tmp.name)
        self.output = self.target / "releases"
        self.version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
        self.windows = self.target / "x86_64-pc-windows-msvc/release/nodepad.exe"
        self.linux = self.target / "release/nodepad"
        self.icon = (ROOT / "assets/nodepad.png").read_bytes()
        for path, magic in ((self.windows, b"MZ"), (self.linux, b"\x7fELF")):
            path.parent.mkdir(parents=True)
            path.write_bytes(magic + self.icon + f"Nodepad  {self.version}".encode())
        self.linux.chmod(0o755)

    def test_packages_preserve_samples_and_exclude_unrelated_files(self):
        (self.linux.parent / "private.txt").write_text("not a sample")
        out = package(self.target, self.output)
        self.assertEqual(out.name, self.version)
        examples = {
            "main.cpp", "hello.py", "settings.json", "alignment.txt", "nodepad-font.txt",
            "gbk.txt", "gb18030.txt", "utf16-le.txt", "utf16-be.txt",
            "周五 待办.txt", "Lilac.json", "使用说明.txt",
        }
        prefix = f"nodepad-{self.version}/"
        with (
            zipfile.ZipFile(out / "Nodepad-Windows-x64.zip") as win,
            tarfile.open(out / "Nodepad-Linux-x86_64.tar.gz") as linux,
        ):
            self.assertCountEqual(win.namelist(), examples | {"nodepad.exe"})
            linux_files = {"nodepad", "nodepad.desktop", "nodepad.png"}
            self.assertCountEqual(linux.getnames(), [prefix + f for f in examples | linux_files])
            desktop = linux.extractfile(prefix + "nodepad.desktop").read().decode().splitlines()
            self.assertIn("Icon=nodepad", desktop)
            self.assertIn("Exec=nodepad %F", desktop)
            self.assertEqual(linux.extractfile(prefix + "nodepad.png").read(), self.icon)
            self.assertTrue(linux.getmember(prefix + "nodepad").mode & 0o111)
            self.assertEqual(win.read("nodepad.exe"), (out / "nodepad.exe").read_bytes())
            for name in examples - {"使用说明.txt"}:
                self.assertEqual(win.read(name), linux.extractfile(prefix + name).read())
            self.assertTrue(win.read("main.cpp").startswith(b"\xef\xbb\xbf#include <iostream>\r\n"))
            self.assertEqual(win.read("gbk.txt"), b"\xd6\xd0\xce\xc4\r\nGBK\r\n")
            self.assertEqual(win.read("gb18030.txt"), b"\xd6\xd0\xce\xc4\x94\x39\xfc\x36\nGB18030\n")
            self.assertEqual(win.read("utf16-le.txt"), b"\xff\xfe\x2d\x4e\x87\x65\r\0\n\0")
            self.assertEqual(win.read("utf16-be.txt"), b"\xfe\xff\x4e\x2d\x65\x87\0\n")
            self.assertNotIn(b"\r", win.read("hello.py"))
            self.assertEqual(win.read("Lilac.json").decode(), (ROOT / "doc/examples/Lilac.json").read_text())
            self.assertIn(self.version, win.read("使用说明.txt").decode("utf-8-sig"))
        with self.assertRaises(FileExistsError):
            package(self.target, self.output)

    def test_checksums_cover_only_the_distributed_binaries(self):
        out = package(self.target, self.output)
        expected = {
            "nodepad.exe", "Nodepad-Windows-x64.zip", "Nodepad-Linux-x86_64.tar.gz"
        }
        lines = (out / "SHA256SUMS").read_text(encoding="ascii").splitlines()
        self.assertEqual(len(lines), len(expected))
        for line in lines:
            checksum, name = line.split("  ")
            self.assertIn(name, expected)
            expected.remove(name)
            self.assertEqual(checksum, hashlib.sha256((out / name).read_bytes()).hexdigest())

    def test_mismatched_builds_leave_no_partial_release(self):
        self.linux.write_bytes(self.linux.read_bytes() + b"0")
        with self.assertRaises(ValueError):
            package(self.target, self.output)
        self.assertFalse((self.output / self.version).exists())

    def test_same_version_without_icon_is_rejected(self):
        for path in (self.windows, self.linux):
            with self.subTest(binary=path.name):
                original = path.read_bytes()
                path.write_bytes(original.replace(self.icon, b""))
                with self.assertRaisesRegex(ValueError, "icon"):
                    package(self.target, self.output)
                self.assertFalse((self.output / self.version).exists())
                path.write_bytes(original)
