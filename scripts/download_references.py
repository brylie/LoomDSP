#!/usr/bin/env python3
"""Download local reference recordings for Kudelma analysis."""

import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import tempfile
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "crates/kudelma-analysis/src/review/iowa.json"
VCSL = "https://www.dropbox.com/s/t9i75ur4i0x0n1j/VCSL-1.2.2-RC.zip?dl=1"
TERMS = "https://versilian-studios.com/vcsl/"


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def outside_repo(path):
    path = path.expanduser().resolve()
    if any((p / ".git").exists() for p in (path, *path.parents)):
        raise ValueError("choose a folder outside every Git checkout")
    return path


def download(url, target, expected=None):
    if target.exists():
        if expected and digest(target) == expected:
            print("ready ", target.name)
            return
        raise ValueError(f"file already exists or differs: {target}")
    target.parent.mkdir(parents=True, exist_ok=True)
    fd, name = tempfile.mkstemp(prefix=".kudelma-download-", dir=target.parent)
    temp = Path(name)
    try:
        with os.fdopen(fd, "wb") as out:
            subprocess.run(
                [
                    "curl",
                    "--fail",
                    "--location",
                    "--silent",
                    "--show-error",
                    "--connect-timeout",
                    "30",
                    url,
                ],
                stdout=out,
                check=True,
            )
        if expected and digest(temp) != expected:
            raise ValueError(f"hash mismatch: {target.name}")
        os.link(temp, target)
        print("saved ", target.name)
    finally:
        temp.unlink(missing_ok=True)


def iowa(folder):
    for manifest in (MANIFEST, MANIFEST.with_name("iowa-strings.json")):
        for item in json.loads(manifest.read_text(encoding="utf-8")):
            if Path(item["file"]).name != item["file"]:
                raise ValueError("invalid filename in Iowa manifest")
            download(item["source"], folder / item["file"], item["sha256"])


def vcsl(folder, archive=None):
    """Keep the source archive and extract only audio, retaining its hierarchy."""
    dest = folder / "vcsl"
    dest.mkdir(parents=True, exist_ok=True)
    archive = (
        Path(archive).expanduser().resolve() if archive else dest / "VCSL-1.2.2-RC.zip"
    )
    if not archive.exists():
        download(VCSL, archive)
    rows = []
    with zipfile.ZipFile(archive) as z:
        for item in z.infolist():
            path = PurePosixPath(item.filename)
            if item.is_dir() or path.suffix.lower() not in (
                ".wav",
                ".aif",
                ".aiff",
                ".flac",
            ):
                continue
            if (
                path.is_absolute()
                or any(p in ("..", ".", "") for p in path.parts)
                or "\\" in item.filename
            ):
                raise ValueError(f"unsafe archive member: {item.filename}")
            target = dest.joinpath("audio", *path.parts)
            if target.is_symlink() or any(
                p.is_symlink() for p in target.parents if p == dest or dest in p.parents
            ):
                raise ValueError(f"symlink in destination: {target}")
            target.parent.mkdir(parents=True, exist_ok=True)
            fd, name = tempfile.mkstemp(prefix=".kudelma-extract-", dir=target.parent)
            temp = Path(name)
            try:
                with z.open(item) as source, os.fdopen(fd, "wb") as out:
                    shutil.copyfileobj(source, out, length=1024 * 1024)
                if target.exists():
                    if digest(temp) != digest(target):
                        raise ValueError(f"file differs: {target}")
                else:
                    os.link(temp, target)
            finally:
                temp.unlink(missing_ok=True)
            rows.append(
                {
                    "file": str(target.relative_to(dest)),
                    "sha256": digest(target),
                    "bytes": target.stat().st_size,
                }
            )
    if not rows:
        raise ValueError("archive contained no supported audio")
    (dest / "manifest.json").write_text(
        json.dumps(
            {
                "source": VCSL,
                "terms": TERMS,
                "licence": "CC0",
                "accessed": str(datetime.date.today()),
                "archive_sha256": digest(archive),
                "files": rows,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    print(f"{len(rows)} VCSL recordings in {dest / 'audio'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("collection", choices=["iowa", "vcsl"])
    parser.add_argument(
        "--folder",
        type=Path,
        default=os.environ.get("KUDELMA_REFERENCES"),
        help="outside Git, defaults to KUDELMA_REFERENCES",
    )
    parser.add_argument("--archive", type=Path, help="existing VCSL ZIP")
    args = parser.parse_args()
    try:
        if not args.folder:
            raise ValueError("give --folder or set KUDELMA_REFERENCES")
        folder = outside_repo(Path(args.folder))
        folder.mkdir(parents=True, exist_ok=True)
        if args.collection == "iowa":
            if args.archive:
                raise ValueError("--archive is for VCSL")
            iowa(folder)
        else:
            vcsl(folder, args.archive)
    except (
        OSError,
        ValueError,
        zipfile.BadZipFile,
        subprocess.CalledProcessError,
    ) as e:
        parser.exit(1, f"reference download failed: {e}\n")


if __name__ == "__main__":
    main()
