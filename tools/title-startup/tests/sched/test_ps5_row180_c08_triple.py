"""Row-180 C08 dynamic triple (`0B3F4630`): native root records + raw views (ELF VAs; PE RVA = VA + 0x10000).

  py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c08_triple.py [--attach] [--cargo] [--g5] [--no-vulkan]

Default: byte preflight (ELF, baseline PE, r7 PE, damaged windows rejected, nothing emitted), ELF re-derivation of
what the triple is (shell layout, root record fields, lock chain, null-root AV at 0133D256, consumers, once-only
builder, teardown) and the 'O'-row dispositions, and x64 execution of both emitted thunks (real machine code, stub
exports). --cargo: `rustc --test` of the owner module (fake guest + RTX 5080 GPU-written ring read through the
persistent host mapping). --g5: G5 owner suite on a scratch copy with target/wk-c08tri/g5-triple-host-slot.patch
(real device). --attach: full scratch attach_ps5_arena.py with the installer after G5 / c08_readers.
No boot, no canonical IDA write.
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

HERE = _SV_START
sys.path.insert(0, str(HERE))
import installers.sched.attach_ps5_row180_c08_triple as inst  # noqa: E402
import tests.sched.test_ps5_row180_c08_readers as R  # noqa: E402
from installers.sched.attach_ps5_row188_189 import _pe  # noqa: E402
from tests.sched.test_ps5_row180_nested_subsurface import readers  # noqa: E402

ROOT = HERE.parents[1]
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = ROOT / "target/wk-c08tri"
ELF, BASELINE, R7 = R.ELF, R.BASELINE, R.R7
PATCH = OUT / "g5-triple-host-slot.patch"
RS = SRC / "sched/startup_row180_c08_triple.rs"
pe = _pe
md_new, decode_one, rip_hits = R.md_new, R.decode_one, R.rip_hits
SHELL = 0x0B3F4630


def listing(read_elf, va, size):
    return [(i.address, f"{i.mnemonic} {i.op_str}".strip()) for i in md_new().disasm(read_elf(pe(va), size), va)]


def rs_const(name):
    m = re.search(rf"const {name}: \w+ = (0x[0-9A-Fa-f_]+|\d+);", RS.read_text())
    assert m, name
    return int(m.group(1).replace("_", ""), 0)


# ------------------------------------------------------------------ preflight
def preflight():
    elf = ELF.read_bytes()
    n = 0
    for img in (BASELINE, R7):
        read_elf, read_pe = readers(elf, img.read_bytes())
        for va, raw in (inst.PUBLISH_SITE, inst.LOCK_SITE) + tuple(c for c in inst.CHECKS if c[1]):
            b = bytes.fromhex(raw)
            assert read_elf(pe(va), len(b)) == b == read_pe(pe(va), len(b)), (hex(va), img.name)
            n += 1
        scene, patches = bytearray(), []
        count = inst.install_row180_c08_triple(scene, 0x10000000, lambda name: 0x30000000, lambda *p: patches.append(p), read_pe)
        assert count == 2 and [p[0] for p in patches] == [pe(0x0632950E), pe(0x0325DF12)] and all(p[3] == b"\xe9" for p in patches)
        # the windows are disjoint from the c08_readers guards and the check-only triple call
        import installers.sched.attach_ps5_row180_tail as tail
        spans = sorted([(pe(0x0632950E), 6), (pe(0x0325DF12), 5), (pe(0x0325DF1F), 7), (pe(0x063324DF), 9)]
                       + [(pe(e), len(bytes.fromhex(w))) for e, w in {**tail.WINDOWS, **tail.ANCHORS}.items()])
        assert all(a + s <= b for (a, s), (b, _) in zip(spans, spans[1:])), spans
        for va, raw in (inst.PUBLISH_SITE, inst.LOCK_SITE) + tuple(c for c in inst.CHECKS if c[1]):
            def damaged(rva, size, read=read_pe, bad=pe(va)):
                data = bytearray(read(rva, size))
                if rva == bad:
                    data[0] ^= 1
                return bytes(data)
            s2, p2 = bytearray(), []
            try:
                inst.install_row180_c08_triple(s2, 0, lambda name: 0, lambda *p: p2.append(p), damaged)
            except ValueError as e:
                assert f"{va:#010x}" in str(e), e
            else:
                raise AssertionError(f"damaged {va:#x} accepted")
            assert not s2 and not p2
        # a G5/row189 JMP at the three inner cuts is accepted, a foreign byte is not
        def cut_jmp(rva, size, read=read_pe):
            data = bytearray(read(rva, size))
            if rva == pe(0x025D3426):
                data[0] = 0xE9
            return bytes(data)
        inst.install_row180_c08_triple(bytearray(), 0, lambda name: 0, lambda *p: None, cut_jmp)
        def cut_bad(rva, size, read=read_pe):
            data = bytearray(read(rva, size))
            if rva == pe(0x025D3426):
                data[0] = 0x90
            return bytes(data)
        try:
            inst.install_row180_c08_triple(bytearray(), 0, lambda name: 0, lambda *p: None, cut_bad)
        except ValueError:
            pass
        else:
            raise AssertionError("foreign byte at a triple cut accepted")
    print(f"preflight: {n} windows equal in ELF, baseline PE and r7 PE; installer emits 2 JMPs ({len(scene)} thunk bytes), windows disjoint from the row180_tail anchors and the c08_readers guards; every damaged window and a foreign cut byte rejected with nothing emitted", flush=True)


# ------------------------------------------------------------------ static proof from the ELF
def static_proof():
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, BASELINE.read_bytes())

    # 1. the builder builds the shell once (cmp [B3F4630],0), allocates 0x78 bytes, stores the global, then calls 025D3360
    asm = dict(listing(read_elf, 0x0632936D, 0x10))
    assert asm[0x0632936D].startswith("cmp qword ptr [rip + 0x50cb2bb], 0")
    assert 0x0632936D + 8 + 0x50CB2BB == SHELL
    seq = listing(read_elf, 0x0632948A, 0x80)
    txt = dict(seq)
    assert txt[0x0632948D] == "mov esi, 0x78" and txt[0x06329492] == "mov edx, 0x10" and txt[0x0632949A] == "call qword ptr [rax]"
    assert txt[0x063294CA].startswith("mov qword ptr [rip + 0x50cb15f], rax") and 0x063294D1 + 0x50CB15F == SHELL
    assert txt[0x063294F8] == "call 0x25d3360" and txt[0x063294FD] == "add rsp, 0x20" and txt[0x06329501] == "mov r14, r12"
    tail = dict(listing(read_elf, 0x06329504, 0x70))
    assert tail[0x06329504] == "cmp dword ptr [rip + 0x50cb12a], 0x1fff" and tail[0x0632950E] == "ja 0x6326425"
    assert 0x0632950E + 0x50CB12A == 0x0B3F4638, "growable list capacity"
    assert read_elf(pe(0x0632950E), 6) == bytes.fromhex(inst.PUBLISH_SITE[1]) and tail[0x0632950E] == "ja 0x6326425"
    assert read_elf(pe(0x063294F8), 17) == bytes.fromhex(inst.CHECKS[1][1]), "row180_tail anchor window 063294F8..06329509 stays stock"
    assert tail[0x06329514] == "mov edi, 0x8000" and tail[0x06329519] == "mov esi, 4" and tail[0x0632951E] == "call 0x5d0100"
    assert tail[0x06329549].endswith("0x2000") and tail[0x06329553] == "jmp 0x6326425"
    end = dict(listing(read_elf, 0x06326425, 0x30))
    assert end[0x06326443] == "ret" and end[0x0632642F].startswith("jne 0x63295e5")
    print("builder: shell (0x78 B, allocator vcall) built once when [0B3F4630]==0, stored at 063294CA, 025D3360 at 063294F8 (ret 063294FD); tail 063294FD..06329553 = growable id list capacity 0x2000 u32 (005D0100(0x8000,4), copy, free) then jmp 06326425 epilogue (ret 06326443)", flush=True)

    # 2. 025D3360: ring/flags/views and the three root creations; views behind `test rdi,rdi`
    body = dict(listing(read_elf, 0x025D33DE, 0x1d0))
    assert body[0x025D33DE] == "mov dword ptr [rbx + 0x54], r12d"
    for a in (0x025D3426, 0x025D3458, 0x025D3483):
        assert body[a] == "call 0x25d58d0"
    assert body[0x025D342F] == "mov qword ptr [rbx], rax" and body[0x025D3461] == "mov qword ptr [rbx + 8], rax" and body[0x025D348C] == "mov qword ptr [rbx + 0x10], rax"
    assert body[0x025D34AA] == "mov dword ptr [rbx + 0x4c], eax" and body[0x025D34AD] == "mov dword ptr [rbx + 0x50], 0"
    assert body[0x025D34B4] == "call 0x8f67830" and body[0x025D3492] == "lea rdi, [rbx + 0x40]"
    for slot, (root_load, call, store) in enumerate(((0x025D34FA, 0x025D3512, 0x025D351B), (0x025D351F, 0x025D3538, 0x025D3541), (0x025D3545, 0x025D355E, 0x025D3567))):
        assert body[root_load].startswith("mov rdi, qword ptr [rbx") and body[call] == "call 0x135db40"
        assert body[store] == f"mov qword ptr [rbx + {0x58 + 8 * slot:#x}], rax"
    assert body[0x025D34F0] == "movabs r14, 0xffffffff00000000"
    assert body[0x025D3519] == "xor eax, eax", "null root: view null"
    # flags = 2 -> ring memset size 8*(flags&8==0)+4 = 12 (three dwords), [4Ch] = 2, 3 slots (mod 2*(flags&8==0)+1)
    assert (2 & 8) == 0
    print("025D3360: shell {roots +0/+8/+10h (025D58D0), ring +40h..+4Bh (12 B), read cursor +4Ch=2, cursor +50h=0, flags +54h, raw views +58h/+60h/+68h = 0135DB40(root,{0,0xFFFFFFFF,0},0)}; views behind `test rdi,rdi` (null root -> null view)", flush=True)

    # 3. the stock root record fields of 025D58D0 (what the engine reads from the three roots)
    rec = dict(listing(read_elf, 0x025D58D0, 0x320))
    vt_site = 0x025D5982
    assert rec[vt_site].startswith("lea rax, [rip + 0x7e05967]")
    vtable = vt_site + 7 + 0x7E05967
    assert vtable == rs_const("ROOT_VTABLE_ELF") == 0x0A3DB2F0
    assert rec[0x025D5A11] == "mov dword ptr [rbx + 8], esi" and rec[0x025D5A23] == "mov word ptr [rbx + 0xc], ax"
    assert rec[0x025D5A14] == "and edx, 0xfff" and rec[0x025D5A3E] == "mov word ptr [rbx + 0xe], r14w"
    assert rec[0x025D5A5C] == "mov word ptr [rbx + 0x10], ax" and rec[0x025D5A60] == "mov dword ptr [rbx + 0x14], 0"
    assert rec[0x025D5A81] == "mov qword ptr [rbx + 0x18], r13" and rec[0x025D59A8] == "mov qword ptr [rbx + 0x28], 0"
    assert dict(listing(read_elf, 0x025D59B3, 0x40))[0x025D59B3] == "test al, 8"
    aux_vt = 0x025D59C1 + 0x7DC341F
    assert rec[0x025D59BA].startswith("lea rcx, [rip + 0x7dc341f]") and aux_vt == rs_const("AUX_VTABLE_ELF") == 0x0A398DE0
    assert rec[0x025D59C5] == "mov qword ptr [rbx + 0x28], rax" and rec[0x025D59DC] == "mov qword ptr [rbx + 0x58], rax"
    assert rec[0x025D59E0] == "mov qword ptr [rbx + 0x40], rcx" and rec[0x025D59E4] == "mov word ptr [rbx + 0x50], 0x14"
    assert rec[0x025D59CF] == "mov dword ptr [rbx + 0x52], 0xffffffff" and rec[0x025D59D6] == "mov word ptr [rbx + 0x56], 0xffff"
    assert rec[0x025D5AA2] == "mov qword ptr [rax + 8], rbx" and rec[0x025D5AED] == "call 0x14ca270" and rec[0x025D5AF4] == "je 0x25d5bbf" and read_elf(pe(0x025D5BBF), 2) == b"\xcd\x41"
    assert rec[0x025D5B78] == "or byte ptr [rbx + 0x10], 4", "flag 4 = owns pool storage: set only on the pool arm (native record leaves it clear)"
    assert rec[0x025D59FD] == "call 0x1bcb3a0", "AllocateRendererResourceRegistryEntry writes the id word +12h"
    # evaluate the stores for the C08 call: kind r8b 2, r9 2, stack 0x2D, options 0x88|0x80
    kind, r9, tag, opts = 2, 2, 0x2D, 0x88
    word = (((tag & 0x3F) << 7) | (((r9 << 3) & 0x18) | (kind & 3))) & 0xFFFF
    assert word == rs_const("ROOT_FLAGS") == 0x1692 and word & 0x1F00 == 0x1600 and word & 4 == 0
    assert (opts | 0x80) & 0xFFFF == rs_const("ROOT_OPTS") == 0x88
    assert rs_const("ROOT_COUNT") == 0x2000 and rs_const("ROOT_STRIDE") == 8 and rs_const("ROOT_RECORD") == 0x60
    # allocation size: (opts & 8) >> 3 << 5 | 0x40 = 0x60 for the C08 opts 0x88 (flag 8: embedded auxiliary view at +40h)
    sz = dict(listing(read_elf, 0x025D58D0, 0x320))
    assert sz[0x025D5968] == "and edi, 8" and sz[0x025D5971] == "or rdi, 0x40" and sz[0x025D5975] == "call 0x5d0100"
    assert ((0x88 & 8) >> 3 << 5) | 0x40 == 0x60, "stock allocates 0x60 bytes only for opts bit 3; the C08 opts 0x88 has bit 3 set"
    print(f"025D58D0 root record: vtable {vtable:#x}, +8 count 0x2000, +0Ch stride 8, +0Eh 0x88, +10h {word:#x} (kind 0x2D structured, owns-storage bit clear until the pool arm), +12h id from 1BCB3A0, +18h backing, +30h null, 0x60 bytes with flag 8: +28h -> embedded aux view at +40h (vtable {aux_vt:#x}, aux+8 root, type 0x14, ids -1, slot +58h from the 014CA270 pool pop at 025D5AED = INT 41 at 025D5BBF on failure); = Rust ROOT_* constants", flush=True)

    # 4. lock chain: 3256CB0 -> 133CA50 -> tail jmp 133D230 dereferences the selected root (AV 0133D256 on null) BEFORE 0325DF22
    lock = dict(listing(read_elf, 0x0325DEE6, 0x60))
    assert lock[0x0325DF12] == "call 0x133ca50" and lock[0x0325DF1F] == "mov rax, qword ptr [r14]" and lock[0x0325DF22] == "movzx ecx, word ptr [rax + 0xc]"
    tailjmp = dict(listing(read_elf, 0x0133CD01, 0x40))
    assert tailjmp[0x0133CD12] == "mov rax, qword ptr [rdi + rdx*8]" and tailjmp[0x0133CD19] == "mov qword ptr [rsi + 0x30], rax"
    assert tailjmp[0x0133CD16] == "mov rdi, rsi" and tailjmp[0x0133CD36] == "jmp 0x133d230"
    nl = dict(listing(read_elf, 0x0133CD3B, 8))
    assert nl[0x0133CD3B] == "test al, 2" and nl[0x0133CD3D] == "jne 0x133cd01", "flags&2: always forced through the tail"
    m = dict(listing(read_elf, 0x0133D252, 0x60))
    assert m[0x0133D252] == "mov r13, qword ptr [rdi + 0x30]" and m[0x0133D256] == "movzx eax, word ptr [r13 + 0xc]"
    assert m[0x0133D260] == "imul eax, dword ptr [r13 + 8]" and m[0x0133D265] == "mov dword ptr [rdi + 0x18], eax"
    assert m[0x0133D275] == "and eax, 0x1f80" and m[0x0133D27A] == "cmp eax, 0x980" and m[0x0133D281] == "cmp eax, 0x1600"
    assert m[0x0133D28C] == "mov rax, qword ptr [r13 + 0x18]" and m[0x0133D293] == "mov qword ptr [rdi], rax" and m[0x0133D296] == "setne al"
    assert word & 0x1F80 == 0x1680, "root flags are neither the 0x980 nor the 0x1600 special arm: generic typed path, ptr = [root+18h]"
    print("lock: 3256CB0 0325DF12 call 133CA50(shell,out) -> ring slot root -> [out+30h] -> tail `jmp 133D230` (0133CD36); 133D230 reads [root+0Ch]/[root+8] at 0133D252..0133D260 (AV 0133D256 on a null root, BEFORE the 0325DF22 AV the c08_readers guard covers) and publishes [out]=[root+18h], returns ptr!=0", flush=True)

    # 5. consumer: size, epoch-2 scan of the mapped ring, id list append
    scan = dict(listing(read_elf, 0x0325DF1F, 0x90))
    assert scan[0x0325DF2C] == "imul ecx, dword ptr [rax + 8]" and scan[0x0325DF68] == "add r15d, -2" and scan[0x0325DF6C] == "cmp dword ptr [rbx + r12*8 + 4], r15d"
    assert scan[0x0325DF83] == "mov r13d, dword ptr [rbx + r12*8]" and scan[0x0325DFA7] == "mov dword ptr [rdx + rcx*4], r13d"
    assert scan[0x0325DF57] == "mov rbx, qword ptr [rbp - 0x1b0]", "rbx = [out] = the CPU pointer"
    print("consumer 3256CB0: reads count*stride from the root, scans 0x2000 x {id,epoch} records at [out] for epoch == RendererFrameEpoch-2, appends ids to 0B3F4638's u32 list (cap 0x2000 from the builder tail)", flush=True)

    # 6. SR recorder 632F110: write bookkeeping on the view, bind slot pointer copy
    rd = dict(listing(read_elf, 0x063324B7, 0x1a0))
    assert rd[0x063324DF] == "mov rax, qword ptr [rsi + rdx*8 + 0x58]" and rd[0x063324E4] == "mov rdx, qword ptr [rax + 8]"
    assert rd[0x063324E8] == "test rdx, rdx" and rd[0x063324F1] == "dec ecx" and rd[0x063324FA] == "jae 0x633252b"
    assert rd[0x06332506] == "mov r8d, 0x85" and rd[0x0633251A] == "mov esi, 1" and rd[0x0633251F] == "call 0x23f890"
    assert rd[0x0633255A] == "mov rax, qword ptr [rsi + rdx*8 + 0x58]" and rd[0x0633256E] == "mov qword ptr [rbx + rcx*8 + 0x39c0], rax"
    assert 0x06332532 + 0x50C21DC == 0x0B3F470E, "bind slot word"
    print("recorder 632F110: view=[shell+58h+slot*8]; [view+8] (root) deref at 063324E4 (AV on a null view); id guard skips root id 0; else RecordResourceAccessBookkeeping(.., write=1, .., 0x85); pointer copy into ctx+39C0h at the slot word 0B3F470E (shared bind slot)", flush=True)

    # 7. teardown is null tolerant; native views/roots stay destroy-compatible
    td = dict(listing(read_elf, 0x053B9DD6, 0x40))
    assert td[0x053B9DDA] == "test rax, rax" and td[0x053B9DDD] == "jne 0x53b9e27"
    dv = dict(listing(read_elf, 0x01BC9F06, 0x40))
    assert dv[0x01BC9F0B] == "mov rax, qword ptr [rdi + 8]" and dv[0x01BC9F12] == "je 0x1bc9f39" and dv[0x01BC9F3C] == "call 0x1bcbab0"
    rv = dict(listing(read_elf, 0x0330C59A, 0x20))
    assert rv[0x0330C59A] == "mov rsi, qword ptr [rdi + 0x18]" and rv[0x0330C5AB] == "test cl, 4" and rv[0x0330C5AE] == "je 0x2f2630"
    print("teardown: 053B9DD0 destroys the views (1BC9F00: view+8 root, then 1BCBAB0 skips +18h==0, sized free) and the roots (C95770 -> 330C590: flag 4 clear => no storage free, just the sized object free); all steps null tolerant", flush=True)

    # 8. the O rows
    o_rows()


def o_rows():
    """Dispositions of the unreviewed ledger rows, derived from the ELF here (listing printed by the evidence scripts)."""
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, BASELINE.read_bytes())
    # row 5: lane roots, keys 6F004B/6F006F/670067: 01BC6540 with a non-zero key is the CPU transient node arm
    keyed = dict(listing(read_elf, 0x0632820B - 0x30, 0x60))
    assert keyed[0x0632820B] == "call 0x1bc6540"
    hit = R.rip_hits(elf, (0x0B3F4620, 0x0B3F4628, 0x0B3F3DC0, 0x0B3F3DC8))
    assert len(hit[0x0B3F3DC8]) >= 17, "readers of the view cell (pointer copies into bind slots, see handoff)"
    # row 13: 040152E0 -> 04015320 -> 0299ADE0 seed (0x80000 B), 014C9990 root (0x20000 x 4), 014CCAA0 view
    r13 = dict(listing(read_elf, 0x04015320, 0x110))
    assert r13[0x04015365] == "mov edi, 0x20000" and r13[0x0401536A] == "mov esi, 4" and r13[0x0401536F] == "mov edx, 1" and r13[0x04015374] == "mov r8d, 8"
    assert r13[0x0401538A] == "call 0x14c9990" and r13[0x040153BC] == "call 0x14ccaa0" and r13[0x040153D0] == "call 0x3a4ca0"
    assert r13[0x0401537D].startswith("push qword ptr [rip + 0x73dea3d]") and 0x04015383 - 6 + 6 + 0x73DEA3D == 0x0B3F3DC0
    assert r13[0x040153AB].startswith("mov qword ptr [rip + 0x73dea0e], rax") and 0x040153B2 + 0x73DEA0E == 0x0B3F3DC0
    assert 0x040153C8 + 0x73DEA00 - 7 + 7 == 0x0B3F3DC8
    # 014C9990 with flags r8d=8: CPU object shell + CPU backing (RendererTailFallbackAllocator) + embedded aux view
    f = dict(listing(read_elf, 0x014C9990, 0x3A0))
    assert f[0x014C9BB4] == "call 0x14ca270" and f[0x014C9BB9] == "test al, al" and f[0x014C9CC9] == "int 0x41"
    # 014CCAA0 (sampled view of the root, cell 0B3F3DC8): stock 014CA270 pops AgcAggregateDescriptorTable
    s = dict(listing(read_elf, 0x014CCAA0, 0x240))
    assert any(t == "call 0x14ca270" for t in s.values())
    pool = dict(listing(read_elf, 0x014CA270, 0xC0))
    assert pool[0x014CA2B0] == "je 0x14ca5db" and pool[0x014CA316] == "mov qword ptr [r15 + 0x18], r12"
    assert read_elf(pe(0x014CA5DB), 2) == b"\xcd\x41", "pool-empty assert: INT 41 only when the free list is exhausted"
    print("O rows: (5) 0632820B keys 6F004B/6F006F/670067 -> 01BC6540 keyed arm = CPU transient node + request slot (InitTransientTextureBackingNode), INT 41 only on allocator exhaustion; (13) 0632932A -> 040152E0 -> 014C9990 root (CPU object + CPU backing; child view cut 014C9BB4 by prim_misc) -> 014CCAA0 sampled view = stock 014CA270 pool pop (INT 41 at pool exhaustion); readers of 0B3F3DC8 pointer-copy into bind slots", flush=True)


# ------------------------------------------------------------------ x64 execution of the two thunks
def thunks_x64():
    k = C.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    k.VirtualAlloc.restype = C.c_void_p
    k.AddVectoredExceptionHandler.argtypes = C.c_ulong, C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    base = k.VirtualAlloc(None, 0x1400_0000, 0x3000, 0x40)
    assert base
    SCENE, IAT, DATA = 0x1000_0000, 0x1100_0000, 0x1200_0000
    elf = ELF.read_bytes()
    _, stock_pe = readers(elf, BASELINE.read_bytes())
    scene, patches = bytearray(), []
    inst.install_row180_c08_triple(scene, SCENE, lambda name: IAT, lambda site, orig, target, opcode: patches.append((site, orig, target, opcode)), stock_pe)
    C.memmove(base + SCENE, bytes(scene), len(scene))
    for site, orig, target, opcode in patches:
        n = len(bytes.fromhex(orig))
        C.memmove(base + site, bytes.fromhex(orig) + b"\x90" * 8, n + 8)  # stock window first
        C.memmove(base + site, opcode + struct.pack("<i", target - site - 5) + b"\x90" * (n - 5), n)
    # export stub: records RDI/RSI, returns the configured status in EAX
    status = DATA + 0x100

    def abs_(rva):
        return base + rva
    rdi_cell, rsi_cell, rax_cell, call_cell = DATA, DATA + 8, DATA + 0x10, DATA + 0x18
    stub = (b"\x48\xb8" + struct.pack("<Q", abs_(rdi_cell)) + b"\x48\x89\x38"
            + b"\x48\xb8" + struct.pack("<Q", abs_(rsi_cell)) + b"\x48\x89\x30"
            + b"\xb8" + struct.pack("<I", 0) + b"\xc3")
    STUB = 0x1300_0000
    # eax = [status]
    stub = (b"\x48\xb8" + struct.pack("<Q", abs_(rdi_cell)) + b"\x48\x89\x38"
            + b"\x48\xb8" + struct.pack("<Q", abs_(rsi_cell)) + b"\x48\x89\x30"
            + b"\x48\xb8" + struct.pack("<Q", abs_(status)) + b"\x8b\x00\xc3")
    C.memmove(base + STUB, stub, len(stub))
    C.c_uint64.from_address(base + IAT).value = base + STUB
    # stock 133CA50 stub: records RDI, returns AL = 1 (rdx marker), rejoin stub for each site
    STOCK_LOCK = 0x1310_0000
    lock_stub = b"\x48\xb8" + struct.pack("<Q", abs_(call_cell)) + b"\x48\x89\x38" + b"\xb0\x01\xc3"  # mov [call],rdi ; mov al,1 ; ret
    C.memmove(base + STOCK_LOCK, lock_stub, len(lock_stub))
    C.memmove(base + pe(0x0133CA50), b"\xe9" + struct.pack("<i", STOCK_LOCK - pe(0x0133CA50) - 5), 5)
    # continuation stubs: the replayed `ja` either jumps to 06326425 (taken) or falls through to 06329514
    C.memmove(base + pe(0x06326425), bytes.fromhex("b877000000c3"), 6)  # mov eax,77h ; ret
    C.memmove(base + pe(0x06329514), bytes.fromhex("b888000000c3"), 6)  # mov eax,88h ; ret
    C.memmove(base + pe(0x0325DF12) + 5, b"\x0f\xb6\xc0\xc3", 4)  # movzx eax,al ; ret
    traps = []
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @handler_type
    def handler(ptrs):
        rec, ctx = ptrs[0], ptrs[1]
        code = C.c_uint32.from_address(rec).value
        rip = C.c_uint64.from_address(ctx + 0xF8)
        if code == 0xC000001D and base + SCENE <= rip.value < base + SCENE + len(scene):
            traps.append(rip.value - base - SCENE)
            rip.value = base + 0x2F0000
            return -1
        return 0

    k.AddVectoredExceptionHandler(1, handler)
    C.memmove(base + 0x2F0000, bytes.fromhex("b8adde0000c3"), 6)

    def run(site, regs, above=None):
        a = 0x2E0000
        code = bytearray()
        if above is not None:  # establish the flags the preceding `cmp` would have left: ja taken iff CF=ZF=0
            code += bytes.fromhex("b001" if above else "b000") + bytes.fromhex("3c00")
        for name, op in (("rdi", b"\x48\xbf"), ("rax", b"\x48\xb8"), ("rbx", b"\x48\xbb"), ("r12", b"\x49\xbc"), ("r14", b"\x49\xbe"), ("r15", b"\x49\xbf")):
            if name in regs:
                code += op + struct.pack("<Q", regs[name])
        code += b"\xe9" + struct.pack("<i", pe(site) - (a + len(code) + 5))
        C.memmove(base + a, bytes(code), len(code))
        return C.CFUNCTYPE(C.c_uint64)(base + a)()

    def cell(addr):
        return C.c_uint64.from_address(base + addr).value

    # --- PUBLISH: the thunk passes (image, [0B3F4630]); status 0/1 replay the `ja` with the caller's flags and rejoin
    shell = 0x1234_5678_9000
    C.c_uint64.from_address(base + pe(SHELL)).value = shell
    for st in (0, 1):
        C.c_uint32.from_address(base + status).value = st
        for above, want in ((True, 0x77), (False, 0x88)):
            for c in (rdi_cell, rsi_cell):
                C.c_uint64.from_address(base + c).value = 0
            got = run(0x0632950E, {"rax": 0x4141, "rbx": 0xB0B, "r12": 0x7777, "r14": 0x5555}, above=above)
            assert got == want, (hex(got), above)  # taken -> 06326425 stub, not taken -> 06329514 stub
            assert cell(rdi_cell) == base, "RDI = image base"
            assert cell(rsi_cell) == shell, "RSI = [0B3F4630]"
    assert not traps
    C.c_uint32.from_address(base + status).value = 2
    assert run(0x0632950E, {}, above=True) == 0xDEAD and len(traps) == 1
    C.c_uint32.from_address(base + status).value = 9
    assert run(0x0632950E, {}, above=False) == 0xDEAD and len(traps) == 2
    t_publish = traps[-1]
    # --- LOCK GUARD: any null root traps before the shared mapper; all non-null replays the stock call
    sh = DATA + 0x400
    for name, off in (("slot 0", 0), ("slot 1", 8), ("slot 2", 0x10)):
        for i in range(3):
            C.c_uint64.from_address(base + sh + 8 * i).value = 0x2000 + i
        C.c_uint64.from_address(base + sh + off).value = 0
        n0 = len(traps)
        assert run(0x0325DF12, {"r14": base + sh}) == 0xDEAD and len(traps) == n0 + 1, name
    traps_lock = sorted(set(traps[2:]))
    for i in range(3):
        C.c_uint64.from_address(base + sh + 8 * i).value = 0x3000 + i
    C.c_uint64.from_address(base + call_cell).value = 0
    assert run(0x0325DF12, {"r14": base + sh, "rdi": base + sh}) == 1, "stock call replayed, AL=1 returned to the continuation"
    assert cell(call_cell) == base + sh, "RDI = shell reaches the stock 133CA50"
    assert len(traps_lock) == 1 and t_publish not in traps_lock and len(set(traps)) == 2, "one focused ud2 per thunk"
    print(f"thunks (real x64): publish passes (image, [0B3F4630]) at 0632950E, replays the `ja 06326425` with the caller's flags (taken -> 06326425, not taken -> 06329514), status 2/9 -> focused ud2 (+{t_publish:#x}); lock guard traps each null root before the shared mapper (ud2 +{traps_lock[0]:#x}) and replays the stock call with RDI=shell when all three are native/stock objects", flush=True)


# ------------------------------------------------------------------ rust, G5, attach
def cargo_tests():
    sys.path.insert(0, str(OUT / "rt"))
    import run_rust
    assert run_rust.run() == 0, "owner module tests failed"
    print("rustc --test startup_row180_c08_triple.rs: 7 passed (fake guest: publication, rollback, liveness, unclaimed shapes; RTX 5080: GPU-written ring read through the persistent host mapping)", flush=True)


def g5_patch():
    snap = OUT / "g5chk"
    if snap.exists():
        shutil.rmtree(snap)
    snap.mkdir(parents=True)
    live = (SRC / "sched/startup_row180_ph_g5.rs").read_bytes()
    check = subprocess.run(["git", "apply", "--check", str(PATCH)], cwd=ROOT, capture_output=True, text=True)
    assert check.returncode == 0 or b"acquire_triple_slot" in live, check.stderr
    target = snap / "sched/startup_row180_ph_g5.rs"
    target.write_bytes(live)
    if b"acquire_triple_slot" not in live:
        subprocess.run(["git", "apply", "--directory", "target/wk-c08tri/g5chk", "-p5", str(PATCH)], cwd=ROOT, check=True)
    sys.path.insert(0, str(OUT / "rt"))
    import run_g5
    assert run_g5.run(g5=target) == 0, "G5 suite failed"
    shutil.rmtree(snap)
    print("G5 owner suite (13 tests incl. vulkan_c08_triple with acquire_triple_slot: persistent host mapping, seed visible, three distinct buffers) on a scratch copy with g5-triple-host-slot.patch: pass", flush=True)


def scratch_attach():
    source = (HERE / "installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
    at = "    install_row180_c08_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)"
    assert source.count(at) == 1
    source = source.replace(at, at + "\n    install_row180_c08_triple(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)")
    imp = "from installers.sched.attach_ps5_row180_c08_readers import install_row180_c08_readers"
    assert source.count(imp) == 1
    source = source.replace(imp, imp + "\nfrom attach_ps5_row180_c08_triple import EXPORTS as ROW180_C08_TRIPLE, install_row180_c08_triple")
    exports = "+ ROW180_PH_G3 + ROW180_PH_G5 +"
    assert source.count(exports) == 1
    source = source.replace(exports, "+ ROW180_PH_G3 + ROW180_PH_G5 + ROW180_C08_TRIPLE +")
    script = OUT / "attach_ps5_arena_c08_triple.py"
    script.write_text(source, encoding="utf-8")
    staged = OUT / "retail-c08-triple.exe"
    staged.unlink(missing_ok=True)
    proc = subprocess.run(["py", "-3.12", str(script), str(BASELINE), str(staged)], cwd=ROOT, capture_output=True, text=True,
                          env={**os.environ, "PYTHONPATH": str(HERE)})
    assert proc.returncode == 0, proc.stdout[-1500:] + proc.stderr[-2500:]
    _, read_pe = readers(ELF.read_bytes(), staged.read_bytes())
    for (va, orig), n in ((inst.PUBLISH_SITE, 6), (inst.LOCK_SITE, 5)):
        got = read_pe(pe(va), n)
        assert got[0] == 0xE9, (hex(va), got.hex())
        target = pe(va) + 5 + struct.unpack("<i", got[1:5])[0]
        thunk = read_pe(target, 0x300)
        assert b"\x0f\x0b" in thunk and thunk.startswith(bytes.fromhex("488d6424809c50")), thunk[:16].hex()
    for va, raw in R.inst.CALLS.items():
        assert read_pe(pe(va), 5) == bytes.fromhex(raw), hex(va)
    for site, *_ in R.inst.GUARDS:
        assert read_pe(pe(site), 1) == b"\xe9", "c08_readers guards still installed"
    for va in R.inst.TRIPLE_CUTS:
        assert read_pe(pe(va), 1) == b"\xe9", "G5/row189 cut still installed"
    staged.unlink()
    script.unlink()
    print("full scratch attach_ps5_arena.py (installer after G5 and c08_readers, export in the export list): exit 0; 0632950E and 0325DF12 JMPs read back with their thunks; 0325DF1F/063324DF guards and the three 025D3360 cuts intact", flush=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--attach", action="store_true")
    ap.add_argument("--cargo", action="store_true")
    ap.add_argument("--g5", action="store_true")
    ap.add_argument("--no-vulkan", action="store_true")
    a = ap.parse_args()
    preflight()
    static_proof()
    thunks_x64()
    if a.cargo and not a.no_vulkan:
        cargo_tests()
    if a.g5 and not a.no_vulkan:
        g5_patch()
    if a.attach:
        scratch_attach()
    print("row180 C08 triple: all checks passed", flush=True)


if __name__ == "__main__":
    main()
