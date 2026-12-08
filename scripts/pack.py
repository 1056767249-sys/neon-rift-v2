import hashlib
import json
import os
import shutil
import sys
import zipfile
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:
    import tomli as tomllib

app = Path(sys.argv[1])
target = sys.argv[2]
spec = tomllib.loads(Path("gizlet.toml").read_text(encoding="utf-8"))

matches = [p for p in spec["packages"] if p["target"] == target]
if not matches:
    sys.exit(f"Built for {target}, but gizlet.toml declares no such package")
package = matches[0]

manifest = {"schema": 1}
for key in ("id", "name", "names", "version", "description", "descriptions", "runtime", "color"):
    if key in spec:
        manifest[key] = spec[key]
for key in ("target", "tier", "entry"):
    manifest[key] = package[key]
manifest["icon"] = "icon.png"
shutil.copyfile(spec["icon"], app / manifest["icon"])

manifest_path = app / "manifest.json"
manifest_path.write_text(
    json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
    encoding="utf-8",
    newline="\n",
)

output = app.parent / "{id}-{version}-{target}-{tier}.gzl".format(**manifest)
checksum_path = app / "CHECKSUMS"
paths = sorted(path for path in app.rglob("*") if path.is_file() and path != checksum_path)
checksums = []
for path in paths:
    with path.open("rb") as source:
        digest = hashlib.file_digest(source, "sha256").hexdigest()
    # 两个空格：串口格式是 sha256sum 的 `hash␠␠path`。安装器按第一处连续
    # 两个空格切分，只写一个会被判成 bad CHECKSUMS line，包整份作废。
    checksums.append(f"{digest}  {path.relative_to(app).as_posix()}\n")
checksum_path.write_text("".join(checksums), encoding="utf-8", newline="\n")

with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED, allowZip64=False) as archive:
    for path in [*paths, checksum_path]:
        archive.write(path, path.relative_to(app).as_posix())

print(output)
