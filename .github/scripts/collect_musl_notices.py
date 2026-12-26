#!/usr/bin/env python3
"""Collect installed Debian-family musl build-toolchain package notices.

This records the compiler environment, not proof that these exact package
objects were statically linked. The Rust target may supply its own libc.a.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess


PACKAGES = ("musl", "musl-dev", "musl-tools")


def command(*args):
    return subprocess.check_output(args, text=True, encoding="utf-8").strip()


def sha(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def package_record(pkg, doc_root, out):
    status, name, version, arch = command(
        "dpkg-query", "-W", "-f=${db:Status-Abbrev}\t${Package}\t${Version}\t${Architecture}", pkg
    ).split("\t")
    if not status.startswith("ii") or name != pkg or not version or not arch:
        raise SystemExit(f"Required installed package missing: {pkg}")
    files = set(command("dpkg-query", "-L", pkg).splitlines())
    doc = doc_root / pkg
    notice = doc / "copyright"
    if str(notice) not in files and str(doc) not in files:
        raise SystemExit(f"Package documentation path not listed by dpkg: {pkg}")
    root = doc_root.resolve(strict=True)
    real = notice.resolve(strict=True)
    if not real.is_relative_to(root) or not real.is_file() or real.stat().st_size == 0:
        raise SystemExit(f"Missing, empty or escaping package copyright: {notice}")
    dest = out / f"{pkg}.copyright"
    shutil.copyfile(real, dest)
    digest = sha(real)
    if sha(dest) != digest:
        raise SystemExit(f"Copyright copy differs: {pkg}")
    return {"name": name, "version": version, "architecture": arch,
            "path": str(notice), "resolved_path": str(real), "file": dest.name,
            "sha256": digest}


def collect(toolchain, target, out):
    if target != "x86_64-unknown-linux-musl":
        raise SystemExit(f"Unsupported collection target: {target}")
    version, _, host = toolchain.partition("-")
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or host != "x86_64-unknown-linux-gnu":
        raise SystemExit("Expected pinned Linux x64 GNU host toolchain")
    compiler = dict(line.split(": ", 1) for line in command(
        "rustup", "run", toolchain, "rustc", "-Vv"
    ).splitlines() if ": " in line)
    if compiler.get("host") != host or compiler.get("release") != version:
        raise SystemExit("Pinned Rust compiler mismatch")
    sysroot = Path(command("rustup", "run", toolchain, "rustc", "--print", "sysroot"))
    targetlib = sysroot / "lib/rustlib" / target / "lib"
    if not targetlib.is_dir():
        raise SystemExit("Missing Rust target std")
    archive = targetlib / "self-contained/libc.a"
    rust_libc = {"present": False, "relative_path": "lib/rustlib/" + target + "/lib/self-contained/libc.a"}
    if archive.exists():
        if not archive.is_file() or archive.stat().st_size == 0:
            raise SystemExit("Invalid Rust self-contained libc.a")
        rust_libc.update(present=True, sha256=sha(archive), bytes=archive.stat().st_size)
    if out.exists():
        raise SystemExit(f"Notice destination already exists: {out}")
    out.mkdir(parents=True)
    packages = [package_record(pkg, Path("/usr/share/doc"), out) for pkg in PACKAGES]
    metadata = {
        "scope": "Installed musl build-toolchain package copyright notices; no claim these exact package objects were linked. Rust target may provide another libc.a; its observed hash records identity only, not licensing or link provenance.",
        "toolchain": toolchain, "target": target, "rustc": compiler,
        "packages": packages, "rust_self_contained_libc": rust_libc,
    }
    (out / "manifest.json").write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("Collected musl package copyright notices:", ", ".join(f"{p['name']}={p['version']}" for p in packages))


def verify(source, extracted):
    manifest = source / "manifest.json"
    if not manifest.is_file() or not (extracted / "manifest.json").is_file():
        raise SystemExit("Missing musl notice manifest")
    if sha(manifest) != sha(extracted / "manifest.json"):
        raise SystemExit("Unpacked musl notice manifest differs")
    entries = json.loads(manifest.read_text(encoding="utf-8"))["packages"]
    if [entry["name"] for entry in entries] != list(PACKAGES):
        raise SystemExit("Unexpected musl package notice inventory")
    for directory in (source, extracted):
        expected = {f"{p}.copyright" for p in PACKAGES} | {"manifest.json"}
        if {p.name for p in directory.iterdir()} != expected:
            raise SystemExit(f"Missing or extra musl notices in {directory}")
        for entry in entries:
            path = directory / f"{entry['name']}.copyright"
            if path.is_symlink() or not path.is_file() or sha(path) != entry["sha256"]:
                raise SystemExit(f"Musl copyright hash mismatch: {path}")
    print("Verified all three musl package copyright hashes")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    modes = cli.add_subparsers(dest="mode", required=True)
    c = modes.add_parser("collect")
    c.add_argument("toolchain")
    c.add_argument("target")
    c.add_argument("out", type=Path)
    v = modes.add_parser("verify")
    v.add_argument("source", type=Path)
    v.add_argument("extracted", type=Path)
    args = cli.parse_args()
    if args.mode == "collect":
        collect(args.toolchain, args.target, args.out)
    else:
        verify(args.source, args.extracted)
