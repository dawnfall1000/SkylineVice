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
import time

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/build-verification"


def run(name: str, command: list[str], env: dict[str, str], timeout: int = 7200,
        cwd: Path = ROOT) -> dict:
    OUT.mkdir(parents=True, exist_ok=True)
    started = dt.datetime.now(dt.timezone.utc).isoformat()
    begin = time.monotonic()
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
                  status=status, log=str(log), source_commit=subprocess.check_output(
                      ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                  environment={k: env[k] for k in sorted(env) if k.startswith(
                      ("CARGO_", "CMAKE_", "SKYLINEVICE_", "SV_", "SDL_"))})
    (OUT / (name + ".json")).write_text(json.dumps(record, indent=2)+"\n")
    print(json.dumps(record), flush=True)
    return record


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("lane", choices=["rust", "kyty", "site"])
    args = parser.parse_args()
    env = os.environ.copy()
    for key in list(env):
        if key.startswith(("PYTHON", "SKYLINEVICE_", "SV_", "SDL_")):
            env.pop(key)
    env.update(CARGO_TARGET_DIR=str(OUT / "cargo"), CARGO_BUILD_JOBS="4", CMAKE_BUILD_PARALLEL_LEVEL="1")
    if args.lane == "rust":
        for profile in ([], ["--release"]):
            tag = "release" if profile else "debug"
            run("rust-build-"+tag, ["cargo", "build", "--locked", "--workspace", "--all-targets", *profile], env)
        # Default full suite: binaries, integration tests and doc tests, not lib-only.
        for profile in ([], ["--release"]):
            tag = "release" if profile else "debug"
            run("rust-tests-default-"+tag, ["cargo", "test", "--locked", "--workspace", "--no-fail-fast", *profile,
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
                    "--timeout", "30", "-j", "1", "--output-junit", str(OUT / ("ctest-"+tag.lower()+".xml"))], env, timeout=1800)
    else:
        site = ROOT / "community-site"
        for name, command in [("site-install", ["npm.cmd", "ci", "--ignore-scripts"]),
                              ("site-check", ["npm.cmd", "run", "check"]), ("site-build", ["npm.cmd", "run", "build"])]:
            run(name, command, env, timeout=600, cwd=site)


if __name__ == "__main__":
    main()
