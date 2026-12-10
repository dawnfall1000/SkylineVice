"""Run isolated verification commands and retain exact exit/time/log evidence.

Uses only stdlib; no title boots or automatic ignored/device-test execution.
"""
from __future__ import annotations
import argparse
import datetime as dt
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/build-verification"
RESULTS: list[dict] = []


def run(name: str, command: list[str], env: dict[str, str], timeout: int = 7200,
        cwd: Path = ROOT) -> dict:
    OUT.mkdir(parents=True, exist_ok=True)
    started = dt.datetime.now(dt.timezone.utc).isoformat()
    begin = time.monotonic()
    source_commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    source_status = subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=no"], cwd=ROOT, text=True)
    log = OUT / (name + ".log")
    with log.open("wb") as stream:
        proc = subprocess.Popen(command, cwd=cwd, env=env, stdout=stream, stderr=subprocess.STDOUT)
        try:
            code = proc.wait(timeout=timeout)
            status = "PASS" if code == 0 else "FAIL"
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(proc.pid), "/T", "/F"], capture_output=True)
            proc.wait()
            code, status = proc.returncode, "TIMEOUT"
    record = dict(name=name, command=command, cwd=str(cwd), started_utc=started,
                  elapsed_seconds=round(time.monotonic()-begin, 3), exit_code=code,
                  status=status, log=str(log), source_commit=source_commit,
                  tracked_source_status_at_start=source_status,
                  environment={k: env[k] for k in sorted(env) if k.startswith(
                      ("CARGO_", "CMAKE_", "SKYLINEVICE_", "SV_", "SDL_")) or k in {
                      "GLSLANG_VALIDATOR", "VULKAN_SDK", "TMP", "TEMP", "TMPDIR", "QT_QPA_PLATFORM"}})
    (OUT / (name + ".json")).write_text(json.dumps(record, indent=2)+"\n")
    RESULTS.append(record)
    print(json.dumps(record), flush=True)
    return record


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("lane", choices=["rust", "kyty", "site"])
    parser.add_argument("--local-inputs", action="store_true", help="Preserve explicitly supplied SKYLINEVICE fixture paths")
    parser.add_argument("--all-features", action="store_true")
    args = parser.parse_args()
    env = os.environ.copy()
    for key in list(env):
        if key.startswith(("PYTHON", "SKYLINEVICE_", "SV_", "SDL_")):
            env.pop(key)
    if args.local_inputs:
        env.update({k: v for k, v in os.environ.items() if k.startswith("SKYLINEVICE_")})
    if env.get("TMPDIR"):
        env["TMP"] = env["TEMP"] = env["TMPDIR"]
    # cmake-rs passes Cargo NUM_JOBS as an explicit --parallel value.
    # CMAKE_BUILD_PARALLEL_LEVEL alone does not serialize the SDL dependency.
    env.update(CARGO_TARGET_DIR=str(OUT / "cargo"), CARGO_BUILD_JOBS="1", CMAKE_BUILD_PARALLEL_LEVEL="1")
    features = ["--all-features"] if args.all_features else []
    if args.lane == "rust":
        for profile in ([], ["--release"]):
            tag = "release" if profile else "debug"
            run("rust-build-"+tag, ["cargo", "build", "--locked", "--workspace", "--all-targets", *features, *profile], env)
        # Default full suite: binaries, integration tests and doc tests, not lib-only.
        for profile in ([], ["--release"]):
            tag = "release" if profile else "debug"
            run("rust-tests-default-"+tag, ["cargo", "test", "--locked", "--workspace", "--no-fail-fast", *features, *profile,
                                          "--", "--test-threads=1"], env, timeout=1800)
    elif args.lane == "kyty":
        previous = ROOT.parent / "t_03397fcb"
        qt = previous / "target/audio-qa/qt/6.10.3/msvc2022_64"
        glslang = "D:/SkylineVice/target/kyty/tools/glslang/bin/glslang.exe"
        for tag in ("Release", "Debug"):
            result = run("kyty-build-"+tag.lower(), ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                 "tools/kyty/audio-qa-build.ps1", "-Config", tag, "-Jobs", "3", "-SubmoduleCache",
                 str(previous / "third_party/KytyPS5"), "-Glslang", glslang, "-Launcher", "-QtPrefix", str(qt)], env)
            build = ROOT / ("target/audio-qa/kyty-"+tag)
            run("ctest-inventory-"+tag.lower(), ["ctest", "--test-dir", str(build), "--show-only=json-v1"], env, timeout=60)
            if result["status"] == "PASS":
                run("ctest-"+tag.lower(), ["ctest", "--test-dir", str(build), "--output-on-failure",
                    "--timeout", "180", "-j", "1", "--output-junit", str(OUT / ("ctest-"+tag.lower()+".xml"))], env, timeout=1800)
    else:
        site = ROOT / "community-site"
        for name, command in [("site-install", ["npm.cmd", "ci", "--ignore-scripts"]),
                              ("site-check", ["npm.cmd", "run", "check"]), ("site-build", ["npm.cmd", "run", "build"])]:
            run(name, command, env, timeout=600, cwd=site)


if __name__ == "__main__":
    main()
    sys.exit(0 if all(r["status"] == "PASS" for r in RESULTS) else 1)
