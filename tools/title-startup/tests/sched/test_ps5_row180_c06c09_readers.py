"""C06-C09 open readers (0092E0D0 callers, 02557FE4): ELF proof, check-only installer, policy tests.

  py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c06c09_readers.py [--attach] [--cargo]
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
import subprocess
from pathlib import Path

import capstone

import installers.sched.attach_ps5_row180_c06c09_readers as rd
from installers.sched.attach_ps5_row188_189 import _pe
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = ROOT / "target/wk-stops2"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BASELINE = ROOT / "target/ps5-boot-current/retail.exe"
R4 = ROOT / "target/wk-integ-r4/retail.exe"
SETTER, RING = 0x0092E0D0, 0x00090C10
# IDA function bounds of the seven bind-slot callers named in the task, and the pack function.
CALLERS = {0x00921860: 0x00923CA5, 0x0369E590: 0x036C0559, 0x063051F0: 0x06308C93, 0x06308CA0: 0x0630C712,
           0x06319F50: 0x0631A4C5, 0x0631A4D0: 0x0631D19D, 0x0631E720: 0x06321404}
PACK, PACK_END = 0x02557720, 0x02559D40
SETTER_END, RING_END = 0x0092E218, 0x00091611


def sweep(read, lo, hi):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    return list(md.disasm(read(lo, hi - lo), lo))


def preflight():
    elf = ELF.read_bytes()
    for image in (BASELINE, R4):
        read_elf, read_pe = readers(elf, image.read_bytes())
        for va, raw in rd.WINDOWS.items():
            assert read_elf(_pe(va), len(raw)) == raw == read_pe(_pe(va), len(raw)), (hex(va), image.name)
        scene = bytearray()
        rd.install_row180_c06c09_readers(scene, 0, None, None, read_pe)
        assert not scene and rd.EXPORTS == ()
        for va in rd.WINDOWS:
            def damaged(rva, n, read=read_pe, bad=_pe(va)):
                raw = bytearray(read(rva, n))
                if rva == bad:
                    raw[-1] ^= 1
                return bytes(raw)
            try:
                rd.install_row180_c06c09_readers(scene, 0, None, None, damaged)
            except ValueError as error:
                assert f"{va:#010x}" in str(error)
            else:
                raise AssertionError(f"damaged window accepted at {va:#x}")
    print(f"preflight: {len(rd.WINDOWS)} windows identical in the ELF, baseline PE and round-4 PE; installer emits nothing; "
          "damaged byte rejected for each", flush=True)


def regs_written(i):
    return {i.reg_name(r) for r in i.regs_access()[1]}


def proof():
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, BASELINE.read_bytes())

    def code(lo, hi):
        return sweep(lambda a, n: read_elf(_pe(a), n), lo, hi)

    # (1) 0092E0D0 only touches ctx[idx*8 + 0xE780]; it never reads the view slot (+0x40).
    body = code(SETTER, SETTER_END)
    disps = {(i.address, op.mem.disp) for i in body for op in i.operands
             if op.type == capstone.x86.X86_OP_MEM and op.mem.index != 0 and op.mem.scale == 8 and op.mem.disp != 0}
    assert {d for _, d in disps} == {0xE780}, disps
    assert len(disps) == 2, "one read of the old block, one store of the new value"
    assert not any(op.type == capstone.x86.X86_OP_MEM and op.mem.disp == 0x40 and op.mem.index != 0
                   for i in body for op in i.operands)
    # the release divides by the legacy storage stride and decrements the 0x50-byte block record
    mnemonics = [i.mnemonic for i in body[:24]]
    assert "div" in mnemonics and any(i.mnemonic == "dec" and "0x20" in i.op_str for i in body[:30])
    # (2) 00090C10 writes the view slot (+0x40) and the descriptor array, and takes ring blocks.
    ring = code(RING, RING_END)
    assert any(i.mnemonic == "inc" and "dword ptr [rcx + rax + 0x20]" in i.op_str for i in ring), "block refcount increment"
    assert any(i.mnemonic == "mov" and "[rbx + rdx*8 + 0x40], rcx" in i.op_str for i in ring), "view slot store"
    assert any("0x12628" in i.op_str for i in ring), "command ring cursor"
    # (3) every call to the setter in the seven callers: RDX = 0, or the 00090C10 block pointer.
    totals = {}
    for start, end in CALLERS.items():
        fn = code(start, end)
        kinds = {"zero": 0, "ring": 0}
        calls = 0
        for n, i in enumerate(fn):
            if not (i.mnemonic == "call" and i.operands[0].type == capstone.x86.X86_OP_IMM and i.operands[0].imm == SETTER):
                continue
            calls += 1
            back = fn[max(0, n - 12):n]
            writer = next((j for j in reversed(back) if regs_written(j) & {"rdx", "edx", "dl", "dx"}), None)
            assert writer is not None, hex(i.address)
            if writer.mnemonic == "xor" and writer.op_str == "edx, edx":
                kinds["zero"] += 1
            elif writer.mnemonic == "mov" and writer.op_str == "rdx, rax":
                idx = fn.index(writer)
                assert any(j.mnemonic == "call" and j.operands[0].type == capstone.x86.X86_OP_IMM
                           and j.operands[0].imm == RING for j in fn[max(0, idx - 6):idx]), hex(i.address)
                kinds["ring"] += 1
            else:
                raise AssertionError(f"setter call {i.address:#x}: RDX from `{writer.mnemonic} {writer.op_str}`")
        totals[start] = (calls, kinds["zero"], kinds["ring"])
        assert calls == kinds["zero"] + kinds["ring"] > 0
    calls = sum(v[0] for v in totals.values())
    assert calls == 257 and sum(v[2] for v in totals.values()) == 1, totals
    print("ELF proof (setter): 0092E0D0 reads/writes only ctx[idx*8+0E780h] (block refcount `dec [rcx+rax+20h]`, never the "
          f"+40h view slot); {calls} calls in the 7 callers, RDX=0 on {calls - 1}, the 00090C10 block pointer on 1 (036BAC7B)", flush=True)
    # (4) 02557FE4: null guard, plain loads, index flows only to the constant-block store.
    pack = code(PACK, PACK_END)
    by = {i.address: i for i in pack}
    assert (by[0x02557FDB].mnemonic, by[0x02557FDE].mnemonic) == ("test", "je")
    assert [by[a].mnemonic + " " + by[a].op_str for a in (0x02557FE4, 0x02557FE8, 0x02557FF3)] == [
        "mov rax, qword ptr [rax + 0x28]", "mov r14, qword ptr [rax + 0x18]", "shr r14, 5"]
    reads = [i for i in pack if 0x02557FF3 < i.address <= 0x02558601
             and any(i.reg_name(r) in ("r14", "r14d") for r in i.regs_access()[0])]
    assert [(hex(i.address), i.mnemonic) for i in reads] == [("0x2558601", "mov")], reads
    # the cell is stored only by 062FED21 / 062FED3A in the dictionary lookup 062FE5C0
    for va in (0x062FED21, 0x062FED3A):
        ins = code(va, va + 7)[0]
        assert ins.mnemonic == "mov" and ins.address + ins.size + ins.disp == 0x0B3F0508 and ins.op_str.endswith(", rax")
    print("ELF proof (pack): 02557FDB `test rax,rax; je` guards a null cell 0B3F0508 (stored only at 062FED21/062FED3A: "
          "dictionary texture or RetailDefaultBlackOpaque2dSlot); [cell+28h] then [+18h] are plain loads; R14 reaches only "
          "the dword store at 02558601", flush=True)


def rust_policy():
    text = (SRC / "sched/startup_row180_c06c09.rs").read_text()
    sites = re.findall(r"Site \{ ret: 0x([0-9A-F]+).*?verdict: Verdict::(\w+),\s*readers: &\[[^\]]*\],\s*open: &\[([^\]]*)\]", text, re.S)
    assert len(sites) == 58
    cleared = {0x02557720, 0x0369E590, 0x00921860, 0x063051F0, 0x06308CA0, 0x06319F50, 0x0631A4D0, 0x0631E720}
    mine = (SRC / "sched/startup_row180_c06c09_readers.rs").read_text()
    assert {int(x.replace("_", ""), 16) for x in re.findall(r"function: (0x[0-9A-F_]+)", mine)} == cleared
    admitted = 0
    for ret, verdict, open_ in sites:
        opens = {int(x, 16) for x in re.findall(r"0x([0-9A-F]+)", open_)}
        admitted += verdict == "Admit" or (verdict == "Readers" and opens <= cleared)
    assert admitted == 25, admitted
    print(f"policy: {admitted} of 58 sites admissible with the cleared readers (5 Admit + 20 Readers); 33 -> 13 Readers, "
          "18 Keyed and 2 Format unchanged", flush=True)


def scratch_attach():
    source = (ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
    at = "from installers.sched.attach_ps5_row180_late_effects import EXPORTS as ROW180_LATE_EFFECTS, install_row180_late_effects"
    assert source.count(at) == 1
    source = source.replace(at, at + "\nfrom attach_ps5_row180_c06c09_readers import install_row180_c06c09_readers")
    call = "    install_row180_late_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget)"
    assert source.count(call) == 1
    source = source.replace(call, call + "\n    install_row180_c06c09_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)")
    script = OUT / "attach_ps5_arena_c06c09_readers.py"
    script.write_text(source, encoding="utf-8")
    staged = OUT / "retail-c06c09-readers.exe"
    staged.unlink(missing_ok=True)
    subprocess.run(["py", "-3.12", str(script), str(BASELINE), str(staged)], cwd=ROOT, check=True,
                   env={**os.environ, "PYTHONPATH": str(ROOT / "tools/title-startup")})
    _, read_pe = readers(ELF.read_bytes(), staged.read_bytes())
    for va, raw in rd.WINDOWS.items():
        assert read_pe(_pe(va), len(raw)) == raw, hex(va)
    print("full integrated scratch attach (+ check-only installer): exit 0; all 8 windows still stock", flush=True)


def cargo_tests():
    crate = OUT / "arena-host"
    shutil.rmtree(crate / "src", ignore_errors=True)
    shutil.copytree(SRC, crate / "src")
    lib = crate / "src/lib.rs"
    text = lib.read_text(encoding="utf-8")
    anchor = "mod startup_row180_c06c09;\n"
    assert text.count(anchor) == 1, "c06c09 table is not mounted in lib.rs"
    lib.write_text(text.replace(anchor, anchor + "mod startup_row180_c06c09_readers;\n"), encoding="utf-8")
    env = {**os.environ, "CARGO_BUILD_JOBS": "2", "CMAKE_BUILD_PARALLEL_LEVEL": "1"}
    run = subprocess.run(["cargo", "test", "--locked", "--release", "--lib", "--target-dir", str(OUT / "cargo"),
                          "startup_row180_c06c09_readers"], cwd=crate, env=env, capture_output=True, text=True)
    (OUT / "cargo-c06c09-readers-test.log").write_text(run.stdout + run.stderr, encoding="utf-8")
    assert run.returncode == 0 and "test result: ok. 3 passed" in run.stdout, (run.stdout + run.stderr)[-1500:]
    print("cargo test startup_row180_c06c09_readers (snapshot crate, own target dir): 3 passed", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--attach", action="store_true")
    parser.add_argument("--cargo", action="store_true")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    proof()
    rust_policy()
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
    print("OK", flush=True)


if __name__ == "__main__":
    main()
