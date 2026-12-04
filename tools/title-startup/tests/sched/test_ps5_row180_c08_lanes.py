"""Survey stop r8-1a: AV at ELF 063288E8 (`vmovd xmm0,[rcx+0x38]`), C08 builder, row-180 worker.

  py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c08_lanes.py [--attach] [--cargo] [--no-survey]

Default: byte preflight (ELF, baseline PE, r8 PE; damaged windows rejected, nothing emitted), static
re-derivation from the ELF/PE (what is in rcx, who publishes it, what the builder computes, the window's
liveness/branch-target safety, the survey evidence), and real x64 execution of the thunk (stock replay,
native, mip, refusal, register/flag/YMM preservation). --attach: full scratch attach of the live installer
set with the new installer. --cargo: cargo test of the module (incl. the RTX 5080 fixture) in the snapshot
crate target/wk-stop-r8-1a/crate (own target dir; no live tree build).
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
import ctypes as C
import json
import os
import re
import struct
import subprocess
import sys
from pathlib import Path

import capstone

HERE = _SV_START
sys.path.insert(0, str(HERE))
import installers.sched.attach_ps5_row180_c08_lanes as inst  # noqa: E402
from installers.sched.attach_ps5_row188_189 import _pe  # noqa: E402
from tests.sched.test_ps5_row180_c08_readers import rip_hits  # noqa: E402
from tests.sched.test_ps5_row180_nested_subsurface import readers  # noqa: E402

ROOT = HERE.parents[1]
OUT = ROOT / "target/wk-stop-r8-1a"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BASELINE = ROOT / "target/ps5-boot-current/retail.exe"
R8 = ROOT / "target/ps5-boot-current/retail.exe"
SURVEY = ROOT / "target/ps5-survey-r8-arena-survey1.tsv"
LOG = ROOT / "target/ps5-menu-r8-arena-survey1.log"
pe = _pe
G = 0x0BF1A428


def md_new():
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    return md


def text(path):
    b = Path(path).read_bytes()
    if b[:2] in (b"\xff\xfe", b"\xfe\xff"):
        return b.decode("utf-16", "replace")
    return b.decode("utf-8", "replace")


# ------------------------------------------------------------------ preflight
def preflight():
    elf = ELF.read_bytes()
    n = 0
    for img in (BASELINE, R8):
        read_elf, read_pe = readers(elf, img.read_bytes())
        for va, raw in ((inst.SITE, inst.WINDOW),) + inst.ANCHORS:
            b = bytes.fromhex(raw)
            assert read_elf(pe(va), len(b)) == b == read_pe(pe(va), len(b)), (hex(va), img.name)
            n += 1
        scene, patches = bytearray(), []
        count = inst.install_row180_c08_lanes(scene, 0x10000000, lambda name: 0x10200000, lambda *p: patches.append(p), read_pe)
        assert count == 1 and len(patches) == 1 and patches[0][3] == b"\xe9" and patches[0][1] == inst.WINDOW
        assert patches[0][0] == pe(inst.SITE) and patches[0][2] == 0x10000000
        for va, raw in ((inst.SITE, inst.WINDOW),) + inst.ANCHORS:
            def damaged(rva, size, read=read_pe, bad=pe(va)):
                raw = bytearray(read(rva, size))
                if rva == bad:
                    raw[-1 if size > 1 else 0] ^= 1
                return bytes(raw)
            s2, p2 = bytearray(), []
            try:
                inst.install_row180_c08_lanes(s2, 0, lambda name: 0, lambda *p: p2.append(p), damaged)
            except ValueError as e:
                assert f"{va:#010x}" in str(e), e
            else:
                raise AssertionError(f"damaged {va:#x} accepted")
            assert not s2 and not p2
    print(f"preflight: {n} windows equal in ELF, baseline PE and r8 PE; every damaged window rejected, nothing emitted", flush=True)
    return len(scene)


# ------------------------------------------------------------------ static re-derivation
def static_proof():
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, BASELINE.read_bytes())
    _, read_r8 = readers(elf, R8.read_bytes())
    _, read_base = readers(elf, BASELINE.read_bytes())
    md = md_new()
    dis = {i.address: i for i in md.disasm(read_elf(pe(0x063288BE), 0x60), 0x063288BE)}
    fmt = lambda a: f"{dis[a].mnemonic} {dis[a].op_str}"  # noqa: E731
    # the load of the publication and the window
    assert fmt(0x063288BE) == f"mov rax, qword ptr [rip + {G - 0x063288C5:#x}]", fmt(0x063288BE)
    assert fmt(0x063288E0) == "mov rcx, qword ptr [rax + 8]"
    assert fmt(0x063288E4) == "movzx eax, byte ptr [rax + 0x12]"
    assert fmt(0x063288E8) == "vmovd xmm0, dword ptr [rcx + 0x38]"  # the survey's faulting instruction
    assert fmt(0x063288ED) == "bextr eax, eax, esi" and fmt(0x063288F2) == "xor esi, esi"
    assert fmt(0x063288F4) == "mov rcx, r13"  # rcx redefined: dead after the window
    assert fmt(0x063288F7) == "vmovd xmm1, eax" and fmt(0x063288FB) == "vpsrlw xmm0, xmm0, xmm1"
    assert dis[0x063288FF].mnemonic == "vpmaxuw" and "rbx + 0x80" in dis[0x063288FF].op_str
    assert fmt(0x063288C5) == "mov esi, 0x401"  # bextr control: start 1, length 4 = the view's mip field
    assert fmt(0x063288D1) == "mov edi, 0x8b006f"  # the survey's rdi
    # no instruction of the window is a branch target (linear walk of the whole builder), no rip-relative operand
    lo, hi = 0x063263F0, 0x0632B100
    targets = []
    for i in md.disasm(read_elf(pe(lo), hi - lo + 16), lo):
        if i.mnemonic.startswith("j") or i.mnemonic == "call":
            if re.fullmatch(r"0x[0-9a-f]+", i.op_str):
                targets.append(int(i.op_str, 16))
        if i.address > hi:
            break
    assert not [t for t in targets if 0x063288E1 <= t <= 0x063288EC], "branch into the window"
    assert all(op.type != capstone.x86.X86_OP_MEM or op.mem.base != capstone.x86.X86_REG_RIP
               for a in (0x063288E0, 0x063288E4, 0x063288E8) for op in dis[a].operands)
    # stock publication: 0BF1A428 has exactly two direct stores in the ELF (the producer and the teardown)
    hits = rip_hits(elf, (G,))[G]
    stores = []
    for h in hits:
        for back in range(8, 1, -1):
            ins = next(md.disasm(read_elf(pe(h - back), 16), h - back), None)
            if ins is not None and ins.address + ins.size > h and ins.address + ins.disp_offset == h:
                m = re.search(r"rip \+ (0x[0-9a-f]+)", ins.op_str)
                if m and ins.address + ins.size + int(m.group(1), 16) == G and ins.op_str.startswith("qword ptr [rip") and ins.mnemonic == "mov":
                    stores.append(ins.address)
                break
    assert sorted(stores) == [0x0423866A, 0x064E713E], [hex(s) for s in stores]
    # in the r8 PE the producer is the native scene attachment: stock 01BC7E10/01BCA250 pair is gone, so the
    # cell holds the owner's publication (address of a vk::ImageView), not an engine view object
    assert read_r8(pe(0x04238600), 8) == bytes.fromhex("4989c7e943000000"), "r8: native attachment result -> r15"
    assert read_r8(pe(0x04238608), 0x43) == b"\x90" * 0x43, "r8: stock view creation removed"
    assert read_base(pe(0x04238636), 5) == bytes.fromhex("e8151c99fd"), "baseline keeps the stock 01BCA250 call"
    assert read_r8(pe(0x0423866A), 7) == read_elf(pe(0x0423866A), 7), "the publishing store stays stock"
    # alias export reads the same publication as a native token (04238FE2): proves the cell holds the owner's value
    assert read_r8(pe(0x04238FE2), 3) == bytes.fromhex("4889c7"), "r8: 04238FE2 hands RAX (the publication) to the alias export"
    print(f"static: window 063288E0..063288ED = rcx<-[G+8], eax<-[G+0x12], xmm0<-[[G+8]+0x38] (G = [0BF1A428] loaded at 063288BE); "
          f"rcx/rax dead after (063288F4, bextr), no branch/rip operand in the window, stores to 0BF1A428: {[hex(s) for s in stores]}; "
          "r8 PE publishes the native attachment (04238600/04238608 cut, 04238FE2 alias export)", flush=True)
    # builder-range census of stock readers of the cell: only the faulting one
    in_builder = []
    for h in hits:
        if 0x06326000 <= h <= 0x0632B000:
            in_builder.append(h)
    assert [hex(h) for h in in_builder] == ["0x63288c1"], [hex(h) for h in in_builder]
    print("static: the C08 builder (063263F0..0632B000) has exactly one reader of 0BF1A428 (the 063288BE load)", flush=True)


def survey_proof():
    if not SURVEY.exists() or not LOG.exists():
        print("survey artifacts absent: skipped", flush=True)
        return
    rows = [line.split("\t") for line in text(SURVEY).splitlines() if line.strip()]
    first = [r for r in rows if r[0] == "0x63388e8"]
    assert first and first[0][1] == "av" and first[0][6] == "c5f96e4138" and first[0][7] == "0x63288e8", first
    assert "row=180" in first[0][4]
    events = [json.loads(line.split("SURVEY ", 1)[1]) for line in text(LOG).splitlines() if line.startswith("SURVEY {")]
    e = events[0]
    assert e["seq"] == 1 and e["site"] == "0x63388e8" and not e["priorSkip"] and e["kind"] == "av"
    assert e["returns"] == ["0x6726315", "0x68d5b88", "0x68e8d2d"] and e["claim"]["index"] == 180
    r = e["registers"]
    assert int(r["rdi"], 16) == 0x8B006F and int(r["rsi"], 16) == 0x401, "values of 063288C5/063288D1 at the fault"
    # the fault address is rcx + 0x38: rcx was a small non-null non-pointer (2), not null and not uninitialised memory
    assert int(e["fault"], 16) == 0x3A and int(r["rcx"], 16) == 2 and int(r["rax"], 16) == 0
    assert (e["access"], e["code"]) == (0, "0xc0000005")
    err = ROOT / "target/ps5-menu-r8-arena-survey1.log.err"
    if err.exists():
        lines = text(err).splitlines()
        depth = [i for i, l in enumerate(lines) if "scene attachment 0x42485ff 1280x720 format 0x14 usage 0x148" in l]
        alias = [i for i, l in enumerate(lines) if "scene depth aliases share" in l]
        assert depth and alias, "the native scene depth attachment and its aliases were published before the fault"
        print(f"boot log: native scene depth 1280x720 fmt 0x14 published (log.err line {depth[0] + 1}), aliases line {alias[0] + 1}: the cell held the native publication", flush=True)
    print("survey r8-1a seq 1: AV 063288E8, rdi=8B006F rsi=401 (builder state at 063288D1), rcx=2 -> fault address 0x3A = rcx+0x38, "
          "rax=0 (= byte [G+0x12]); so [G+8] = 2 (not null)", flush=True)


# ------------------------------------------------------------------ x64 execution of the thunk
CASES = {}


def x64():
    k = C.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    k.VirtualAlloc.restype = C.c_void_p
    k.AddVectoredExceptionHandler.argtypes = C.c_ulong, C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    size = 0x1400_0000
    base = k.VirtualAlloc(None, size, 0x3000, 0x40)
    assert base
    SCENE, IAT, STUB, DATA, TRAMP, RESULT, TRAPSTUB = 0x1000_0000, 0x1010_0000, 0x1010_1000, 0x0F00_0000, 0x2E0000, 0x0F10_0000, 0x2F0000
    seen = []
    state = {"ret": 0}

    @C.CFUNCTYPE(C.c_uint64, C.c_uint64)
    def export(publication):
        seen.append(publication)
        return state["ret"]

    # SysV -> MS ABI shim for the export: rdi -> rcx, 0x28 bytes of shadow space, call, return rax
    stub = bytes.fromhex("4883ec28" "4889f9") + b"\x48\xb8" + struct.pack("<Q", C.cast(export, C.c_void_p).value) + bytes.fromhex("ffd0" "4883c428" "c3")
    C.memmove(base + STUB, stub, len(stub))
    C.c_uint64.from_address(base + IAT).value = base + STUB
    # lay the stock window, the continuation stub (stores every register) and install through the real installer
    elf = ELF.read_bytes()
    _, stock_pe = readers(elf, BASELINE.read_bytes())
    scene, patches = bytearray(), []
    inst.install_row180_c08_lanes(scene, SCENE, lambda name: IAT, lambda *p: patches.append(p), stock_pe)
    raw = bytes.fromhex(inst.WINDOW)
    C.memmove(base + pe(inst.SITE), raw, len(raw))
    C.memmove(base + SCENE, bytes(scene), len(scene))
    (site, orig, target, opcode), = patches
    C.memmove(base + site, opcode + struct.pack("<i", target - site - 5) + b"\x90" * (len(raw) - 5), len(raw))
    epilogue = bytes.fromhex("415f" "415e" "415d" "415c" "5f" "5e" "5d" "5b" "c3")
    store = bytes.fromhex(
        "498907" "49894f08" "49895710" "49897718" "49897f20" "4d894728" "4d894f30" "4d895738" "4d895f40" "49895f48" "4d896750"
        "c4c17e7f4760" "c4c17e7faf80000000" "9c58" "49894758" "b801000000")
    C.memmove(base + pe(0x063288ED), store + epilogue, len(store) + len(epilogue))
    C.memmove(base + TRAPSTUB, bytes.fromhex("b8adde0000") + epilogue, 5 + len(epilogue))

    traps = []
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @handler_type
    def handler(ptrs):
        rec, ctx = ptrs[0], ptrs[1]
        code = C.c_uint32.from_address(rec).value
        rip = C.c_uint64.from_address(ctx + 0xF8)
        if code == 0xC000001D and base + SCENE <= rip.value < base + SCENE + len(scene):
            regs = {n: C.c_uint64.from_address(ctx + o).value for n, o in (("rax", 0x78), ("rdx", 0x88), ("rbx", 0x90), ("rsi", 0xA8), ("rdi", 0xB0),
                                                                                ("r8", 0xB8), ("r9", 0xC0), ("r10", 0xC8), ("r11", 0xD0), ("r12", 0xD8), ("r15", 0xF0))}
            traps.append((rip.value - base - SCENE, regs, C.c_uint32.from_address(ctx + 0x44).value))
            rip.value = base + TRAPSTUB
            return -1
        return 0

    veh = k.AddVectoredExceptionHandler(1, handler)
    assert veh
    SENT = dict(rbx=0x1111111111111111, rdx=0x2222222222222222, rsi=0x3333333333333333, rdi=0x4444444444444444, r8=0x5555555555555555,
                r9=0x6666666666666666, r10=0x7777777777777777, r11=0x8888888888888888, r12=0x9999999999999999)

    def run(pub, obj_mip_byte=None, dims=None):
        """Execute the window with RAX = pub, sentinels everywhere else, ymm0 all ones (upper-half canary), CF=ZF=1."""
        a = TRAMP
        code = bytearray(bytes.fromhex("53" "55" "56" "57" "4154" "4155" "4156" "4157"))
        code += b"\x48\xb8" + struct.pack("<Q", pub)
        for op, name in ((b"\x48\xbb", "rbx"), (b"\x48\xba", "rdx"), (b"\x48\xbe", "rsi"), (b"\x48\xbf", "rdi"), (b"\x49\xb8", "r8"),
                         (b"\x49\xb9", "r9"), (b"\x49\xba", "r10"), (b"\x49\xbb", "r11"), (b"\x49\xbc", "r12")):
            code += op + struct.pack("<Q", SENT[name])
        code += b"\x49\xbf" + struct.pack("<Q", base + RESULT)
        code += bytes.fromhex("48b9efbeadde0badf00d")  # rcx = garbage
        code += bytes.fromhex("c5fd76c0" "c5d576ed")   # ymm0 = ymm5 = all ones
        code += bytes.fromhex("4531ed" "f9")           # xor r13d,r13d (ZF=1,PF=1) ; stc (CF=1)
        code += b"\xe9" + struct.pack("<i", pe(inst.SITE) - (a + len(code) + 5))
        C.memmove(base + a, bytes(code), len(code))
        C.memset(base + RESULT, 0, 0x100)
        before = len(traps)
        ret = C.CFUNCTYPE(C.c_uint64)(base + a)()
        out = bytes((C.c_char * 0x100).from_address(base + RESULT))
        q = lambda off: struct.unpack_from("<Q", out, off)[0]  # noqa: E731
        res = dict(ret=ret, rax=q(0), rcx=q(8), rdx=q(0x10), rsi=q(0x18), rdi=q(0x20), r8=q(0x28), r9=q(0x30), r10=q(0x38), r11=q(0x40),
                   rbx=q(0x48), r12=q(0x50), flags=q(0x58), ymm0=out[0x60:0x80], ymm5=out[0x80:0xA0], trap=traps[before:] if len(traps) > before else None)
        return res

    def check_preserved(r, extra=()):
        for n in ("rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "rbx", "r12"):
            if n not in extra:
                assert r[n] == SENT[n], (n, hex(r[n]))
        assert r["ymm5"] == b"\xff" * 32, "ymm preserved"
        assert r["flags"] & 0x45 == 0x45, hex(r["flags"])  # CF, PF, ZF kept

    # --- native answer: 1280x720, mip 0
    state["ret"] = (1 << 40) | (720 << 16) | 1280
    pub = base + DATA + 0x10  # arbitrary: the thunk passes it through, never dereferences it on the native path
    r = run(pub)
    assert seen[-1] == pub, "the export receives the value of RAX ([0BF1A428])"
    assert r["ret"] == 1 and r["trap"] is None
    assert r["rcx"] == 1280 | 720 << 16 and r["rax"] == 0, (hex(r["rcx"]), hex(r["rax"]))
    assert r["ymm0"][:4] == struct.pack("<I", 1280 | 720 << 16) and r["ymm0"][4:] == b"\0" * 28, r["ymm0"].hex()
    check_preserved(r)
    # --- mip 2: eax carries mip << 1 (bits 1..4 of the stock byte, what bextr 0x401 extracts)
    state["ret"] = (1 << 40) | (2 << 32) | (360 << 16) | 640
    r = run(pub)
    assert r["rax"] == 4 and (r["rax"] >> 1) & 0xF == 2 and r["rcx"] == 640 | 360 << 16 and r["ymm0"][:4] == struct.pack("<I", 640 | 360 << 16)
    assert r["ymm0"][4:] == b"\0" * 28
    check_preserved(r)
    # --- stock answer (0): the original three instructions run on a stock-shaped view object
    state["ret"] = 0
    backing, view = base + DATA + 0x100, base + DATA + 0x200
    C.c_uint32.from_address(backing + 0x38).value = 0x02D00500
    C.c_uint64.from_address(view + 8).value = backing
    C.c_uint8.from_address(view + 0x12).value = (1 << 5) | (3 << 1)
    r = run(view)
    assert seen[-1] == view and r["ret"] == 1 and r["trap"] is None
    assert r["rcx"] == backing and r["rax"] == (1 << 5) | (3 << 1), (hex(r["rcx"]), hex(r["rax"]))
    assert r["ymm0"][:4] == struct.pack("<I", 0x02D00500) and r["ymm0"][4:] == b"\0" * 28
    check_preserved(r)
    # --- stock replay keeps the original failure: a native-shaped pointer whose +8 is 2 faults at +0x38 exactly as in the survey
    state["ret"] = 0
    pub2 = base + DATA + 0x300
    C.c_uint64.from_address(pub2 + 8).value = 2
    faults = []

    @handler_type
    def av(ptrs):
        rec, ctx = ptrs[0], ptrs[1]
        if C.c_uint32.from_address(rec).value == 0xC0000005 and base + SCENE <= C.c_uint64.from_address(ctx + 0xF8).value < base + SCENE + len(scene):  # the replay runs inside the thunk
            faults.append(C.c_uint64.from_address(rec + 0x28).value)  # ExceptionInformation[1] = fault address
            C.c_uint64.from_address(ctx + 0xF8).value = base + TRAPSTUB
            return -1
        return 0

    veh2 = k.AddVectoredExceptionHandler(1, av)
    r = run(pub2)
    k.RemoveVectoredExceptionHandler(veh2)
    assert faults == [0x3A] and r["ret"] == 0xDEAD, (faults, r["ret"])
    # --- refusal: ud2 with everything restored
    state["ret"] = 0xFFFF_FFFF_FFFF_FFFF
    r = run(pub)
    assert r["ret"] == 0xDEAD and r["trap"] and len(traps) == 1
    off, regs, eflags = r["trap"][0]
    for n in ("rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "rbx", "r12"):
        assert regs[n] == SENT[n], n
    assert regs["rax"] == pub and eflags & 0x45 == 0x45, (hex(regs["rax"]), hex(eflags))
    print(f"x64 thunk ({len(scene)} bytes, real installer output): native answer -> rcx=w|h<<16, eax=mip<<1, xmm0 dword, upper zero; "
          "stock 0 -> the original instructions on a stock view; stock pointer with [+8]=2 still faults at +0x38; -1 -> ud2 at the "
          f"reject label (thunk +{off:#x}) with RAX/RDX/RSI/RDI/R8-R11/RBX/R12/flags restored; YMM5 and flags preserved", flush=True)
    k.RemoveVectoredExceptionHandler(veh)


# ------------------------------------------------------------------ scratch attach
def scratch_attach():
    source = (ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
    call = "    install_row180_c08_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)"
    assert source.count(call) == 1
    source = source.replace(call, call + "\n    install_row180_c08_lanes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)")
    imp = "from installers.sched.attach_ps5_row180_c08_readers import install_row180_c08_readers"
    assert source.count(imp) == 1
    source = source.replace(imp, imp + "\nfrom attach_ps5_row180_c08_lanes import EXPORTS as ROW180_C08_LANES, install_row180_c08_lanes")
    tail = "+ SCENE_RETIRE + TERRAIN_COPY + TERRAIN_COMPUTE\n    )"
    assert source.count(tail) == 1
    source = source.replace(tail, "+ SCENE_RETIRE + TERRAIN_COPY + TERRAIN_COMPUTE + ROW180_C08_LANES\n    )")
    OUT.mkdir(exist_ok=True)
    script = OUT / "attach_ps5_arena_c08_lanes.py"
    script.write_text(source, encoding="utf-8")
    staged = OUT / "retail-c08-lanes.exe"
    staged.unlink(missing_ok=True)
    subprocess.run(["py", "-3.12", str(script), str(BASELINE), str(staged)], cwd=ROOT, check=True, env={**os.environ, "PYTHONPATH": str(HERE)})
    data = staged.read_bytes()
    assert data.count(b"skylinevice_row180_c08_depth_extent\0") == 1, "one import name"
    _, read_pe = readers(ELF.read_bytes(), data)
    got = read_pe(pe(inst.SITE), 13)
    assert got[0] == 0xE9 and got[5:] == b"\x90" * 8, got.hex()
    target = pe(inst.SITE) + 5 + struct.unpack("<i", got[1:5])[0]
    thunk = read_pe(target, 0x500)
    assert bytes.fromhex(inst.SPILL_R11 + "498b7b40") in thunk and b"\x0f\x0b" in thunk and bytes.fromhex(inst.WINDOW) in thunk
    for elf, raw in inst.ANCHORS:
        assert read_pe(pe(elf), len(bytes.fromhex(raw))) == bytes.fromhex(raw), hex(elf)
    staged.unlink()
    script.unlink()
    print("full integrated scratch attach (installer after c08 readers, export name appended last): exit 0; "
          "JMP read back at 063288E0 with its thunk, one new import, anchors stock", flush=True)


def cargo_tests():
    crate = OUT / "crate"
    assert (crate / "src/sched/startup_row180_c08_lanes.rs").exists(), "snapshot crate missing (see handoff)"
    env = {**os.environ, "CARGO_BUILD_JOBS": "2", "CMAKE_BUILD_PARALLEL_LEVEL": "1", "CARGO_TARGET_DIR": str(OUT / "target")}
    run = subprocess.run(["cargo", "test", "--locked", "--manifest-path", str(crate / "Cargo.toml"), "row180_c08_lanes", "--", "--test-threads=1", "--nocapture"],
                         cwd=ROOT, env=env, capture_output=True, text=True)
    print(run.stdout[-1500:] + run.stderr[-1500:], flush=True)
    assert run.returncode == 0 and "3 passed" in run.stdout


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--attach", action="store_true")
    ap.add_argument("--cargo", action="store_true")
    ap.add_argument("--no-survey", action="store_true")
    args = ap.parse_args()
    preflight()
    static_proof()
    if not args.no_survey:
        survey_proof()
    x64()
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
    print("PASS", flush=True)
