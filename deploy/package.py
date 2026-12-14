"""Assemble the native pilot package with third-party notices."""
import json
import platform
import shutil
import subprocess
import tarfile
import tempfile
from pathlib import Path

windows = platform.system() == "Windows"
name = "openlastro-0.1.0-" + ("windows-x86_64" if windows else "linux-x86_64")
root = Path(tempfile.mkdtemp(dir="target")) / name
root.mkdir(exist_ok=False)
for tool in ["openlastro-server", "openlastro-cli"]:
    shutil.copy2(Path("target/release") / (tool + (".exe" if windows else "")), root)
for doc in ["LICENSE", "docs/VPS.md", "docs/openapi.json", "crates/postgres/runtime.sql"]:
    shutil.copy2(doc, root)
if not windows:
    for file in ["openlastro.service", "install.sh", "backup.sh"]:
        shutil.copy2(Path("deploy/debian") / file, root)

host = next(line.split()[1] for line in subprocess.check_output(
    ["rustc", "-vV"], text=True).splitlines() if line.startswith("host:"))
assert host.startswith("x86_64-")
metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", host]))
notices = root / "notices"
notices.mkdir()
for package in metadata["packages"]:
    if not package["source"]:
        continue
    folder = notices / (package["name"] + "-" + package["version"])
    folder.mkdir()
    source = Path(package["manifest_path"]).parent
    (folder / "package.txt").write_text(
        f"{package['name']} {package['version']}\n{package['license']}\n{package['repository']}\n",
        encoding="utf-8")
    for pattern in ["LICENSE*", "COPYING*", "NOTICE*", "COPYRIGHT*"]:
        for file in source.glob(pattern):
            if file.is_file():
                shutil.copyfile(file, folder / file.name)
    if len(list(folder.iterdir())) == 1:
        raise RuntimeError(f"Missing license text for {folder.name}")

Path("target/dist").mkdir(exist_ok=True)
if windows:
    shutil.make_archive("target/dist/" + name, "zip", root.parent, root.name)
else:
    with tarfile.open("target/dist/" + name + ".tar.gz", "w:gz") as archive:
        archive.add(root, arcname=name)
