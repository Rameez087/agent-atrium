"""Bundle license texts for the crates in the Windows runtime dependency tree."""
import argparse
import json
import re
import shutil
import subprocess
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target")
    parser.add_argument("output", type=Path)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--config", action="append", default=[])
    args = parser.parse_args()

    cargo = ["cargo"]
    for config in args.config:
        cargo.extend(("--config", config))
    flags = ["--locked"]
    if args.offline:
        flags.append("--offline")
    targets = ["--target", args.target, "--edges", "normal", "--prefix", "none", "--format", "{p}"]
    tree = subprocess.check_output([*cargo, "tree", *flags, *targets], text=True)
    packages = set(re.findall(r"^([^ ]+) v(\S+)", tree, re.M))
    metadata = json.loads(subprocess.check_output([
        *cargo, "metadata", *flags, "--filter-platform", args.target, "--format-version", "1",
    ]))
    args.output.mkdir(parents=True, exist_ok=True)
    licenses = []
    for package in sorted(metadata["packages"], key=lambda package: (package["name"], package["version"])):
        name, version = package["name"], package["version"]
        if (name, version) not in packages or name == "agent-commons":
            continue
        source = Path(package["manifest_path"]).parent
        folder = args.output / f"{name}-{version}"
        files = [file for file in source.iterdir() if file.is_file() and file.name.lower().startswith(
            ("license", "licence", "copying", "unlicense", "notice")
        )]
        if not files:
            files = [file for file in source.iterdir() if file.is_file() and file.name.lower().startswith("readme")]
        if files:
            folder.mkdir(exist_ok=True)
            for file in files:
                shutil.copyfile(file, folder / file.name)
        licenses.append(f"{name} {version} - {package['license'] or 'See crate source'}")
    (args.output / "Dependencies.txt").write_text("\n".join(licenses) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
