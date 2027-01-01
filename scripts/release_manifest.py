"""Generate the desktop agent catalog and checksums from a complete release folder."""
import argparse
import hashlib
import json
from pathlib import Path

REPOSITORY = "itslaputa/system-I2-public"
ROOT = Path(__file__).resolve().parents[1]
PLATFORMS = [
    ("Windows", "-setup.exe"),
    ("macOS", ".zip"),
    ("Linux", ".deb"),
    ("Linux", ".rpm"),
]


def describe(file, version):
    if file.is_symlink() or not file.is_file() or file.stat().st_size == 0:
        raise ValueError(f"Missing or invalid release asset: {file.name}")
    return {
        "filename": file.name,
        "url": f"https://github.com/{REPOSITORY}/releases/download/v{version}/{file.name}",
        "bytes": file.stat().st_size,
        "sha256": hashlib.sha256(file.read_bytes()).hexdigest(),
    }


def generate(folder):
    version = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]
    packages = []
    for system, suffix in PLATFORMS:
        for arch in ("x64", "arm64"):
            path = folder / f"System-I2-{version}-{system}-{arch}{suffix}"
            packages.append({
                "os": system.lower(), "arch": arch, "format": path.suffix[1:],
                **describe(path, version),
            })
    catalog = {
        "schemaVersion": 1,
        "repository": REPOSITORY,
        "version": version,
        "packages": packages,
    }
    source = describe(folder / f"System-I2-{version}-source.zip", version)
    manifest = folder / "agent-install.json"
    manifest.write_bytes((json.dumps(catalog, indent=2) + "\n").encode())
    assets = [*packages, source, describe(manifest, version)]
    checksums = "".join(f"{a['sha256']}  {a['filename']}\n" for a in assets)
    (folder / "SHA256SUMS").write_bytes(checksums.encode("ascii"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="directory with the eight native packages and source ZIP")
    generate(parser.parse_args().folder)
