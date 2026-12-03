#!/usr/bin/env python3
"""Preflight + validation driver for the native non-ray SR lowering (`startup_rt_sr_lower`).

Default (fast, no GPU): the catalog in `startup_rt_sr_lower/catalog.rs` is checked against the local program dump
(`<stage>.bin`, never shipped): program length + FNV-1a64 per stage, class counts, and that every `ISA_CONSTANTS`
literal of `denoise_consts.rs` occurs in the stated number of denoise programs.

  --cargo     also `cargo test --release --offline` of the module in its own target dir (decoder vs the independent AnyPS5
              decode, every catalogued program lowers to SPIR-V).
  --fixture   also build and run the GPU-vs-CPU fixture on the real device (point 1x1, point 2x2, linear 2x2).
  --dump DIR  local program dump directory (default: SR_PROGRAM_DIR or target/wk-srproofshaders/40000).

The module is not installed anywhere: it emits no patch, takes no EXPORTS entry and is not referenced by the boot path,
so there is no ELF/PE window to preflight; integration is by the lines printed at the end.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import os
import re
import subprocess
import sys

ROOT = str(_SV_ROOT)
HOST = str(_SV_ROOT / "crates/skylinevice-arena-host")
CAT = os.path.join(_SV_ROOT, "crates/sv-rt/src/startup_rt_sr_lower", "catalog.rs")
CONSTS = os.path.join(_SV_ROOT, "crates/sv-rt/src/startup_rt_sr_lower", "denoise_consts.rs")


def fnv1a64(b):
    h = 0xCBF29CE484222325
    for x in b:
        h = ((h ^ x) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def catalog_rows():
    rows = []
    pat = re.compile(
        r'SrPassRow \{ effect: "([^"]+)", pass: (\d+), stage: "([^"]+)", name: "([^"]+)", class: SrClass::(\w+),.*?len: (\d+), fnv: (0x[0-9a-fA-F]+),'
    )
    for ln in open(CAT, encoding="utf8"):
        m = pat.search(ln)
        if m:
            rows.append((m.group(1), int(m.group(2)), m.group(3), m.group(4), m.group(5), int(m.group(6)), int(m.group(7), 16)))
    return rows


def main():
    args = sys.argv[1:]
    dump = os.environ.get("SR_PROGRAM_DIR") or os.path.join(ROOT, "target", "wk-srproofshaders", "40000")
    if "--dump" in args:
        dump = args[args.index("--dump") + 1]
    dump = dump.rstrip("/\\") + os.sep
    rows = catalog_rows()
    assert len(rows) == 80, f"catalog rows {len(rows)} != 80 (71 compute + 8 pixel + 1 vertex)"
    cnt = {}
    for r in rows:
        cnt[(r[0], r[4])] = cnt.get((r[0], r[4]), 0) + 1
    assert cnt[("sr_tracing", "RayQuery")] == 12
    assert cnt[("sr_tracing", "LowerCompute")] + cnt[("sr_tracing", "ReplaceAtProducer")] == 32
    assert cnt[("sr_denoising", "LowerCompute")] == 27
    assert cnt[("sr_denoising", "GraphicsPixelPass")] == 8
    print("catalog:", {f"{e}/{c}": n for (e, c), n in sorted(cnt.items())})
    if not os.path.isdir(dump):
        print(f"SKIP identity check: no local dump at {dump}")
    else:
        bad = 0
        for eff, ordn, stage, name, cls, ln, fnv in rows:
            if cls == "RayQuery" and fnv == 0:
                continue
            path = os.path.join(dump, stage + ".bin")
            data = open(path, "rb").read()
            if len(data) != ln or fnv1a64(data) != fnv:
                print(f"MISMATCH {stage} {name}: len {len(data)} vs {ln}, fnv {fnv1a64(data):#x} vs {fnv:#x}")
                bad += 1
        assert bad == 0, f"{bad} catalog rows do not match the local dump"
        print(f"identity: {len(rows)} stages match the local dump (length + FNV-1a64)")
        # denoise constants occur in the stated number of programs
        den = [r for r in rows if r[0] == "sr_denoising" and r[2].startswith("5-")]
        images = [open(os.path.join(dump, r[2] + ".bin"), "rb").read() for r in den]
        for m in re.finditer(r"bits: (0x[0-9a-f_]+), role: \"([^\"]*)\", uses: (\d+), programs: (\d+)", open(CONSTS, encoding="utf8").read()):
            pat = int(m.group(1).replace("_", ""), 16).to_bytes(4, "little")
            have = sum(1 for im in images if pat in im)
            assert have == int(m.group(4)), f"{m.group(1)} occurs in {have} programs, expected {m.group(4)}"
        print("denoise constants: every ISA_CONSTANTS literal occurs in exactly the stated number of programs")
    env = dict(os.environ, CARGO_BUILD_JOBS="2", CMAKE_BUILD_PARALLEL_LEVEL="1")
    if "--cargo" in args:
        chk = os.path.join(ROOT, "target", "wk-rtsrlower", "chk")
        env["CARGO_TARGET_DIR"] = os.path.join(ROOT, "target", "wk-rtsrlower", "tgt")
        r = subprocess.run(["cargo", "test", "--release", "--offline"], cwd=chk, env=env)
        assert r.returncode == 0, "cargo test failed"
    if "--fixture" in args:
        deps = os.path.join(ROOT, "target", "arena-host", "release", "deps")
        exe = os.path.join(ROOT, "target", "wk-rtsrlower", "fixture_test.exe")
        libs = os.listdir(deps)
        anyhow = sorted(f for f in libs if f.startswith("libanyhow-") and f.endswith(".rlib"))[-1]
        last = None
        for ash in sorted(f for f in libs if f.startswith("libash-") and f.endswith(".rlib")):
            cmd = ["rustc", "--edition", "2024", "-C", "opt-level=1", "-L", f"dependency={deps}", "--extern", f"anyhow={deps}/{anyhow}", "--extern", f"ash={deps}/{ash}", os.path.join(_SV_ROOT, "crates/sv-rt/tests/startup_rt_sr_lower_fixture.rs"), "-o", exe]
            last = subprocess.run(cmd, capture_output=True)
            if last.returncode == 0:
                break
        assert last is not None and last.returncode == 0, "fixture build failed"
        for cfg in (["1", "1", "point"], ["2", "2", "point"], ["2", "2", "linear"]):
            r = subprocess.run([exe] + cfg, capture_output=True, text=True, env=dict(env, SR_PROGRAM_DIR=dump))
            tail = [ln for ln in r.stdout.splitlines() if ln.startswith("match ") or "device:" in ln]
            print(" ".join(cfg), tail)
            assert r.returncode == 0 and any(ln.startswith("match 54 / diverge 0 / error 0") for ln in tail), r.stdout[-2000:]
    print("OK")
    print("integration (not applied): startup_output.rs after the startup_rt_trace module:")
    print('  #[path = "rt/startup_rt_sr_lower.rs"]\n  pub(crate) mod startup_rt_sr_lower;')


if __name__ == "__main__":
    main()
