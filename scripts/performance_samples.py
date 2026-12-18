"""Generate reproducible UTF-8 editor workloads in a new directory."""

import argparse
from pathlib import Path

# Widths include the single LF byte.
SAMPLES = (
    ("small.cpp", 800, 128),
    ("many.log", 65536, 128),
    ("long.txt", 2048, 4096),
    ("big.cpp", 16384, 128),
    ("long.log", 512, 32768),
)


def generate(directory: Path) -> None:
    directory.mkdir(parents=True, exist_ok=False)
    for name, rows, width in SAMPLES:
        with (directory / name).open("xb") as file:
            for i in range(rows):
                if name.endswith(".cpp"):
                    code = f"int sample_{i:06d}(int x) {{ return x + {i}; }} // 中文注释"
                    line = code.encode().ljust(width - 1, b".")
                else:
                    line = b"".join(
                        f"{i:06d}-{j:05d} INFO 节点已启动 request={i * 17 + j:09d} zone=a "
                        .encode().ljust(64, b".")
                        for j in range(width // 64)
                    )[:-1]
                file.write(line + b"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="New directory for the five sample files")
    generate(parser.parse_args().directory)
