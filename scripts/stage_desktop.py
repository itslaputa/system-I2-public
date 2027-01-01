"""Validate the native build and only stage selected release packages."""
import io
import json
import shutil
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path


def main():
    system, arch, target = sys.argv[1:]
    expected = {"x64": "x86_64", "arm64": "aarch64"}[arch]
    if target.split("-")[0] != expected:
        raise SystemExit(f"Wrong native toolchain for {arch}: {target}")
    version = json.loads(Path("package.json").read_text(encoding="utf-8"))["version"]
    root = Path("src-tauri/target") / target / "release" / "bundle"
    output = Path("packages")
    output.mkdir()
    prefix = f"System-I2-{version}-{system}-{arch}"
    if system == "macOS":
        (app,) = root.glob("macos/*.app")
        (executable,) = (app / "Contents/MacOS").iterdir()
        if executable.name != "system-i2":
            raise SystemExit("Unexpected executable")
        subprocess.run(["lipo", executable, "-verify_arch", "arm64" if arch == "arm64" else "x86_64"], check=True)
        subprocess.run(["codesign", "--force", "--sign", "-", "--timestamp=none", app], check=True)
        subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
        with zipfile.ZipFile(output / f"{prefix}.zip", "w", zipfile.ZIP_DEFLATED) as archive:
            for path in sorted(app.rglob("*")):
                if path.is_file():
                    archive.write(path, path.relative_to(app.parent))
            archive.write("LICENSE", "LICENSE.txt")
    elif system == "Windows":
        (installer,) = root.glob("nsis/*.exe")
        shutil.copyfile(installer, output / f"{prefix}-setup.exe")
    elif system == "Linux":
        for ext in ("deb", "rpm"):
            (package,) = root.glob(f"{ext}/*.{ext}")
            if ext == "deb":
                data = subprocess.check_output(["dpkg-deb", "--fsys-tarfile", package])
                with tarfile.open(fileobj=io.BytesIO(data)) as archive:
                    names = archive.getnames()
            else:
                names = subprocess.check_output(["rpm", "-qlp", package], text=True).splitlines()
            # DEB can store usr/bin, ./usr/bin or /usr/bin. RPM lists absolute paths.
            paths = [Path("/") / name for name in names]
            binaries = [path.name for path in paths if path.parent == Path("/usr/bin")]
            print(f"{ext}: {len(paths)} entries, binaries: {binaries}")
            if binaries != ["system-i2"]:
                raise SystemExit(f"Unexpected package contents: {binaries}")
            shutil.copyfile(package, output / f"{prefix}.{ext}")
    else:
        raise SystemExit("Unknown platform")


if __name__ == "__main__":
    main()
