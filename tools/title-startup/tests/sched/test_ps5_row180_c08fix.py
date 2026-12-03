"""C08 byte-lane proof + check-only installer test.

  py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c08fix.py [--attach] [--cargo]

Default: byte preflight (ELF, baseline PE, round-4 PE), ELF re-derivation of the C08
lane loop and the four lane sites, Rust BANK_SITES cross-check.
--attach: scratch copy of attach_ps5_arena.py with the check-only installer added.
--cargo : snapshot crate with the lane_cell diff applied, own target dir, unit tests.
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

import argparse
import os
import re
import shutil
import struct
import subprocess
from pathlib import Path

import capstone
from capstone import x86

import installers.sched.attach_ps5_row180_c08fix as fix
from installers.sched.attach_ps5_row188_189 import _pe
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = ROOT / "target/wk-stops2"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
IMAGES = (ROOT / "target/ps5-boot-current/retail.exe", ROOT / "target/wk-integ-r4/retail.exe")
BUILDER = (0x063263F0, 0x06329662)  # C08 builder range (IDA function bounds)
OLD_LANE_CELL = '''fn lane_cell(base: u32, scale: u8, lane: usize) -> Result<usize> {
    if scale == 0 {
        return Ok(base as usize);
    }
    let offset = lane
        .checked_mul(usize::from(scale))
        .filter(|o| *o < 4 * usize::from(scale))
        .context("bank lane out of range")?;
    Ok(base as usize + offset)
}
'''
NEW_LANE_CELL = '''fn lane_cell(base: u32, scale: u8, lane: usize) -> Result<usize> {
    crate::startup_row180_c08fix::lane_cell(base, scale, lane)
}
'''


def preflight():
    elf = ELF.read_bytes()
    checked = 0
    for img in IMAGES:
        read_elf, read_pe = readers(elf, img.read_bytes())
        for va, raw in fix.LOOP.items():
            assert read_elf(_pe(va), len(raw)) == raw == read_pe(_pe(va), len(raw)), (hex(va), img.name)
            checked += 1
        scene = bytearray()
        fix.install_row180_c08fix(scene, 0x10000000, lambda n: 0x10001000, lambda *a: (_ for _ in ()).throw(AssertionError), read_pe)
        assert not scene and fix.EXPORTS == ()
        for va in fix.LOOP:  # a damaged loop byte is rejected
            def damaged(rva, n, read=read_pe, bad=_pe(va)):
                raw = bytearray(read(rva, n))
                if rva == bad:
                    raw[0] ^= 1
                return bytes(raw)
            try:
                fix.install_row180_c08fix(scene, 0, None, None, damaged)
            except ValueError as error:
                assert f"{va:#010x}" in str(error) or "back-edge" in str(error), error
            else:
                raise AssertionError(f"damaged loop byte accepted at {va:#x}")
    print(f"preflight: {checked} loop windows identical in the ELF, baseline PE and round-4 PE; damaged bytes rejected", flush=True)


def sweep(read, lo, hi):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    return list(md.disasm(read(lo, hi - lo), lo))


def static_proof():
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, IMAGES[0].read_bytes())
    code = sweep(lambda a, n: read_elf(_pe(a), n), *BUILDER)
    assert code[0].address == BUILDER[0] and code[-1].address + code[-1].size >= BUILDER[1] - 16
    by_addr = {i.address: i for i in code}
    start, step, bound, edge = 0x06328174, 0x06328F4F, 0x06328F5E, 0x06328F62
    for addr in (start, step, bound, edge):
        assert addr in by_addr, f"{addr:#x} is not an instruction boundary in the linear sweep"
    # Every write to R15 between loop init and the back-edge.
    writes = []
    for i in code:
        if not (start <= i.address <= edge):
            continue
        regs_w = {i.reg_name(r) for r in i.regs_access()[1]}
        if regs_w & {"r15", "r15d", "r15w", "r15b"}:
            writes.append((i.address, i.mnemonic, i.op_str))
    assert writes == [(start, "xor", "r15d, r15d"), (step, "add", "r15, 8")], writes
    assert (by_addr[bound].mnemonic, by_addr[bound].op_str) == ("cmp", "r15, 0x18")
    jne = by_addr[edge]
    assert jne.mnemonic == "jne" and jne.operands[0].imm == 0x0632818B
    lanes, r15 = [], 0
    while True:
        lanes.append(r15)
        r15 += 8
        if r15 == 0x18:
            break
    assert lanes == list(fix.LANES) == [0, 8, 16]
    # The four lane sites: stock call target, [r15 + r14] store and the rip-relative cell base.
    derived = {}
    for site, callee in fix.SITES:
        call = by_addr[site]
        assert call.mnemonic == "call" and call.operands[0].imm == callee, hex(site)
        # The cell is `[r15 + R]` in the store right after the call; R holds the nearest
        # previous rip-relative LEA (the register differs between sites: r14 or r13).
        store = next(i for i in code if i.address > site and i.mnemonic == "mov"
                     and re.fullmatch(r"qword ptr \[r15 \+ (r1[34])\], rax", i.op_str))
        reg = re.search(r"(r1[34])\]", store.op_str).group(1)
        base = next(i for i in reversed([c for c in code if c.address < store.address])
                    if i.mnemonic == "lea" and i.op_str.startswith(f"{reg}, [rip"))
        cell = base.address + base.size + base.disp
        derived[site] = cell
    # Alias sites reload R14 with the alias cell base *after* the root store; roots are the
    # LEA preceding the call (grid sites). Check the Rust table names the same cells.
    table = {int(s, 16): (int(c, 16), int(sc), alias == "true", int(r, 16))
             for s, alias, c, sc, r in re.findall(
                 r"BankSite \{ site: 0x([0-9A-F]+), alias: (\w+), cell: 0x([0-9A-F]+), scale: (\d+), root: (?:0x)?([0-9A-F]+)",
                 (SRC / "sched/startup_row180_ph_g3.rs").read_text())}
    for site, _ in fix.SITES:
        cell, scale, alias, root = table[site]
        assert scale == 1, hex(site)
        assert derived[site] == cell, (hex(site), hex(derived[site]), hex(cell))
        if alias:
            assert table[[s for s, v in table.items() if v[0] == root and not v[2]][0]][1] == 1
    assert sorted(s for s, v in table.items() if v[1] == 1) == sorted(s for s, _ in fix.SITES), "other scale-1 sites exist"
    print("ELF proof: R15 is initialised to 0 at 06328174, changes only by `add r15,8` at 06328F4F, "
          "loop ends at `cmp r15,18h; jne 0632818B` => lanes {0, 8, 16} bytes;\n"
          "  four sites 06328CE0/06328D17/06328DD4/06328E0F address [r15+r14|r13] with rip-relative cell bases "
          + ", ".join(f"{derived[s]:08X}" for s, _ in fix.SITES) + " = Rust BANK_SITES cells; no other scale-1 site", flush=True)


def scratch_attach():
    source = (ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
    at = "from installers.sched.attach_ps5_row180_ph_g3 import"
    assert source.count(at) >= 1, "arena attach no longer imports the G3 installer"
    first = source.index(at)
    line_end = source.index("\n", first)
    source = source[:line_end] + "\nfrom attach_ps5_row180_c08fix import install_row180_c08fix" + source[line_end:]
    call = re.search(r"^    install_row180_ph_g3\(.*\)$", source, re.M)
    assert call, "G3 install call not found"
    source = source[:call.end()] + "\n    install_row180_c08fix(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)" + source[call.end():]
    script = OUT / "attach_ps5_arena_c08fix.py"
    script.write_text(source, encoding="utf-8")
    staged = OUT / "retail-c08fix.exe"
    staged.unlink(missing_ok=True)
    subprocess.run(["py", "-3.12", str(script), str(IMAGES[0]), str(staged)], cwd=ROOT, check=True,
                   env={**os.environ, "PYTHONPATH": str(ROOT / "tools/title-startup")})
    _, read_pe = readers(ELF.read_bytes(), staged.read_bytes())
    for site, _ in fix.SITES:
        assert read_pe(_pe(site), 1) == b"\xe9", f"G3 thunk missing at {site:#x}"
    for va, raw in fix.LOOP.items():
        assert read_pe(_pe(va), len(raw)) == raw
    print("full integrated scratch attach (+ check-only installer after G3): exit 0; loop bytes intact, "
          "four lane sites carry the G3 JMP thunks", flush=True)


def cargo_tests():
    crate = OUT / "arena-host"
    shutil.rmtree(crate / "src", ignore_errors=True)
    shutil.copytree(SRC, crate / "src")
    g3 = crate / "src/sched/startup_row180_ph_g3.rs"
    text = g3.read_text(encoding="utf-8").replace("\r\n", "\n")
    assert text.count(OLD_LANE_CELL) == 1, "ph_g3::lane_cell changed; regenerate the diff"
    g3.write_text(text.replace(OLD_LANE_CELL, NEW_LANE_CELL), encoding="utf-8")
    lib = crate / "src/lib.rs"
    text = lib.read_text(encoding="utf-8")
    anchor = "mod startup_row180_ph_g3;\n"
    assert text.count(anchor) == 1
    lib.write_text(text.replace(anchor, anchor + "mod startup_row180_c08fix;\n"), encoding="utf-8")
    env = {**os.environ, "CARGO_BUILD_JOBS": "2", "CMAKE_BUILD_PARALLEL_LEVEL": "1"}
    run = subprocess.run(["cargo", "test", "--locked", "--release", "--lib", "--target-dir", str(OUT / "cargo"),
                          "startup_row180_c08fix"], cwd=crate, env=env, capture_output=True, text=True)
    (OUT / "cargo-c08fix-test.log").write_text(run.stdout + run.stderr, encoding="utf-8")
    assert run.returncode == 0 and "test result: ok. 3 passed" in run.stdout, run.stdout[-800:] + run.stderr[-800:]
    # The G3 module's own tests still pass with the superseding lane rule.
    run = subprocess.run(["cargo", "test", "--locked", "--release", "--lib", "--target-dir", str(OUT / "cargo"),
                          "startup_row180_ph_g3"], cwd=crate, env=env, capture_output=True, text=True)
    (OUT / "cargo-g3-test.log").write_text(run.stdout + run.stderr, encoding="utf-8")
    assert run.returncode == 0 and "test result: ok." in run.stdout, run.stdout[-800:]
    print("cargo test startup_row180_c08fix (3 passed) + startup_row180_ph_g3 with the lane_cell diff applied "
          "(snapshot crate, own target dir)", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--attach", action="store_true")
    parser.add_argument("--cargo", action="store_true")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    static_proof()
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
    print("OK", flush=True)


if __name__ == "__main__":
    main()
