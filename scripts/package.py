"""Package the Linux and Windows release builds from a Linux checkout."""

import hashlib
import io
import os
import re
from pathlib import Path
import shutil
import tarfile
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "doc" / "examples"
ASSETS = ROOT / "assets"


def samples():
    # Exercise both line endings on both platforms, independent of Git EOL settings.
    files = {}
    for name in ("main.cpp", "alignment.txt", "nodepad-font.txt", "周五 待办.txt"):
        text = (EXAMPLES / name).read_text(encoding="utf-8-sig")
        files[name] = text.replace("\n", "\r\n").encode("utf-8-sig")
    for name in ("hello.py", "settings.json", "Lilac.json"):
        files[name] = (EXAMPLES / name).read_text(encoding="utf-8-sig").encode()
    files["gbk.txt"] = "中文\r\nGBK\r\n".encode("gbk")
    files["gb18030.txt"] = "中文😀\nGB18030\n".encode("gb18030")
    files["utf16-le.txt"] = "\ufeff中文\r\n".encode("utf-16-le")
    files["utf16-be.txt"] = "\ufeff中文\n".encode("utf-16-be")
    return files


def package(target, releases):
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    output = releases / version
    if output.exists():
        raise FileExistsError(f"Refusing to replace {output}")
    windows = target / "x86_64-pc-windows-msvc/release/nodepad.exe"
    linux = target / "release/nodepad"
    # The Help menu embeds the Cargo version. Catch stale builds before labeling them.
    marker = re.compile(re.escape(f"Nodepad  {version}".encode()) + rb"(?![0-9.+-])")
    # The X11 icon is also the 128px PNG inside the Windows ICO. Earlier
    # builds of the same candidate have the version marker but no icon.
    icon = (ASSETS / "nodepad.png").read_bytes()
    for binary, magic in ((windows, b"MZ"), (linux, b"\x7fELF")):
        data = binary.read_bytes()
        if not data.startswith(magic) or not marker.search(data):
            raise ValueError(f"Expected Nodepad {version} in {binary}")
        if icon not in data:
            raise ValueError(f"Missing Nodepad icon in {binary}")
    files = samples()
    notes = (ROOT / "scripts/使用说明.txt").read_text(encoding="utf-8").format(version=version)

    releases.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=releases) as tmp:
        stage = Path(tmp) / version
        stage.mkdir()
        shutil.copy2(windows, stage / "nodepad.exe")
        with zipfile.ZipFile(stage / "Nodepad-Windows-x64.zip", "w", zipfile.ZIP_DEFLATED) as archive:
            archive.write(stage / "nodepad.exe", "nodepad.exe")
            archive.writestr("使用说明.txt", notes.replace("\n", "\r\n").encode("utf-8-sig"))
            for name, data in files.items():
                archive.writestr(name, data)
        prefix = f"nodepad-{version}/"
        with tarfile.open(stage / "Nodepad-Linux-x86_64.tar.gz", "w:gz", compresslevel=6) as archive:
            archive.add(linux, arcname=prefix + "nodepad")
            for name in ("nodepad.png", "nodepad.desktop"):
                archive.add(ASSETS / name, arcname=prefix + name)
            for name, data in {**files, "使用说明.txt": notes.encode()}.items():
                entry = tarfile.TarInfo(prefix + name)
                entry.size = len(data)
                archive.addfile(entry, io.BytesIO(data))
        with (stage / "SHA256SUMS").open("x", encoding="ascii") as sums:
            for name in ("Nodepad-Windows-x64.zip", "Nodepad-Linux-x86_64.tar.gz", "nodepad.exe"):
                with (stage / name).open("rb") as file:
                    digest = hashlib.file_digest(file, "sha256").hexdigest()
                sums.write(f"{digest}  {name}\n")
        stage.rename(output)
    return output


if __name__ == "__main__":
    print(package(Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")), ROOT / "releases"))
