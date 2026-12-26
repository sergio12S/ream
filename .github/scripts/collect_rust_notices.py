#!/usr/bin/env python3
"""Collect the standard library notices shipped by the exact Rust toolchain."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess


def rustc(toolchain, *args):
    return subprocess.check_output(
        ["rustup", "run", toolchain, "rustc", *args], text=True, encoding="utf-8"
    ).strip()


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def regular(path):
    if not path.is_file() or path.is_symlink() or path.stat().st_size == 0:
        raise SystemExit(f"Missing, empty, or non-regular notice: {path}")


def collect(toolchain, target, out):
    version, _, host = toolchain.partition("-")
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or not host:
        raise SystemExit("An exact version-host toolchain is required")
    details = dict(line.split(": ", 1) for line in rustc(toolchain, "-Vv").splitlines() if ": " in line)
    if details.get("host") != host or details.get("release") != version:
        raise SystemExit("Toolchain/version mismatch")
    sysroot = Path(rustc(toolchain, "--print", "sysroot"))
    if not (sysroot / "lib/rustlib" / target / "lib").is_dir():
        raise SystemExit(f"Missing target std: {target}")
    component = sysroot / "lib/rustlib" / f"manifest-rustc-{host}"
    regular(component)
    prefix = "share/doc/rust/"
    entries = []
    for line in component.read_text(encoding="utf-8").splitlines():
        if line == f"file:{prefix}COPYRIGHT-library.html":
            entries.append("COPYRIGHT-library.html")
        elif line.startswith(f"file:{prefix}licenses/"):
            name = line[len(f"file:{prefix}"):]
            if not re.fullmatch(r"licenses/[A-Za-z0-9._+-]+\.txt", name):
                raise SystemExit(f"Unexpected license path in rustc manifest: {name}")
            entries.append(name)
    mandatory = {"COPYRIGHT-library.html", "licenses/MIT.txt", "licenses/Apache-2.0.txt"}
    if not mandatory.issubset(entries) or len(entries) != len(set(entries)):
        raise SystemExit("Required standard library notice inventory unavailable or duplicate")
    if out.exists():
        raise SystemExit(f"Notice destination already exists: {out}")
    out.mkdir(parents=True)
    files = {}
    for name in sorted(entries):
        source = sysroot / prefix / name
        regular(source)
        dest = out / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, dest)
        files[name] = sha(source)
        if sha(dest) != files[name]:
            raise SystemExit(f"Copied notice mismatch: {name}")
    metadata = {
        "scope": "Rust standard library notices from the installed rustc component; not an inventory of target OS/CRT/musl or other linked runtime code",
        "toolchain": toolchain,
        "target": target,
        "rustc": details,
        "component_manifest_sha256": sha(component),
        "sha256": files,
    }
    (out / "manifest.json").write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"Collected {len(files)} Rust notices for {target}")


def verify(source, unpacked):
    manifest = source / "manifest.json"
    regular(manifest)
    regular(unpacked / "manifest.json")
    if sha(manifest) != sha(unpacked / "manifest.json"):
        raise SystemExit("Unpacked notice manifest differs")
    expected = json.loads(manifest.read_text(encoding="utf-8"))["sha256"]
    if not expected:
        raise SystemExit("Empty notice inventory")
    for directory in [source, unpacked]:
        actual = {p.relative_to(directory).as_posix() for p in directory.rglob("*") if p.is_file()}
        if actual != set(expected) | {"manifest.json"}:
            raise SystemExit(f"Unexpected or missing notices in {directory}")
        for name, digest in expected.items():
            path = directory / PurePosixPath(name)
            regular(path)
            if sha(path) != digest:
                raise SystemExit(f"Notice hash mismatch: {path}")
    print(f"Verified all {len(expected)} original notice hashes")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    modes = cli.add_subparsers(dest="mode", required=True)
    c = modes.add_parser("collect")
    c.add_argument("toolchain")
    c.add_argument("target")
    c.add_argument("out", type=Path)
    v = modes.add_parser("verify")
    v.add_argument("source", type=Path)
    v.add_argument("unpacked", type=Path)
    args = cli.parse_args()
    if args.mode == "collect":
        collect(args.toolchain, args.target, args.out)
    else:
        verify(args.source, args.unpacked)
