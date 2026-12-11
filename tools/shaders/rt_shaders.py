#!/usr/bin/env python3
"""Build and pin the native ray-tracing compute shaders of crates/sv-rt.

The crate embeds committed SPIR-V (`include_bytes!`), so a normal build needs no shader
compiler. This tool is the build step for those binaries, and `manifest.tsv` next to them pins
each binary to the source it was compiled from:

    shader <TAB> target-env <TAB> fnv1a64(source, CR stripped) <TAB> fnv1a64(SPIR-V)

`crates/sv-rt/build.rs` checks the manifest on every build (no compiler needed) and warns when
a source or a binary no longer matches, which is how a stale binary is noticed.

Usage (GPU-free; needs glslangValidator from the Vulkan SDK only for compiling):

    python tools/shaders/rt_shaders.py --check            # verify sources and binaries
    python tools/shaders/rt_shaders.py                    # compile stale or new shaders, update manifest
    python tools/shaders/rt_shaders.py rt_debug_rays.comp # compile the named shaders
    python tools/shaders/rt_shaders.py --adopt NAME...    # pin the committed binary without compiling

Compiler lookup: $GLSLANG_VALIDATOR, $VULKAN_SDK/Bin, PATH. New shaders are compiled for
`vulkan1.2` unless `--target-env` says otherwise; a shader already in the manifest keeps its
target. When `spirv-val` sits next to the compiler the result is validated too.
"""
from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SHADER_DIR = REPO / "crates" / "sv-rt" / "shaders" / "rt"
MANIFEST = SHADER_DIR / "manifest.tsv"
HEADER = "# shader\ttarget-env\tsource fnv1a64 (CR stripped)\tspirv fnv1a64 -- written by tools/shaders/rt_shaders.py\n"
DEFAULT_TARGET = "vulkan1.2"


def fnv1a64(data: bytes) -> str:
    value = 0xCBF29CE484222325
    for byte in data:
        value = ((value ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{value:016x}"


def source_hash(path: Path) -> str:
    return fnv1a64(path.read_bytes().replace(b"\r", b""))


def load_manifest() -> dict[str, tuple[str, str, str]]:
    rows: dict[str, tuple[str, str, str]] = {}
    if not MANIFEST.is_file():
        return rows
    for line in MANIFEST.read_text(encoding="ascii").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        name, target, source, spirv = line.split("\t")
        rows[name] = (target, source, spirv)
    return rows


def save_manifest(rows: dict[str, tuple[str, str, str]]) -> None:
    body = "".join(f"{name}\t{target}\t{source}\t{spirv}\n" for name, (target, source, spirv) in sorted(rows.items()))
    MANIFEST.write_bytes((HEADER + body).encode("ascii"))


def problems(rows: dict[str, tuple[str, str, str]]) -> list[str]:
    found = []
    sources = sorted(path.name for path in SHADER_DIR.glob("*.comp"))
    for name in sources:
        if name not in rows:
            found.append(f"{name}: not in manifest.tsv")
    for name, (_, source, spirv) in sorted(rows.items()):
        src = SHADER_DIR / name
        binary = src.with_suffix(".spv")
        if not src.is_file():
            found.append(f"{name}: source is missing")
        elif source_hash(src) != source:
            found.append(f"{name}: source changed since its SPIR-V was built")
        if not binary.is_file():
            found.append(f"{binary.name}: binary is missing")
        elif fnv1a64(binary.read_bytes()) != spirv:
            found.append(f"{binary.name}: binary is not the one the manifest pins")
    return found


def find_compiler() -> Path | None:
    candidates = []
    if os.environ.get("GLSLANG_VALIDATOR"):
        candidates.append(Path(os.environ["GLSLANG_VALIDATOR"]))
    if os.environ.get("VULKAN_SDK"):
        candidates.append(Path(os.environ["VULKAN_SDK"]) / "Bin" / "glslangValidator.exe")
        candidates.append(Path(os.environ["VULKAN_SDK"]) / "bin" / "glslangValidator")
    on_path = shutil.which("glslangValidator")
    if on_path:
        candidates.append(Path(on_path))
    return next((path for path in candidates if path.is_file()), None)


def compile_shader(compiler: Path, name: str, target: str) -> bytes:
    src = SHADER_DIR / name
    with tempfile.TemporaryDirectory() as scratch:
        out = Path(scratch) / "shader.spv"
        subprocess.run([str(compiler), "-V", "--target-env", target, "-o", str(out), str(src)], check=True, stdout=subprocess.DEVNULL)
        validator = compiler.with_name("spirv-val" + compiler.suffix)
        if validator.is_file():
            subprocess.run([str(validator), "--target-env", target, str(out)], check=True)
        return out.read_bytes()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("shaders", nargs="*", help="shader file names to compile (default: stale or new ones)")
    parser.add_argument("--check", action="store_true", help="verify the manifest; compile nothing")
    parser.add_argument("--adopt", action="store_true", help="pin the committed binaries of the named shaders without compiling")
    parser.add_argument("--target-env", default=None, help=f"glslang target for the named shaders (default: manifest value, else {DEFAULT_TARGET})")
    args = parser.parse_args()
    rows = load_manifest()

    if args.check:
        found = problems(rows)
        for line in found:
            print(f"rt_shaders: {line}")
        print(f"rt_shaders: {len(rows)} pinned shader(s), {len(found)} problem(s)")
        return 1 if found else 0

    for name in args.shaders:
        if not (SHADER_DIR / name).is_file():
            parser.error(f"{name} is not a file in {SHADER_DIR}")

    if args.adopt:
        if not args.shaders:
            parser.error("--adopt needs shader names")
        for name in args.shaders:
            binary = (SHADER_DIR / name).with_suffix(".spv")
            target = args.target_env or rows.get(name, (DEFAULT_TARGET,))[0]
            rows[name] = (target, source_hash(SHADER_DIR / name), fnv1a64(binary.read_bytes()))
            print(f"rt_shaders: adopted {name} ({target})")
        save_manifest(rows)
        return 0

    wanted = args.shaders
    if not wanted:
        wanted = [
            path.name
            for path in sorted(SHADER_DIR.glob("*.comp"))
            if path.name not in rows or rows[path.name][1] != source_hash(path) or not path.with_suffix(".spv").is_file()
        ]
    if not wanted:
        print("rt_shaders: every binary matches its source; nothing to compile")
        return 0
    compiler = find_compiler()
    if compiler is None:
        print("rt_shaders: glslangValidator not found (set GLSLANG_VALIDATOR or VULKAN_SDK)", file=sys.stderr)
        return 2
    for name in wanted:
        target = args.target_env or rows.get(name, (DEFAULT_TARGET,))[0]
        binary = compile_shader(compiler, name, target)
        (SHADER_DIR / name).with_suffix(".spv").write_bytes(binary)
        rows[name] = (target, source_hash(SHADER_DIR / name), fnv1a64(binary))
        print(f"rt_shaders: compiled {name} for {target} ({len(binary)} bytes)")
    save_manifest(rows)
    return 0


if __name__ == "__main__":
    sys.exit(main())
