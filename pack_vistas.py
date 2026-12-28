"""Build the optional offline gallery without shipping the old widget."""
import json
import re
from pathlib import Path
from zipfile import ZipFile


def entries(folder: Path):
    seen = set()
    for row in json.loads((folder / "catalog.json").read_text(encoding="utf8")):
        key = row["id"]
        if not re.fullmatch(r"[a-zA-Z0-9_-]+", key) or key in seen:
            raise ValueError(key)
        seen.add(key)
        yield folder / f"{key}.jpg", f"Vistas/{key}.jpg"
        yield folder / f"{key}.small.jpg", f"Vistas/previews/{key}.jpg"
    for name in ("CREDITS.md", "catalog.json"):
        yield folder / name, f"Vistas/{name}"


def pack(folder: Path, output: Path):
    with ZipFile(output, "w") as archive:
        for source, name in entries(folder):
            archive.write(source, name)


if __name__ == "__main__":
    pack(Path(__file__).resolve().parent / "vistas", Path("X-Taskbar-Vistas.zip"))
