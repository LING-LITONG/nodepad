import tempfile
import unittest
from pathlib import Path

from scripts.performance_samples import generate


class PerformanceSamplesTest(unittest.TestCase):
    def test_sizes_line_lengths_and_existing_directory_protection(self):
        with tempfile.TemporaryDirectory() as root:
            folder = Path(root) / "samples"
            generate(folder)
            expected = {
                "small.cpp": (100 * 1024, 128),
                "big.cpp": (2 * 1024**2, 128),
                "many.log": (8 * 1024**2, 128),
                "long.txt": (8 * 1024**2, 4096),
                "long.log": (16 * 1024**2, 32768),
            }
            self.assertEqual({p.name for p in folder.iterdir()}, expected.keys())
            for name, (size, width) in expected.items():
                path = folder / name
                self.assertEqual(path.stat().st_size, size)
                with path.open("rb") as file:
                    for line in file:
                        self.assertEqual(len(line), width)
                        self.assertTrue(line.decode("utf-8").endswith("\n"))
            edited = folder / "small.cpp"
            edited.write_bytes(b"edited")
            with self.assertRaises(FileExistsError):
                generate(folder)
            self.assertEqual(edited.read_bytes(), b"edited")
