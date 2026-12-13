"""r290: scene attachment 5 (reconstruction depth [0BF1A428]) as stock engine records.

GPU-free. Default: independent ELF literals of the stock producer, alias views and the C08
reader, plus the installer source contract (removed detours gone, one return cut added).
`--attach`: full scratch attach of target/ps5-boot-current/retail.exe and a byte check of the
emitted cut and of the spans that must stay stock.

    py -3.12 tools/title-startup/tests/abi/test_ps5_scene_depth_records.py [--attach]
    (worktree: SKYLINEVICE_INPUT_ROOT=D:/SkylineVice for _decomp/ and target/ inputs)
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import argparse
import os
import re
import struct
import subprocess
import sys

# Inputs (ELF, stock PE) resolve from the repo root; a worktree may point at the main checkout.
ROOT = _SV_Path(os.environ.get("SKYLINEVICE_INPUT_ROOT", str(_SV_ROOT)))
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BASE = ROOT / "target/ps5-boot-current/retail.exe"
WORK = ROOT / "target/wk-r290-scenedepth"
ARENA = _SV_START / "installers/abi/attach_ps5_arena.py"
PE_BIAS = 0x10000

# ELF VA -> stock bytes (from the retail ELF; independent of the symbol table).
STOCK = {
    0x042385D0: "4d85ff0f85491a0000",      # test r15,r15; jnz 0423A022 (existing view: [r15+8] backing)
    0x042385EF: "41b948010000",            # mov r9d,148h (usage)
    0x042385FF: "e80cf898fd",              # call 01BC7E10 CreateColorTargetBacking
    0x04238636: "e8151c99fd",              # call 01BCA250 BuildDepthTargetView
    0x0423863B: "4989c74939de7408",        # mov r15,rax; cmp r14,rbx; je 0423864B   (return cut)
    0x0423866A: "4c893db71dce07",          # mov [0BF1A428],r15
    0x04238FE2: "488b7808",                # mov rdi,[rax+8]  (rax = [0BF1A428])
    0x04238FED: "e89e1499fd",              # call 01BCA490 sampled alias
    0x0423900C: "488905e51b4c09",          # mov [0D6FABF8],rax
    0x0423902A: "e8211299fd",              # call 01BCA250 (11)
    0x04239036: "488905a3d34209",          # mov [0D6663E0],rax
    0x0423904F: "e8fc1199fd",              # call 01BCA250 (10)
    0x001FD28E: "488b0523d94f0d",          # row pass depth alias
    0x001FD295: "488b0d2cd94f0d",          # keyed deferred wrapper
    0x0423905B: "488905561b4c09",          # mov [0D6FABB8],rax
    0x04239075: "e8d61199fd",              # call 01BCA250 (01)
    0x04239081: "4889057814ce07",          # mov [0BF1A500],rax
    # C08 (063263F0 frame): rax = [0BF1A428]; rcx = [rax+8] backing; eax = view byte +12h
    # (bits 1..4 = mip, bextr 401h); xmm0 = dword [backing+38h] = u16 width | u16 height << 16.
    0x063288BE: "488b05631bbf05",
    0x063288E0: "488b48080fb64012c5f96e4138",
    0x063288ED: "c4e248f7c0",
}


def call_target(va, raw):
    return va + 5 + struct.unpack_from("<i", raw, 1)[0]


def rip_target(va, raw):
    return va + len(raw) + struct.unpack_from("<i", raw, len(raw) - 4)[0]


def elf_literals():
    data = ELF.read_bytes()
    ph = struct.unpack_from("<IIQQ", data, 0x40)
    assert ph == (1, 1, 0x4000, 0), ph
    read = lambda va, n: data[va + 0x4000:va + 0x4000 + n]
    for va, raw in STOCK.items():
        expect = bytes.fromhex(raw)
        assert read(va, len(expect)) == expect, (hex(va), read(va, len(expect)).hex())
    b = bytes.fromhex
    assert call_target(0x042385FF, b(STOCK[0x042385FF])) == 0x01BC7E10
    for va in (0x04238636, 0x0423902A, 0x0423904F, 0x04239075):
        assert call_target(va, b(STOCK[va])) == 0x01BCA250, hex(va)
    assert call_target(0x04238FED, b(STOCK[0x04238FED])) == 0x01BCA490
    assert rip_target(0x0423866A, b(STOCK[0x0423866A])) == 0x0BF1A428
    assert rip_target(0x063288BE, b(STOCK[0x063288BE])) == 0x0BF1A428
    assert rip_target(0x001FD28E, b(STOCK[0x001FD28E])) == 0x0D6FABB8
    assert rip_target(0x001FD295, b(STOCK[0x001FD295])) == 0x0D6FABC8
    cells = {0x0423900C: 0x0D6FABF8, 0x04239036: 0x0D6663E0, 0x0423905B: 0x0D6FABB8, 0x04239081: 0x0BF1A500}
    for va, cell in cells.items():
        assert rip_target(va, b(STOCK[va])) == cell, hex(va)
    print("ELF: producer 042385FF/04238636, publication 0423866A, four alias views and the C08 window match")


def installer_source():
    src = ARENA.read_text(encoding="utf-8")
    for gone in ("ArenaAttachAnchor1286", "skylinevice_create_startup_scene_depth_aliases", "install_row180_c08_lanes",
                 "attach_ps5_row180_c08_lanes", '"d55bc2f5950f6aa894f2e02a424050a30b8c4869d311a174924028e5b0927131"',
                 '"f168891154541784bb3b67b287f449ba3204d4a1745898b50596411db6145848"'):
        assert gone not in src, gone
    assert not (_SV_START / "installers/sched/attach_ps5_row180_c08_lanes.py").exists()
    cut = re.search(r'ret = pe_sym\("PrimTexfamilySite0423863B"\).*?app_retarget\(ret, "4989c74939de", thunk, b"\\xe9"\)', src, re.S)
    assert cut, "r290 return cut missing"
    body = cut.group(0)
    assert 'names.index(b"skylinevice_adopt_scene_attachment")' in body
    assert '"4889c6ba48010000"' in body and '"4883f8ff75020f0b"' in body and "jump(thunk, ret + 6)" in body
    assert src.count('b"skylinevice_adopt_scene_attachment"') >= 2
    from installers.symbols import sym
    assert sym("PrimTexfamilySite0423863B") == 0x0423863B
    assert sym("construct_scene_depth_backing") == 0x042385FF
    assert sym("ArenaAttachSite350") - 0x15 == 0x04238636
    assert sym("SelectRetailSceneReconstructionDepthBacking") + 0x1F == 0x042385EF
    print("installer: depth backing / alias / C08 detours removed, 0423863B adoption cut present")


def pe_reader(path):
    data = path.read_bytes()
    pe, = struct.unpack_from("<I", data, 0x3C)
    count, = struct.unpack_from("<H", data, pe + 6)
    optional, = struct.unpack_from("<H", data, pe + 20)
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8) for i in range(count)]

    def read(rva, size):
        for vsize, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + max(vsize, raw_size):
                return data[raw + rva - va:raw + rva - va + size]
        raise AssertionError(hex(rva))
    return read


def attach():
    WORK.mkdir(parents=True, exist_ok=True)
    out = WORK / "attach_r290.exe"
    out.unlink(missing_ok=True)
    env = os.environ | {"PYTHONPATH": str(_SV_START)}
    proc = subprocess.run([sys.executable, str(ARENA), str(BASE), str(out)], env=env, text=True, capture_output=True)
    (WORK / "attach_r290.log").write_text(proc.stdout + proc.stderr, encoding="utf-8")
    assert proc.returncode == 0, proc.stderr[-2000:]
    check_stage(out)


def check_stage(out):
    stock, new = pe_reader(BASE), pe_reader(out)
    # Spans that must be stock again: the producer up to the cut, and the alias views.
    for start, end in ((0x001FD130, 0x001FD620), (0x042385D0, 0x0423863B), (0x04238641, 0x04238671), (0x04238FE2, 0x04239088), (0x063288E0, 0x063288ED)):
        assert new(start + PE_BIAS, end - start) == stock(start + PE_BIAS, end - start), hex(start)
    site = 0x0423863B + PE_BIAS
    patch = new(site, 6)
    assert patch[0] == 0xE9 and patch[5] == 0x90, patch.hex()
    thunk = site + 5 + struct.unpack_from("<i", patch, 1)[0]
    code = new(thunk, 64)
    assert code[:1] == b"\xbf" and struct.unpack_from("<I", code, 1)[0] == 0x042385FF + PE_BIAS
    assert code[5:13] == bytes.fromhex("4889c6ba48010000"), code.hex()
    assert code[13:16] == bytes.fromhex("488d0d") and thunk + 20 + struct.unpack_from("<i", code, 16)[0] == 0
    assert code[20:22] == bytes.fromhex("ff15")
    tail = code[26:]
    assert tail[:14] == bytes.fromhex("4883f8ff75020f0b4989c74939de"), tail.hex()
    assert tail[14] == 0xE9 and thunk + 26 + 19 + struct.unpack_from("<i", tail, 15)[0] == 0x04238641 + PE_BIAS
    print(f"{out}: 0423863B -> thunk {thunk:#x}, stock producer/alias/C08 spans intact")


def main():
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--attach", action="store_true")
    group.add_argument("--stage", type=_SV_Path, help="Verify an existing staged PE")
    args = parser.parse_args()
    elf_literals()
    installer_source()
    if args.attach:
        attach()
    if args.stage:
        check_stage(args.stage)


if __name__ == "__main__":
    main()
