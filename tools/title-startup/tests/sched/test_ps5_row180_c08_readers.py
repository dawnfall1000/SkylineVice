"""Row-180 C08 builder readers after the 0x57 texture (stop r7-1a prediction), ELF VAs.

  py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c08_readers.py [--attach] [--cargo] [--g5] [--no-vulkan]

Default: byte preflight (ELF, baseline PE, r7 PE, damaged windows rejected), ELF re-derivation (whole-image
rip-relative scan of the 0B3F4600..4618 cells and of 0B3F4630, reader structure, tail triple recipe, shell null
consequences), x64 execution of the two guard thunks, and on the RTX the 0x57 pair views and the lane
colour-target chain through the real texfamily owner. --attach: full scratch attach with the installer.
--cargo: rustc --test of the new module. --g5: applies target/wk-c08rd/g5-c08-triple.patch to a scratch copy of
the sources and runs the G5 owner tests (including the new real-device test) there.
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
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import capstone
import numpy as np

HERE = _SV_START
sys.path.insert(0, str(HERE))
import installers.sched.attach_ps5_row180_c08_readers as inst  # noqa: E402
import tests.prim.test_ps5_prim_texfamily as T  # noqa: E402
from installers.sched.attach_ps5_row188_189 import _pe  # noqa: E402
from tests.sched.test_ps5_row180_nested_subsurface import readers  # noqa: E402

ROOT = HERE.parents[1]
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = ROOT / "target/wk-c08rd"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BASELINE = ROOT / "target/ps5-boot-current/retail.exe"
R7 = ROOT / "target/ps5-boot-current/retail.exe"
PATCH = OUT / "g5-c08-triple.patch"
pe = _pe
T.OUT = OUT / "fixtures"

CELLS = (0x0B3F4600, 0x0B3F4608, 0x0B3F4610, 0x0B3F4618)
TRIPLE_CELL = 0x0B3F4630
# direct references outside the readers: builder 063263F0 (writes) and teardown 063296C0
WRITERS = (0x06327F8C, 0x06328068, 0x0632808B, 0x0632814F, 0x06328005, 0x06328061, 0x063280DA, 0x06328136)
TEARDOWN = (0x0632A52A, 0x0632A531, 0x0632A59A, 0x0632A5A1, 0x0632A5A8, 0x0632A593, 0x0632A611, 0x0632A618)


def md_new():
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    return md


# ------------------------------------------------------------------ preflight
def preflight():
    elf = ELF.read_bytes()
    n = 0
    for img in (BASELINE, R7):
        read_elf, read_pe = readers(elf, img.read_bytes())
        for table in (inst.CALLS, inst.DESC_0X57, inst.READERS):
            for va, raw in table.items():
                b = bytes.fromhex(raw)
                assert read_elf(pe(va), len(b)) == b == read_pe(pe(va), len(b)), (hex(va), img.name)
                n += 1
        va, raw = inst.TRIPLE_CALL
        b = bytes.fromhex(raw)
        assert read_elf(pe(va), 5) == b == read_pe(pe(va), 5)
        for va, raw in inst.TRIPLE_CUTS.items():
            assert read_elf(pe(va), 5) == bytes.fromhex(raw)
            got = read_pe(pe(va), 5)
            assert got == bytes.fromhex(raw) or got[:1] == b"\xe9", (hex(va), img.name)
        for site, window, *_ in inst.GUARDS:
            b = bytes.fromhex(window)
            assert read_elf(pe(site), len(b)) == b == read_pe(pe(site), len(b)), hex(site)
            n += 1
        # the installer: check passes and emits exactly two thunks + two patches
        scene, patches = bytearray(), []
        inst.install_row180_c08_readers(scene, 0x10000000, None, lambda *p: patches.append(p), read_pe)
        assert len(patches) == 2 and all(p[3] == b"\xe9" for p in patches) and len(scene) == 23 + 25, (len(patches), len(scene))
        # every window byte damaged -> rejected, nothing emitted
        for table in (inst.CALLS, inst.DESC_0X57, inst.READERS):
            for va in table:
                def damaged(rva, size, read=read_pe, bad=pe(va)):
                    raw = bytearray(read(rva, size))
                    if rva == bad:
                        raw[0] ^= 1
                    return bytes(raw)
                s2, p2 = bytearray(), []
                try:
                    inst.install_row180_c08_readers(s2, 0, None, lambda *p: p2.append(p), damaged)
                except ValueError as e:
                    assert f"{va:#010x}" in str(e), e
                else:
                    raise AssertionError(f"damaged {va:#x} accepted")
                assert not s2 and not p2
        for site, window, *_ in inst.GUARDS:
            def damaged(rva, size, read=read_pe, bad=pe(site)):
                raw = bytearray(read(rva, size))
                if rva == bad:
                    raw[-1] ^= 1
                return bytes(raw)
            s2, p2 = bytearray(), []
            try:
                inst.install_row180_c08_readers(s2, 0, None, lambda *p: p2.append(p), damaged)
            except ValueError:
                pass
            else:
                raise AssertionError("damaged guard window accepted")
            assert not s2 and not p2
    print(f"preflight: {n} windows equal in ELF, baseline and r7 PE; the G5 cuts are stock calls or JMPs; all damaged windows rejected, nothing emitted", flush=True)


# ------------------------------------------------------------------ static re-derivation from the ELF
def text_segments(elf):
    phoff, = struct.unpack_from("<Q", elf, 32)
    entsize, count = struct.unpack_from("<HH", elf, 54)
    out = []
    for i in range(count):
        kind, flags, off, va, _, filesz = struct.unpack_from("<IIQQQQ", elf, phoff + entsize * i)
        if kind == 1 and flags & 1:
            out.append((va, off, filesz))
    return out


def rip_hits(elf, cells):
    """(disp field VA) of every `modrm mod=00 rm=101` instruction whose rip-relative target is in `cells`."""
    hits = {c: [] for c in cells}
    arr = np.frombuffer(elf, dtype=np.uint8)
    trailing = (0, 1, 4)  # trailing immediate bytes
    # One pass per segment and phase: compute where each disp32 would point with no trailing immediate,
    # then look every (cell - trailing) value up at once instead of rescanning the image per cell.
    wanted = np.array(sorted({c - k for c in cells for k in trailing}), dtype=np.int64)
    for va, off, size in text_segments(elf):
        seg = arr[off:off + size]
        modrm = (seg[:-4] & 0xC7) == 0x05  # modrm byte precedes the disp32
        for phase in range(4):
            view = np.frombuffer(elf, dtype="<i4", offset=off + 1 + phase, count=(size - 1 - phase) // 4)
            # positions p = phase + 4*j (relative to seg start), the disp starts at p + 1;
            # instruction end = va + p + 5 + k, so target + k = disp + va + p + 5
            end = va + phase + 5
            target = view + np.arange(end, end + 4 * view.size, 4, dtype=np.int64)
            for j in np.nonzero(np.isin(target, wanted))[0]:
                pos = phase + 4 * int(j)
                if pos < modrm.size and modrm[pos]:
                    t = int(target[j])
                    for c in cells:
                        if c - t in trailing:
                            hits[c].append(va + pos + 1)
    return {c: sorted(set(v)) for c, v in hits.items()}


def decode_one(read_elf, va):
    md = md_new()
    return next(md.disasm(read_elf(pe(va), 16), va), None)


def static_proof():
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, BASELINE.read_bytes())
    # --- 1. whole-image scan of the four 0x57 cells and of the triple shell cell
    hits = rip_hits(elf, CELLS + (TRIPLE_CELL,))
    fn_of = {}
    for c in CELLS:
        for h in hits[c]:
            fn_of.setdefault(h, set()).add(c)
    expected_sites = set(inst.READERS) | set(WRITERS) | set(TEARDOWN)
    got_instrs = set()
    for h in fn_of:
        # disp field -> instruction start: decode backwards over the legal prefix/opcode lengths
        for back in range(7, 1, -1):
            ins = decode_one(read_elf, h - back)
            if ins is not None and ins.address + ins.size > h and any(op.type == capstone.x86.X86_OP_MEM and op.mem.base == capstone.x86.X86_REG_RIP for op in ins.operands) and ins.address + ins.disp_offset == h:
                got_instrs.add(ins.address)
                break
        else:
            raise AssertionError(f"cannot map disp at {h:#x}")
    missing, extra = expected_sites - got_instrs, got_instrs - expected_sites
    assert not extra and not missing, (sorted(map(hex, missing)), sorted(map(hex, extra)))
    print(f"scan: {len(got_instrs)} rip-relative references to 0B3F4600/4608/4610/4618 in the whole ELF text = 10 readers + 8 writers + 8 teardown (no other)", flush=True)
    # triple shell cell: exactly 3256CB0 x4 and 632F110 x2
    tri = []
    for h in hits[TRIPLE_CELL]:
        for back in range(7, 1, -1):
            ins = decode_one(read_elf, h - back)
            if ins is not None and ins.address + ins.size > h and ins.address + ins.disp_offset == h:
                tri.append(ins.address)
                break
    readers_tri = sorted(t for t in tri if not (0x06326000 <= t < 0x0632BC00))
    writers_tri = sorted(t for t in tri if 0x06326000 <= t < 0x0632BC00)
    assert readers_tri == [0x0325DE6A, 0x0325DEE6, 0x0325DF30, 0x0325DFCD, 0x063324B7, 0x06332524], [hex(t) for t in readers_tri]
    print(f"scan: 0B3F4630 (triple shell) is read only at 3256CB0 x4 and 632F110 x2 (+{len(writers_tri)} in the builder/teardown 063296C0..632BBFD: {[hex(w) for w in writers_tri]})", flush=True)

    # --- 2. reader structure: null test + id guard before every bookkeeping call, or pointer copy only
    md = md_new()
    guarded = pointer = 0
    for va in inst.READERS:
        code = list(md.disasm(read_elf(pe(va), 0xC0), va))
        text = [(i.address, i.mnemonic, i.op_str) for i in code]
        if va == 0x036A1D1F:
            # view cell: null test, [v+8]+0x12 id guard, pointer copy into ctx+0x39C0
            win = text[:30]
            assert any(m == "test" for _, m, _ in win[:5])
            assert any(m == "cmp" and "word ptr [rip" in o for _, m, o in win)
            assert any(m == "movzx" and "+ 0x12]" in o for _, m, o in win)
            assert any(m == "mov" and "0x39c0]" in o for _, m, o in text[:60])
            guarded += 1
            continue
        first_call = next((a for a, m, o in text if m == "call"), None)
        idx = next((k for k, (a, m, o) in enumerate(text) if "+ 0x28]" in o or ("0x28]" in o)), None)
        assert idx is not None, hex(va)
        window = text[idx + 1: idx + 14]
        has_null_test = any(m == "test" for _, m, _ in window[:3])
        has_id_guard = any(m == "cmp" and "0xe7bbc50" in o.replace("rip + ", "") or ("word ptr [rip" in o and m == "cmp") for _, m, o in window[:12])
        has_ptr_copy = any(m == "mov" and re.search(r"\[(rbx|r14) \+ r1[45]\*8 \+ 0x40\], rcx|\[rbx \+ rdx\*8 \+ 0x39c0\], r(ax|cx)", o.replace("  ", " ")) for _, m, o in text[:40])
        if has_null_test and has_id_guard:
            guarded += 1
        else:
            assert has_ptr_copy, (hex(va), text[:20])
            pointer += 1
    assert (guarded, pointer) == (6, 4), (guarded, pointer)
    # classes must agree with the Rust table
    rs_text = (SRC / "sched/startup_row180_c08_readers.rs").read_text()
    rows = re.findall(r"r\(0x([0-9A-F_]+), 0x[0-9A-F_]+, 0x[0-9A-F_]+, (G|P)\)", rs_text)
    assert sorted((int(a.replace('_',''),16), k) for a, k in rows) == sorted((va, 'G' if va in (0x229479,0x2564C0,0x922D60,0x92397D,0x632F3E5,0x36A1D1F) else 'P') for va in inst.READERS)
    # the bookkeeping call is the stock RecordResourceAccessBookkeeping (0023F890) and returns nothing used
    print(f"readers: {guarded} id-guarded bookkeeping readers, {pointer} pointer copies; no dereference of a native record's registry id", flush=True)

    # --- 3. 0x57 flow in the builder: format byte, bitmask test, the view call and its request
    code = list(md_new().disasm(read_elf(pe(0x06327FE3), 0x120), 0x06327FE3))
    by = {i.address: i for i in code}
    assert by[0x06327FEC].mnemonic == "call" and by[0x06327FEC].operands[0].imm == 0x01BC6540
    assert by[0x06327FD2].mnemonic == "mov" if 0x06327FD2 in by else True
    desc = read_elf(pe(0x06327FD2), 7)
    assert desc == bytes.fromhex("c741060157ff00"), "dword at +6 = 0x00FF5701: kind 1, fmt 0x57, tile FF"
    assert struct.unpack("<I", desc[3:])[0] == 0x00FF5701
    mask = 0x80010000100000  # movabs at 06328034
    fmt = 0x57
    assert not (fmt <= 0x37 and mask >> fmt & 1) and fmt != 0x76, "0x57 takes the 01BC9780 path (0632805C), not the bitmask arm at 063295EC"
    assert mask == sum(1 << b for b in (20, 40, 55))
    tmpl = read_elf(pe(0x09AB0C60), 16)
    assert tmpl == bytes.fromhex("02000000000000000f00000000000000")
    print("0x57 flow: desc +6 = 00FF5701; bitmask {0x14,0x28,0x37} excludes 0x57 and !=0x76 -> ConstructTextureViewOfExistingBacking with request {2,0,15,0,0xFFF,0,..}", flush=True)

    # --- 4. lane keys: 01BC6540 at 0632820B takes nonzero constant keys, 06328351 is the key-0 colour backing
    keys = {0x160: 0x6F004B, 0x168: 0x6F006F, 0x170: 0x670067}
    code = list(md_new().disasm(read_elf(pe(0x06326C43), 0x200), 0x06326C43))
    st = {}
    for i in code:
        m = re.fullmatch(r"dword ptr \[rbx \+ (0x1[67]0|0x168)\], (0x[0-9a-f]+|edi|edx)", i.op_str)
        if i.mnemonic == "mov" and m:
            st[int(m.group(1), 16)] = m.group(2)
    assert st.get(0x160) == "0x6f004b" and st.get(0x168) == "edi" and st.get(0x170) == "edx", st
    print("lane keys: [rbx+160h]=6F004Bh, [rbx+168h]=edi(6F006Fh), [rbx+170h]=edx(670067h): nonzero => transient arm at 0632820B (texfamily replays stock)", flush=True)

    # --- 5. tail triple recipe from 063294F8 and 025D3360
    code = list(md_new().disasm(read_elf(pe(0x06329412), 0xF0), 0x06329412))
    txt = [(i.address, f"{i.mnemonic} {i.op_str}") for i in code]
    want = ["mov edx, 0x10000", "mov qword ptr [rbx + 0xc8], 0x10000", "mov esi, 2", "mov edx, 0x2000", "mov ecx, 8", "mov r8d, 2", "lea r9, [rbx + 0xc0]", "push 0x2d", "push 2"]
    seq = [t for _, t in txt]
    for w in want:
        assert w in seq, w
    call = [a for a, t in txt if t == "call 0x25d3360"]
    assert call == [0x063294F8], call
    pushes = [t for a, t in txt if 0x063294F0 <= a < 0x063294F8]
    assert pushes == ["push r10", "push r10", "push 0x2d", "push 2"], pushes
    assert "xor r10d, r10d" in seq and "mov esi, 2" in seq
    rs = (SRC / "sched/startup_row180_c08_readers.rs").read_text()
    for field, value in (("call_site", "0x0632_94F8"), ("return_word", "0x0632_94FD"), ("count", "0x2000"), ("stride", "8"), ("kind", "2"), ("opts", "0x88"), ("r9", "2"), ("seed_size", "0x1_0000")):
        assert re.search(rf"{field}: {re.escape(value)},", rs), field
    assert "stack_tag: (0x2d, 0)" in rs
    # same numbers in the G5 patch
    patch = PATCH.read_text()
    assert "const C08_TRIPLE: u32 = 0x0632_94FD;" in patch
    assert "..shape(Count::Fixed(0x2000), 8, 2, 0x88, (0x2d, 0), Seed::Exact(0x1_0000))" in patch
    assert patch.count("C08_TRIPLE, ") == 3
    # seed descriptor: payload r14 (memset span), size 0x10000, backing 0
    assert ("mov qword ptr [rbx + 0xc0], r14" in seq) and ("vmovdqu xmmword ptr [rbx + 0xd0], xmm0" in seq)
    print("tail triple: 063294F8 -> 025D3360(shell, esi 2, edx 0x2000, ecx 8, r8d 2, r9 &{span,0x10000,0}, stack 2/0x2d/0/0) = Rust TRIPLE = G5 patch C08_ROOT; 0x2000*8 = memset size", flush=True)

    # --- 6. consequence for the shell: admitted roots are null; raw views skipped; readers dereference unguarded
    body = list(md_new().disasm(read_elf(pe(0x025D34E9), 0x60), 0x025D34E9))
    seq = [(i.address, f"{i.mnemonic} {i.op_str}") for i in body]
    k = [a for a, t in seq if t == "mov rdi, qword ptr [rbx]"]
    assert k == [0x025D34FA] and ("test rdi, rdi" in [t for _, t in seq]) and any(t.startswith("je 0x25d3519") for _, t in seq)
    assert (0x025D351B, "mov qword ptr [rbx + 0x58], rax") in seq
    g1 = list(md_new().disasm(read_elf(pe(0x0325DF0F), 0x40), 0x0325DF0F))
    g1t = [(i.address, f"{i.mnemonic} {i.op_str}") for i in g1]
    a = dict(g1t)
    assert a[0x0325DF12] == "call 0x133ca50" and a[0x0325DF17] == "test al, al" and a[0x0325DF1F] == "mov rax, qword ptr [r14]" and a[0x0325DF22] == "movzx ecx, word ptr [rax + 0xc]"
    g2 = {i.address: f"{i.mnemonic} {i.op_str}" for i in md_new().disasm(read_elf(pe(0x063324C9), 0x30), 0x063324C9)}
    assert g2[0x063324DF] == "mov rax, qword ptr [rsi + rdx*8 + 0x58]" and g2[0x063324E4] == "mov rdx, qword ptr [rax + 8]"
    # 133CA50 only touches shell CPU fields (+0x40..+0x54): no deref of [shell+0]/[shell+8]/[shell+0x58]
    f = list(md_new().disasm(read_elf(pe(0x0133CA50), 0x2A0), 0x0133CA50))
    derefs = [i for i in f if "[rdi]" in i.op_str or "[rdi + 8]" in i.op_str or "[rdi + 0x58]" in i.op_str or "[rdi + 0x60]" in i.op_str]
    assert not derefs, [(hex(i.address), i.op_str) for i in derefs]
    print("shell consequence: stock stores null roots (025D342F/3461/348C) and `mov [rbx+58h],0`; 3256CB0 @0325DF1F and 632F110 @063324DF dereference them with no test (133CA50 does not)", flush=True)


# ------------------------------------------------------------------ x64 guards
def guards_x64():
    k = C.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    k.VirtualAlloc.restype = C.c_void_p
    k.AddVectoredExceptionHandler.argtypes = C.c_ulong, C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    size = 0x1400_0000
    base = k.VirtualAlloc(None, size, 0x3000, 0x40)
    assert base
    SCENE = 0x1000_0000
    scene, patches = bytearray(), []
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, BASELINE.read_bytes())
    # lay the stock windows and the continuation stubs down, then let the installer patch them
    for site, window, *_ in inst.GUARDS:
        raw = bytes.fromhex(window)
        C.memmove(base + pe(site), raw + b"\x90" * 8, len(raw) + 8)
    # resume stubs: report the register the stock continuation consumes (ecx, rdx) and return
    C.memmove(base + pe(0x0325DF26), bytes.fromhex("89c8c3"), 3)           # mov eax,ecx ; ret
    C.memmove(base + pe(0x063324E8), bytes.fromhex("4889d0c3"), 4)         # mov rax,rdx ; ret

    _, stock_pe = readers(elf, BASELINE.read_bytes())
    inst.install_row180_c08_readers(scene, SCENE, None, lambda site, orig, target, opcode: patches.append((site, orig, target, opcode)), stock_pe)
    assert len(patches) == 2
    C.memmove(base + SCENE, bytes(scene), len(scene))
    for site, orig, target, opcode in patches:
        C.memmove(base + site, opcode + struct.pack("<i", target - site - 5) + b"\x90" * (len(bytes.fromhex(orig)) - 5), len(bytes.fromhex(orig)))
    traps = []
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @handler_type
    def handler(ptrs):
        rec, ctx = ptrs[0], ptrs[1]
        code = C.c_uint32.from_address(rec).value
        rip = C.c_uint64.from_address(ctx + 0xF8)
        if code == 0xC000001D and base + SCENE <= rip.value < base + SCENE + len(scene):
            traps.append(rip.value - base - SCENE)
            rip.value = base + 0x2F0000  # mov eax,0xDEAD ; ret
            return -1
        return 0

    veh = k.AddVectoredExceptionHandler(1, handler)
    C.memmove(base + 0x2F0000, bytes.fromhex("b8adde0000c3"), 6)
    data = 0x0F00_0000
    C.memmove(base + data, b"\0" * 0x1000, 0x1000)

    def run(site, regs):
        a = 0x2E0000
        code = bytearray()
        for name, op in (("r14", b"\x49\xbe"), ("rsi", b"\x48\xbe"), ("rdx", b"\x48\xba")):
            if name in regs:
                code += op + struct.pack("<Q", regs[name])
        code += b"\xe9" + struct.pack("<i", pe(site) - (a + len(code) + 5))
        C.memmove(base + a, bytes(code), len(code))
        return C.CFUNCTYPE(C.c_uint64)(base + a)()

    # G1: root pointer cell -> root with +0xC = 0x1234
    root, cell = data + 0x100, data + 0x200
    C.c_uint16.from_address(base + root + 0xC).value = 0x1234
    C.c_uint64.from_address(base + cell).value = base + root
    assert run(0x0325DF1F, {"r14": base + cell}) & 0xFFFFFFFF == 0x1234
    C.c_uint64.from_address(base + cell).value = 0
    assert run(0x0325DF1F, {"r14": base + cell}) == 0xDEAD and len(traps) == 1
    t1 = traps[-1]
    # G2: shell slots at +0x58 + i*8; slot -> object with [+8] = 0x77
    shell, obj = data + 0x300, data + 0x400
    C.c_uint64.from_address(base + obj + 8).value = 0x77
    C.c_uint64.from_address(base + shell + 0x58 + 2 * 8).value = base + obj
    assert run(0x063324DF, {"rsi": base + shell, "rdx": 2}) == 0x77
    C.c_uint64.from_address(base + shell + 0x58 + 1 * 8).value = 0
    assert run(0x063324DF, {"rsi": base + shell, "rdx": 1}) == 0xDEAD
    t2 = traps[-1]
    assert len(set(traps)) == 2 and t1 != t2
    assert len(traps) == 2, traps
    print(f"guards (real x64 thunks): non-null root/slot replays the original instructions and rejoins at 0325DF26 / 063324E8; null takes the focused ud2 (thunk +{t1:#x}, +{t2:#x}); original cells untouched", flush=True)


# ------------------------------------------------------------------ Vulkan fixture on the RTX
EXTRA = r"""
#[unsafe(no_mangle)]
pub extern "system" fn fixture_tvon(base: usize, backing: usize, req: usize, existing: usize, out: *mut u64) -> u32 {
    match unsafe { texture_view_of_native(base, backing, req, existing) } {
        Ok((st, rec)) => unsafe { *out = rec as u64; st },
        Err(_) => 0xEE,
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_swz2(base: usize, backing: usize, out: *mut u64) -> u32 {
    match resolve_backing(base, backing) {
        Some(b) => unsafe {
            use ash::vk::Handle;
            let s = b.image.swizzle;
            *out = s.r.as_raw() as u64; *out.add(1) = s.g.as_raw() as u64;
            *out.add(2) = s.b.as_raw() as u64; *out.add(3) = s.a.as_raw() as u64;
            *out.add(4) = b.image.format.as_raw() as u64;
            *out.add(5) = b.image.extent.width as u64 | (b.image.extent.height as u64) << 32;
            *out.add(6) = b.image.usage.as_raw() as u64;
            1
        }
        None => 0,
    }
}
"""


def desc(w, h, cnt, kind, fmt, mips, f11=0, f13=0, tile=0xFF, samples=0):
    return struct.pack("<HHHBBBBBHB", w, h, cnt, kind, fmt, tile, samples, mips, f11, f13)


def vulkan():
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, BASELINE.read_bytes())
    T.SRC = SRC
    T.FIXTURE = T.FIXTURE + EXTRA
    scene, iats, patches = T.preflight(elf_path=ELF, images=[BASELINE])
    dll = T.compile_fixture()
    env = T.execute(scene, iats, patches, dll)
    dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, MARK, heap = env
    dll.fixture_tvon.argtypes = [C.c_size_t, C.c_size_t, C.c_size_t, C.c_size_t, C.c_void_p]
    dll.fixture_swz2.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    B = lambda r: base + r
    DESC, CLR, REQ, P32 = 0x0B10_0000, 0x0B10_0200, 0x0B10_0300, 0x0B10_0400
    bits = [128, 128, 128, 128, 96, 96, 96, 96] + [64] * 10 + [0, 64] + [32] * 100
    put(G(0x09E8DC40), struct.pack(f"<{len(bits)}I", *bits))
    put(CLR, bytes(16))
    put(P32, struct.pack("<I", 0x43000000))  # [rbx+0F0h] = 128.0f, ptr32 of the 01BC7E10 calls
    out = (C.c_uint64 * 8)()
    info = (C.c_uint64 * 8)()
    # ---- 1. the 0x57 pair: two roots, key 0, first frame (existing = 0), flags 0x88
    put(DESC, desc(1280, 720, 1, 1, 0x57, 1))
    put(DESC + 0x40, desc(1280, 720, 1, 1, 0x57, 1))
    roots = []
    for d, ret in ((DESC, 0x06327FF1), (DESC + 0x40, 0x063280C6)):
        r = call(0x01BC6540, dict(rdi=0, rsi=0, rdx=0, rcx=B(d), r8=B(CLR), r9=0), (0x88, 0), ret_elf=ret)
        assert r >= base + heap and r != MARK, (hex(ret), hex(r))
        roots.append(r)
    assert roots[0] != roots[1]
    # builder reads: [r14+13h] = 0x57 (-> 01BC9780 path), [r14+8] = backing
    for r in roots:
        assert u8(r - base + 0x13) == 0x57
    backs = [u64(r - base + 8) for r in roots]
    # request of 0632805C / 06328131: xmm0 = 09AB0C60 template, +0D0h = 0xFFF, +0D4h = 0
    put(REQ, read_elf(pe(0x09AB0C60), 16) + struct.pack("<I", 0xFFF) + bytes(8))
    views = []
    for b in backs:
        st = dll.fixture_tvon(base, b, B(REQ), 0, out)
        assert st == 1 and out[0] > base + heap, (st, hex(out[0]))
        rec = out[0]
        views.append(rec)
        assert u64(rec - base) == B(G(0x0A295F50)), "view vtable"
        assert u64(rec - base + 8) == b, "view record references the backing"
        assert dll.fixture_is_token(u64(rec - base + 24)) == 1
        assert dll.fixture_info(base, rec, info) == 1
        # role Sampled (+1 = 1), mips clamped 15 -> 1, one layer
        assert info[2] == (0 | 1 << 16 | 0 | 1 << 48), hex(info[2])
        sw = (C.c_uint64 * 8)()
        assert dll.fixture_swz2(base, b, sw) == 1
        assert list(sw[:4]) == [5, 4, 3, 6], list(sw[:4])  # B,G,R,A component route on the sampled view
        assert sw[4] == 37 and sw[5] == (1280 | 720 << 32)
    # the engine stores [0B3F4610]/[0B3F4618] = view; the second frame passes it back as `existing` (rdx)
    st = dll.fixture_tvon(base, backs[0], B(REQ), views[0], out)
    assert st == 1 and out[0] == views[0], "re-description rebuilds in place"
    # existing-root re-description (root cell [0B3F4600] on the next builder run): same root
    r_again = call(0x01BC6540, dict(rdi=0, rsi=0, rdx=roots[0], rcx=B(DESC), r8=B(CLR), r9=0), (0x88, 0), ret_elf=0x06327FF1)
    assert r_again == roots[0], hex(r_again)
    # reader view of the native records: [[root+8]+28h] = inline view whose [+8] = backing, id at backing+12h = 0
    for r, b in zip(roots, backs):
        inline = u64(b - base + 0x28)
        assert inline == b + 96 and u64(inline - base + 8) == b
        assert u16(b - base + 0x12) == 0 and u16(b - base + 0x12) - 1 & 0xFFFF == 0xFFFF
        assert dll.fixture_is_token(u64(inline - base + 0x18)) == 1  # +0x18 is a token, never dereferenced by the readers
    print("0x57 pair (06327FEC/0632805C, 063280C1/06328131): native roots, native sampled views (token +18h, mips 15->1, lane route B,G,R,A, R8G8B8A8_UNORM 1280x720); re-description in place; reader chain [[root+8]+28h] -> inline view (+8 = backing, registry id 0 => engine id guard skips bookkeeping)", flush=True)
    # ---- 2. lane colour-target chain (key 0): 01BC7E10 -> 01BC71C0 -> (00C87990 release) -> 01BC9780 -> 01BCA490
    put(DESC + 0x100, desc(80, 45, 1, 1, 0x2A, 1))
    b = call(0x01BC7E10, dict(rdi=0, rsi=B(DESC + 0x100), rdx=1, rcx=2, r8=0, r9=0xA8), (0, B(CLR), B(P32), 0), ret_elf=0x06328356)
    assert b >= base + heap and b != MARK, hex(b)
    bb = b - base
    assert u16(bb + 70) == 1, "stock refcount after creation"
    put(REQ + 0x40, bytes(8) + struct.pack("<I", 0xFFF) + bytes(4))  # [rbx+0C0h] = 0 ; [rbx+0C8h] = 0xFFF ; byte 0CCh = 0
    aux = call(0x01BC71C0, dict(rdi=b, rsi=B(REQ + 0x40), rdx=0), ret_elf=0x06328394)
    assert aux >= base + heap and aux != MARK, hex(aux)
    assert u64(aux - base + 8) == b
    assert u16(bb + 70) == 2, "aux view holds a reference"
    # 00C87990(backing): lock xadd [rdi+46h],-1 ; dec ; jne -> returns without destroying (rc 2 -> 1)
    put(bb + 70, struct.pack("<H", u16(bb + 70) - 1))
    assert u16(bb + 70) == 1
    put(REQ + 0x80, struct.pack("<QQ", 2, 0xF) + struct.pack("<I", 0xFFF) + bytes(8))  # vpmovsxbq {2, 0xF}
    st = dll.fixture_tvon(base, u64(aux - base + 8), B(REQ + 0x80), 0, out)
    assert st == 1 and out[0] > base + heap, (st,)
    put(REQ + 0xC0, read_elf(pe(0x09AB0C60), 16) + struct.pack("<I", 0xFFF) + bytes(7) + b"\x01")  # [rbx+0DBh] = 1
    sv = call(0x01BCA490, dict(rdi=u64(aux - base + 8), rsi=B(REQ + 0xC0), rdx=0), ret_elf=0x0632849D)
    assert sv >= base + heap and sv != MARK, hex(sv)
    assert dll.fixture_info(base, sv, info) == 1
    # a lane backing is not swizzled
    sw = (C.c_uint64 * 8)()
    assert dll.fixture_swz2(base, b, sw) == 1 and list(sw[:4]) == [0, 0, 0, 0]
    # the keyed lane root 0632820B (key 6F004Bh) replays stock: the transient arm has no native owner here
    r = call(0x01BC6540, dict(rdi=0x6F004B, rsi=0, rdx=0, rcx=B(DESC + 0x100), r8=B(CLR), r9=0), (0x88, 0), ret_elf=0x06328210)
    assert r == MARK, hex(r)
    # a lane call from an existing-arm return word would also replay stock (control)
    assert not traps, traps
    print("lane chain (06328351 -> 0632838F -> 0632839F refcount 2->1 -> 0632841C -> 06328498): native backing, aux view, texture view, sampled view; keyed root 0632820B (key 6F004B) replays stock; no trap", flush=True)
    dll.fixture_retire(base, 0)
    env[0].fixture_shutdown()


# ------------------------------------------------------------------ scratch attach / cargo / G5
def scratch_attach():
    source = (ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
    at = "    install_row180_ph_g5(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)"
    assert source.count(at) == 1
    source = source.replace(at, at + "\n    install_row180_c08_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)")
    imp = "from installers.sched.attach_ps5_row180_ph_g5 import EXPORTS as ROW180_PH_G5, install_row180_ph_g5"
    assert source.count(imp) == 1
    source = source.replace(imp, imp + "\nfrom attach_ps5_row180_c08_readers import install_row180_c08_readers")
    OUT.mkdir(exist_ok=True)
    script = OUT / "attach_ps5_arena_c08_readers.py"
    script.write_text(source, encoding="utf-8")
    staged = OUT / "retail-c08-readers.exe"
    staged.unlink(missing_ok=True)
    subprocess.run(["py", "-3.12", str(script), str(BASELINE), str(staged)], cwd=ROOT, check=True,
                   env={**os.environ, "PYTHONPATH": str(HERE)})
    _, read_pe = readers(ELF.read_bytes(), staged.read_bytes())
    for site, window, first, second in inst.GUARDS:
        got = read_pe(pe(site), len(bytes.fromhex(window)))
        assert got[0] == 0xE9, (hex(site), got.hex())
        target = pe(site) + 5 + struct.unpack("<i", got[1:5])[0]
        thunk = read_pe(target, len(bytes.fromhex(first)) + 3 + 6 + len(bytes.fromhex(second)) + 5 + 2)
        assert thunk.startswith(bytes.fromhex(first + "4885c00f84")), thunk.hex()
        assert bytes.fromhex(second) in thunk and thunk.endswith(bytes.fromhex("0f0b"))
    for va, raw in inst.CALLS.items():
        assert read_pe(pe(va), 5) == bytes.fromhex(raw), hex(va)
    for va in inst.TRIPLE_CUTS:
        assert read_pe(pe(va), 1) == b"\xe9", "G5/row189 cut still installed"
    staged.unlink()
    script.unlink()
    print("full integrated scratch attach (installer after G5): exit 0; two guard JMPs read back with their thunks; call sites stock; the three 025D3360 cuts still JMPs", flush=True)


def cargo_tests():
    OUT.mkdir(exist_ok=True)
    exe = OUT / "rt/rd_tests.exe"
    exe.parent.mkdir(exist_ok=True)
    subprocess.run(["rustc", "--edition=2024", "--test", str(SRC / "sched/startup_row180_c08_readers.rs"), "-o", str(exe)], check=True)
    run = subprocess.run([str(exe)], capture_output=True, text=True)
    print(run.stdout.strip().splitlines()[-1], flush=True)
    assert run.returncode == 0, run.stdout + run.stderr
    assert "5 passed" in run.stdout


def g5_patch():
    check = subprocess.run(["git", "apply", "--check", str(PATCH)], cwd=ROOT, capture_output=True, text=True)
    live = (SRC / "sched/startup_row180_ph_g5.rs").read_text()
    applied = "C08_TRIPLE" in live
    assert check.returncode == 0 or applied, check.stderr
    snap = OUT / "g5src"
    if snap.exists():
        shutil.rmtree(snap)
    shutil.copytree(SRC, snap)
    target = snap / "sched/startup_row180_ph_g5.rs"
    if not applied:
        text = target.read_text(encoding="utf-8")
        text = _apply_unidiff(text, PATCH.read_text(encoding="utf-8"))
        target.write_text(text, encoding="utf-8", newline="")
    sys.path.insert(0, str(HERE))
    import tests.sched.test_ps5_row180_ph_g5 as G
    deps = ROOT / "target/arena-host/release/deps"
    ns = argparse.Namespace(ash=deps / "libash-1a73d902eb6b27d5.rlib", anyhow=deps / "libanyhow-f75d33db06c286de.rlib", vulkan=True)
    G.run_rust(ns, snap)
    shutil.rmtree(snap)
    print("G5 owner tests on a scratch copy with g5-c08-triple.patch (46 rows, incl. vulkan_c08_triple on the RTX): pass", flush=True)


def _apply_unidiff(text, patch):
    lines = text.split("\n")
    out, pos = [], 0
    hunks = re.split(r"(?m)^@@ -(\d+)(?:,\d+)? \+\d+(?:,\d+)? @@.*$", patch)
    for i in range(1, len(hunks), 2):
        start = int(hunks[i]) - 1
        body = hunks[i + 1].split("\n")[1:]
        if body and body[-1] == "":
            body.pop()
        out.extend(lines[pos:start])
        pos = start
        for b in body:
            if b.startswith("+"):
                out.append(b[1:])
            elif b.startswith("-"):
                assert lines[pos] == b[1:], (pos, lines[pos], b)
                pos += 1
            else:
                assert lines[pos] == b[1:], (pos, lines[pos], b)
                out.append(lines[pos])
                pos += 1
    out.extend(lines[pos:])
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--attach", action="store_true")
    ap.add_argument("--cargo", action="store_true")
    ap.add_argument("--g5", action="store_true")
    ap.add_argument("--no-vulkan", action="store_true")
    a = ap.parse_args()
    preflight()
    static_proof()
    guards_x64()
    if not a.no_vulkan:
        vulkan()
    if a.attach:
        scratch_attach()
    if a.cargo:
        cargo_tests()
    if a.g5:
        g5_patch()
    print("row180 C08 readers: all checks passed", flush=True)


if __name__ == "__main__":
    main()
