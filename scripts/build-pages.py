#!/usr/bin/env python3
"""Assemble the public GitHub Pages files and starter-source downloads."""

import argparse
from pathlib import Path
import shutil
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parent.parent
STARTERS = {
    "python": ("bot.py", "bot.toml", "pokerbots_sdk.py"),
    "cpp": ("bot.cpp", "bot.toml", "build.sh", "LICENSE-nlohmann.txt"),
}


def build(output):
    shutil.copytree(
        ROOT / "web",
        output,
        dirs_exist_ok=True,
        ignore=shutil.ignore_patterns("tests"),
    )
    downloads = output / "downloads"
    downloads.mkdir(exist_ok=True)
    for language, files in STARTERS.items():
        with ZipFile(
            downloads / f"{language}-starter.zip", "w", ZIP_DEFLATED
        ) as archive:
            for name in files:
                archive.write(ROOT / "starters" / language / name, name)
    (output / ".nojekyll").touch()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "target" / "pages")
    output = parser.parse_args().output.resolve()
    if output.is_relative_to(ROOT / "web"):
        parser.error("choose an output directory outside the frontend source")
    build(output)
    print(f"GitHub Pages files built in {output}")


if __name__ == "__main__":
    main()
