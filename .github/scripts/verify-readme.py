"""Check the README that cargo publish --dry-run packaged for crates.io."""

import re
import sys
import tarfile
import tomllib
from pathlib import Path

package = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]
name, version = package["name"], package["version"]
if sys.argv[1] != f"v{version}":
    sys.exit("Release tag and Cargo.toml version differ")

stem = f"{name}-{version}"
with tarfile.open(f"target/package/{stem}.crate", "r:gz") as archive:
    readme = archive.extractfile(f"{stem}/README.md").read().decode("utf-8")

versions = []
for block in re.findall(r"^```toml\n(.*?)^```", readme, re.MULTILINE | re.DOTALL):
    dependency = tomllib.loads(block).get("dependencies", {}).get(name)
    if dependency is not None:
        versions.append(dependency["version"] if isinstance(dependency, dict) else dependency)

if len(versions) < 2 or any(value != version for value in versions):
    sys.exit(f"Expected {name} {version} in both README examples, found {versions}")
print(f"Verified {len(versions)} packaged README examples for {name} {version}")
