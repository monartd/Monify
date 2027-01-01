"""Cross-build a standalone per-user installer using the x64 GNU Rust target."""
from pathlib import Path
import os, shutil, subprocess, tempfile
root = Path(__file__).resolve().parents[1]
os.chdir(root)
target = "x86_64-pc-windows-gnu"
dist = root / "build" / "windows"
dist.mkdir(exist_ok=True, parents=True)
output = Path(os.environ.get("CARGO_TARGET_DIR","target")) / target / "release" / "monify-studio.exe"
env = dict(os.environ)
env.pop("MONIFY_PAYLOAD",None)
def build():
    subprocess.run(["cargo","build","--release","--locked","--target",target,"-p","monify-studio"],env=env,check=True)
    if output.read_bytes()[:2]!=b'MZ':
        raise ValueError("Invalid Windows image")
with tempfile.TemporaryDirectory() as stage:
    build()
    payload = Path(stage).resolve() / "Monify.exe"
    shutil.copyfile(output,payload)
    env['MONIFY_PAYLOAD'] = str(payload)
    build()
    if payload.read_bytes() not in output.read_bytes():
        raise ValueError("Installer payload missing")
    shutil.copyfile(output, dist / "Monify-Setup-x64.exe")
    shutil.copyfile(payload,dist / "Monify.exe")
print(dist)
