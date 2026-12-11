#!/usr/bin/env python3
"""Compile, or serially exercise, the native BVH4/reconstruction seam.

Workers use --compile-only. The integration/QA owner runs the default CPU suite
and --gpu. GPU data are authored format-compatible PSR references, NOT a real
pack/gameplay witness. No title is launched. Reports never turn compilation or a
zero-test Cargo result into a test pass.
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--compile-only", action="store_true")
    modes.add_argument("--gpu", action="store_true")
    modes.add_argument("--manifest-only", action="store_true")
    parser.add_argument("--vulkan-sdk", type=Path)
    parser.add_argument("--output", type=Path, default=ROOT / "target/native-rt-baked")
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env.setdefault("CARGO_TARGET_DIR", str(ROOT / "target"))
    report: dict = {
        "scope": "authored BVH4 reference/reconstruction fixture; not title geometry or topology",
        "compile_only": args.compile_only,
        "gpu_attempted": False,
        "gpu_executed": False,
        "gpu_passed": False,
        "cpu_tests_passed": False,
        "source_id_gpu_remap_readback": False,
        "commands": [],
    }

    def run(name: str, command: list[str]) -> str:
        start = time.monotonic()
        result = subprocess.run(command, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
        (output / f"{name}.log").write_text(result.stdout, encoding="utf-8")
        report["commands"].append({"name": name, "argv": command, "exit_code": result.returncode,
                                   "seconds": round(time.monotonic() - start, 3)})
        print(f"{name}: exit {result.returncode} ({output / (name + '.log')})")
        if result.returncode:
            raise RuntimeError(f"{name} failed; inspect its complete log")
        return result.stdout

    def check_tests(text: str, count: int) -> None:
        found = re.findall(r"test result: ok\. (\d+) passed; 0 failed;", text)
        if found != [str(count)]:
            raise RuntimeError(f"expected exactly one test result with {count} passes; found {found}")

    try:
        report["source_revision"] = run("revision", ["git", "rev-parse", "HEAD"]).strip()
        report["dirty_tree"] = bool(run("status", ["git", "status", "--porcelain"]).strip())
        shader_dir = ROOT / "crates/sv-rt/shaders/rt"
        def fnv(data: bytes) -> str:
            value = 0xcbf29ce484222325
            for byte in data:
                value = ((value ^ byte) * 0x100000001b3) & ((1 << 64) - 1)
            return f"{value:016x}"
        pinned = set()
        for row in (shader_dir / "manifest.tsv").read_text().splitlines():
            if not row.strip() or row.startswith("#"):
                continue
            name, target, source_hash, binary_hash = row.split("\t")
            source = shader_dir / name
            if fnv(source.read_bytes().replace(b"\r", b"")) != source_hash or fnv(source.with_suffix(".spv").read_bytes()) != binary_hash:
                raise RuntimeError(f"shader manifest mismatch: {name}")
            pinned.add(name)
        if pinned != {path.name for path in shader_dir.glob("*.comp")}:
            raise RuntimeError("shader manifest does not cover every compiled source")
        report["shader_manifest_passed"] = True
        if args.manifest_only:
            report["status"] = "manifest-verified"
            return 0
        if args.compile_only:
            run("compile_rt_tests", ["cargo", "check", "-p", "sv-rt", "--tests"])
            run("compile_host_tests", ["cargo", "check", "-p", "skylinevice-arena-host", "--tests"])
        else:
            suites = [
                ("startup_rt_baked::tests", 8), ("native_rt_scene::tests", 3),
                ("startup_rt_source_remap::tests", 4), ("startup_rt_scene::tests", 6),
                ("startup_rt_scene_collect::tests", 7), ("startup_rt_scene_publish::tests", 2),
            ]
            for index, (suite, expected) in enumerate(suites):
                text = run(f"cpu_{index}", ["cargo", "test", "-p", "sv-rt", "--lib", suite, "--",
                    "--nocapture", "--test-threads=1"])
                check_tests(text, expected)
            host = run("cpu_host", ["cargo", "test", "-p", "skylinevice-arena-host", "--test",
                "native_rt_scene_seam", "--", "--nocapture", "--test-threads=1"])
            check_tests(host, 1)
            report["cpu_tests_passed"] = True
            if args.gpu:
                sdk = args.vulkan_sdk or (Path(env["VULKAN_SDK"]) if "VULKAN_SDK" in env else None)
                if sdk:
                    bindir = sdk / "Bin"
                    env["VK_ADD_LAYER_PATH"] = str(bindir) + (os.pathsep + env["VK_ADD_LAYER_PATH"] if env.get("VK_ADD_LAYER_PATH") else "")
                    validator = str(bindir / "spirv-val.exe")
                else:
                    validator = shutil.which("spirv-val") or shutil.which("spirv-val.exe")
                if not validator or not Path(validator).is_file():
                    raise RuntimeError("GPU acceptance requires spirv-val; pass --vulkan-sdk or set VULKAN_SDK")
                for shader in ["bvh8_rayquery", "rt_debug_rays", "rt_source_remap"]:
                    run("validate_" + shader, [validator, "--target-env", "vulkan1.2",
                        str(ROOT / f"crates/sv-rt/shaders/rt/{shader}.spv")])
                env["SKYLINEVICE_RT_FIXTURE_VALIDATION"] = "sync"
                env.pop("SKYLINEVICE_RT_FIXTURE_NEGATIVE", None)
                report["gpu_attempted"] = True
                gpu = run("gpu", ["cargo", "test", "-p", "sv-rt", "--lib",
                    "startup_rt_lifecycle_fixture::rtx_baked_reconstruction", "--", "--ignored", "--exact",
                    "--nocapture", "--test-threads=1"])
                check_tests(gpu, 1)
                if "baked oracle: checked" not in gpu or "rtx_baked_reconstruction: ok, validation errors: 0" not in gpu:
                    raise RuntimeError("GPU output lacks oracle/teardown-validation completion")
                report["gpu_executed"] = True
                if "GPU source-ID remap assertions completed" not in gpu or "multi-geometry oracle: hits per source geometry" not in gpu:
                    raise RuntimeError("GPU source-ID remap oracle did not complete")
                report["gpu_passed"] = True
                report["source_id_gpu_remap_readback"] = True
        report["status"] = "compiled" if args.compile_only else "passed"
        return 0
    except (OSError, RuntimeError) as error:
        report["status"] = "failed"
        report["error"] = str(error)
        print(str(error), file=sys.stderr)
        return 1
    finally:
        (output / "receipt.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    raise SystemExit(main())
