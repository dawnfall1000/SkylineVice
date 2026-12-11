"""Offline PE preflight, executable x64 ABI test, optional full staged attach.

Does not launch retail.exe. Use cargo test startup_ui_context in the private
integrated arena-host copy for the Rust/Vulkan fixture.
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
import io
import os
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

import installers.ui.attach_ps5_prim_menugaps as viewport
import installers.ui.attach_ps5_ui_batches as batches
import installers.ui.attach_ps5_ui_context as ui
from tests.ui.test_ps5_prim_menugaps import ELF, HERE, PES, ROOT, elf_reader, pe_reader


def preflight():
    windows = {va: sig for va, sig, *_ in (*ui.CALLS, *ui.LEGACY_FRONTIERS, *ui.RING_FRONTIERS,
                                           *ui.FLUSH_FRONTIERS, *ui.EMIT_SIDE_FRONTIERS)}
    windows.update({va: sig for va, sig, *_ in (ui.TEMP_ACQUIRE, ui.TEMP_BEGIN_SITE, ui.RESTORE_POP_SITE,
                                                 ui.RESTORE_POSITION_SITE, ui.CHILD_VIEWPORT_TAIL)})
    windows.update({
        0x018E46CB: "e8b0080000",
        0x00513D50: ui.RING_PROLOGUE,
        ui.TARGET_REJOIN: "c6836b9f0000ff",
        0x005135BE: "80bb009f000001",
        0x00513E8B: "e810150000",
        0x00513FC3: "e8d8bf5001",
        ui.RETURN[0]: ui.RETURN[1],
        viewport.SITE - ui.SHIFT: viewport.ORIGINAL,
        # Stock ABI / continuation evidence for saved parent R14, packet and gate effects.
        0x00512B44: "41574156",
        0x00512B83: "4889742460",
        0x018E4A6C: "4989f6",
        0x018E4B60: "498b06",
        0x018E4B6C: "83782801",
        0x018E4B76: "488b7030",
        0x00512F20: "4d39ef",
        0x00513D6E: "483948200f8590030000",
        0x00513D7D: "0f84e3020000",
        0x00514108: "488d0d818bdc094839c80f8560fcffffe966fcffff",
        0x0051357B: "488b83a09b0000",
        0x00513778: "c5fc1081a0020000",
        ui.SURFACE_DRAW[0]: ui.SURFACE_DRAW[1],
        0x005137FE: "498bbec0fcffff31f6",
        0x0051443A: "807f6001488b1a",
        0x00514447: "c5fc104720c5fc104f40",
        0x0051447E: "4c8bbb98010000",
        0x00514E2F: "e84c21a502",
        0x00514E4D: "4c89bbf0010000",
        0x00514E8A: "e86172ffff",
        # package 12c anchors: the producer, its stack slots, the 0050C0F0 spill slots
        # (flags [rbp-0xc4], r8 [rbp-0xd8], rect [rbp-0xf0]), the rejoins and the ctx-only blocks.
        0x00514DF7: "488d75a0",   # lea rsi,[rbp-0x60]: dims still there at 00514E2F
        0x00514E8F: "4c8b7590",   # return of the 00514E8A -> 0050C0F0 call
        0x0050C10B: "48898d10ffffff",
        0x0050C1B3: "44898d3cffffff",
        0x0050C1BA: "4c898528ffffff",
        0x0050CB2A: "44898d3cffffff",
        0x0050CB38: "4d89d5",     # mov r13,r10 (surface)
        0x0050CAAB: "83635cdf",   # rejoin: and [rbx+5c],~0x20
        0x0050CBD1: "4c8b8528ffffff",
        0x0050CC26: "808b8c11000001",  # the CPU store replayed by the thunk
        0x0050CC3B: "e96bfeffff",      # jmp 0050CAAB
        0x00510DDD: "4d01ee",
        0x0051122D: "c4c178104690",    # CPU restore of +1190/+1164, pop follows
        0x00513766: "488b8b58020000",  # mov rcx,[rbx+258]
        0x0051376D: "488d9424c0000000",  # lea rdx,[rsp+0xc0] (block A destination)
        0x00513775: "4531c0",
        0x08D092C3: "e83863d1f8",
        0x08D092E4: "e81763d1f8",
        # package 12c round 3: evidence windows (read-only; no patch there)
        0x00513745: "be01000000ba01000000b901000000e8",  # esi/edx/ecx = 1,1,1 then call 08ED15A0 (blend mode setter)
        0x0050CC44: "4889df4489ca4c89c14589cee8",         # 022ED9F0(rbx, ., flags = r9d, a4 = r8 = &0): the clear colour
        0x00514DFE: "ba0100000031c9",                     # 02F66F80 a3 = 1 (with depth), a4 = 0
        0x08D0920A: "be09000000",                         # default selector 9
        0x08D09255: "e856a6d1f8",                         # call ApplyRetailUiMaterialSelection(esi = selector)
        # package 12c round 4: block A (ctx +0x2A0) evidence; read-only, no patch there
        0x01A1FBD2: "498b8658020000",                     # 01A1FA70: mov rax,[r14+258h] (ctx)
        0x01A1FBED: "c5fa1098a0020000",                   # vmovss xmm3,[rax+2A0h] (block A row 0 x)
        0x08EF3E00: "c6878002000001",                     # ctx transform setter: dirty byte +0x280 only
    })
    owned = ((viewport.SITE - ui.SHIFT, viewport.ORIGINAL), ui.RETURN, ui.SURFACE_DRAW,
             ui.CHILD_VIEWPORT_TAIL,
             *ui.CALLS, *ui.LEGACY_FRONTIERS, *ui.RING_FRONTIERS)
    occupied = sorted((va, va + len(bytes.fromhex(sig))) for va, sig, *_ in (*owned, *batches.CALLS))
    assert all(end <= right for (_, end), (right, _) in zip(occupied, occupied[1:])), occupied
    for va, original, callee, *_ in ui.CALLS:
        assert va + 5 + struct.unpack("<i", bytes.fromhex(original)[1:])[0] == callee
    known_patches = {viewport.SITE - ui.SHIFT, 0x00513D50, *(r[0] for r in ui.CALLS)}
    for name, read in [(ELF.name, elf_reader()), *((name, pe_reader(p)) for name, p in PES.items())]:
        for va, expected in windows.items():
            raw = bytes.fromhex(expected)
            actual = read(va, len(raw))
            if actual == raw:
                continue
            if name == "ps5-boot-current" and va in known_patches and actual[0] == 0xE9:
                dest = va + 5 + struct.unpack_from("<i", actual, 1)[0]
                assert read(dest, 5) == bytes.fromhex("488d642480"), (name, hex(va), hex(dest))
                continue
            raise AssertionError((name, hex(va), expected, actual.hex()))
    print(f"byte preflight: {len(windows)} windows verified on ELF and both staged PEs")


def selector_identity():
    """Selector 9 -> SF_BatchTexTG, from the ELF tables and the local FXDB (read-only)."""
    read = elf_reader()
    u32 = lambda va: struct.unpack("<I", read(va, 4))[0]
    fold = read(0x09EB82D0, 256)

    def name_hash(name):
        h = 0
        for c in name.encode():
            h = (1025 * (fold[c] + h)) & 0xFFFFFFFF
            h ^= h >> 6
        h = (9 * h) & 0xFFFFFFFF
        h ^= h >> 11
        return (32769 * h) & 0xFFFFFFFF

    # The same hash reproduces the two known rows (selector 1 -> row 0, selector 0x800000 -> row 676).
    assert name_hash("SF_TexTG") == u32(0x09EB9368 + 4 * 0) == 0x7B280C1D
    assert name_hash("SF_Solid") == u32(0x09EB9368 + 4 * 676) == 0x3B987BEE
    # Default restore selector 9 -> material row 196 (ApplyRetailUiMaterialSelection switch).
    assert name_hash("SF_BatchTexTG") == u32(0x09EB9368 + 4 * 196) == 0x240C0775
    assert u32(0x09EBBF90 + 4 * (196 - 100)) == 1      # HAL effect cache index of the Batch effect
    assert u32(0x09EBBF90 + 4 * (676 - 100)) == 7 and u32(0x09EAAFD0 + 8 * 9) == 145 and u32(0x09EAAFD0 + 8 * 9 + 4) == 101
    fxdb = ROOT / "target/ps5-fxdb-mounted-input.bin"
    if fxdb.exists():
        data = fxdb.read_bytes()
        assert data.count(b"SF_BatchTexTG\0") >= 1
        print("selector identity: 9 -> row 196 -> SF_BatchTexTG (effect-cache index 1), name present in the local FXDB")
    else:
        print("selector identity: 9 -> row 196 -> SF_BatchTexTG (FXDB not present, name check skipped)")

def fnv(data):
    h = 0xCBF29CE484222325
    for b in data:
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def batch_vertex_identity():
    """SF_BatchTexTG stages in the local FXDB (read-only): fingerprints and the decoded row arithmetic.

    Mirrors batch_textg::verify_vertex: the fragment stage equals SF_TexTG's (same header and code
    fingerprints), the vertex window [0x16c, 0x228) is the four-row table fetch (rows 4i+{1,0,3,2})
    followed by x*r.x + r.w + y*r.y for position rows 4i/4i+1 and UV rows 4i+2/4i+3.
    """
    fxdb = ROOT / "target/ps5-fxdb-mounted-input.bin"
    if not fxdb.exists():
        print("batch vertex identity: FXDB not present, skipped")
        return
    data = fxdb.read_bytes()
    vs, ps_h, ps = data[160452:161348], data[682604:682956], data[682956:683324]
    assert fnv(data[1603551:1603575]) == 0x8BC7D5EA1BF8C4E6, "pass record"
    assert fnv(data[160084:160452]) == 0x31EF5331F256D01C and fnv(vs) == 0xDDD77BB7A56D318B
    assert fnv(ps_h) == 0x3BAEF315937D0D5E and fnv(ps) == 0xA92E07B38D102895   # == SF_TexTG stage 87
    assert fnv(vs[:0x16C]) == 0xDFA3042CB346C7F6
    w = lambda pc: struct.unpack_from("<I", vs, pc)[0]
    assert (w(0x40), w(0x64)) == (0x7E240280, 0x7E2602F2)                     # v18 = 0, v19 = 1.0
    assert (w(0xE4), w(0xE8), w(0x160), w(0x164)) == (0xE0002000, 0x6B000000, 0xE0042000, 0x6A001001)
    assert (w(0x16C), w(0x170), w(0x174)) == (0x34020082, 0xD7460002, 0x02090500)   # v2 = (v0 << 2) + 2
    assert all((w(pc) >> 26, (w(pc) >> 18) & 0x7F, (w(pc) >> 14) & 3) == (0x37, 0x0E, 2) for pc in (0x1C0, 0x1C8, 0x1D0, 0x1D8))
    assert [w(pc + 4) for pc in (0x1C0, 0x1C8, 0x1D0, 0x1D8)] == [0x00080002, 0x04080004, 0x08080008, 0x0C08000C]
    assert (w(0x1E4), w(0x1E8)) == (0xD5410000, 0x040E0110)                    # v0 = v16 * v0 + v3
    assert [w(pc) for pc in (0x1F0, 0x1F8, 0x200, 0x204, 0x208, 0x20C, 0x210)] == [
        0x3E0E2104, 0x3E162108, 0x3E1E210C, 0x3E000311, 0x3E0E0B11, 0x3E161311, 0x3E1E1B11]
    assert (w(0x214), w(0x218), w(0x21C), w(0x220), w(0x224)) == (0xF80008CF, 0x13120007, 0xF8000203, 0x00000B0F, 0xBF810000)
    print("batch vertex identity: SF_BatchTexTG VS 92 = four-row table fetch (4i+{1,0,3,2}), PS 87 == SF_TexTG PS")


def thunk_fixture():
    k = C.WinDLL("kernel32")
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    base = k.VirtualAlloc(None, 0x05400000, 0x3000, 0x40)
    assert base
    code, iat, spy, stock, harness, exit_, data = (0x01A00000 + i * 0x1000 for i in range(7))
    receiver, rbp, pair = data + 0x1000, data + 0xB000, data + 0xC000
    fields = {name: data + i * 8 for i, name in enumerate(
        ("rsp", "status", "native", "stock_ret", "stock_rax", "a0", "a1", "a2", "a3", "a4", "a5", "ymm", "ymm_hi",
         "got_rax", "got_r8", "got_r9", "got_r10", "got_ymm", "pad1", "pad2", "pad3")
    )}

    def put(rva, value):
        b = bytes.fromhex(value) if isinstance(value, str) else bytes(value)
        C.memmove(base + rva, b, len(b))

    def word(rva, value=None):
        cell = C.c_uint64.from_address(base + rva)
        if value is not None:
            cell.value = value
        return cell.value

    def rip(start, op, dest):
        a = bytes.fromhex(op)
        return a + struct.pack("<i", dest - start - len(a) - 4)

    def script(start, pairs):
        buf = bytearray()
        for op, dest in pairs:
            buf += bytes.fromhex(op) if dest is None else rip(start + len(buf), op, dest)
        put(start, buf)

    def field(name, value=None):
        return word(fields[name], value)

    traps = []
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @handler_type
    def handler(p):
        ip = C.c_uint64.from_address(p[1] + 0xF8)
        if (C.c_uint32.from_address(p[0]).value != 0xC000001D
                or not base + code <= ip.value < base + code + 0x1000
                or C.string_at(ip.value, 2) != b"\x0f\x0b"):
            return 0
        traps.append(ip.value)
        ip.value = base + exit_
        return -1

    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, handler_type]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    veh = k.AddVectoredExceptionHandler(1, handler)
    assert veh
    try:
        word(iat, base + spy)
        script(spy, [(op, fields[f"a{i}"]) for i, op in enumerate(("48893d", "488935", "488915", "48890d", "4c8905", "4c890d"))]
               + [("ff05", fields["native"]), ("8b05", fields["status"]), ("c3", None)])
        script(stock, [("488905", fields["stock_rax"]), ("488b0424", None),
                       ("488905", fields["stock_ret"]), ("c3", None)])
        script(exit_, [("488b25", fields["rsp"]), ("4881c480000000415e415f415c5f5e5d5bc3", None)])
        # Frame shape: preserve host nonvolatiles, reserve space and put packet at guest [rsp+60].
        scratch, rbpcell, paircell, raxcell, rdicell, rcxcell, rdxcell, r13cell = (data + 0xF0 + 8*i for i in range(8))
        for addr, value in [(scratch, base + receiver), (rbpcell, base + rbp), (paircell, base + pair),
                            (raxcell, 0x69), (rdicell, 0), (rcxcell, 0x2222), (rdxcell, 0x1111), (r13cell, 0x1313)]:
            word(addr, value)
        surface_vtable = data + 0xD000
        # r99: R14 is saved too and carries the receiver (complex-mesh emit HAL register).
        script(harness, [("5355565741544157415648 81ec80000000".replace(" ", ""), None), ("488925", fields["rsp"]),
                         ("488b1d", scratch), ("4989de", None), ("488b2d", rbpcell), ("488b35", paircell),
                         ("4989f44989f7", None), ("488b3d", rdicell),
                         ("488b0d", rcxcell), ("488b15", rdxcell), ("4c8b2d", r13cell), ("4889742460", None), ("c5fa6f05", fields["ymm"]),
                         ("488b05", raxcell), ("4c8d0d", surface_vtable), ("e9", code)])
        run = C.CFUNCTYPE(None)(base + harness)

        def invoke(status, *, parent=ui.CALLER_RETURN):
            word(rbp + 8, base + parent + ui.SHIFT)
            num = len(traps)
            for name in ("native", "stock_ret", "stock_rax"):
                field(name, 0)
            field("status", status)
            run()
            return len(traps) - num, field("native"), field("stock_ret")

        for row in ui.CALLS:
            va, _, callee, slot, kind = row
            link = va + ui.SHIFT + 5
            put(code, ui.build_gate(code, row, iat).finish())
            put(link, rip(link, "e9", exit_))
            target = callee + ui.SHIFT
            put(target, rip(target, "e9", stock))
            if kind == ui.TARGET:
                rejoin = ui.TARGET_REJOIN + ui.SHIFT
                put(rejoin, rip(rejoin, "e9", exit_))
                # Status 1 must not reach the immediate, null-context successor.
                put(link, "0f0b")
                script(stock, [("488905", fields["stock_rax"]), ("488b0424", None),
                               ("488905", fields["stock_ret"]), ("e9", exit_)])
            else:
                script(stock, [("488905", fields["stock_rax"]), ("488b0424", None),
                               ("488905", fields["stock_ret"]), ("c3", None)])
            assert invoke(2, parent=0) == (0, 0, base + link) and field("stock_rax") == 0x69
            word(receiver + slot, 1)
            assert invoke(2) == (0, 0, base + link) and field("stock_rax") == 0x69
            word(receiver + slot, 0)
            # RESTORE (armed, status 1) now runs the stock 00510D00 with the exact
            # return word; the other operations rejoin or return as before.
            assert invoke(1) == ((0, 1, base + link) if kind == ui.RESTORE else (0, 1, 0))
            assert [field(f"a{i}") for i in range(5)] == [base, base + receiver, base + rbp, kind, base + pair]
            assert invoke(2) == (1, 1, 0)
            assert invoke(3) == (1, 1, 0)
            if kind == ui.RING:
                put(code, ui.build_gate(code, row, iat, live_ring=True).finish())
                script(target + 8, [("488905", fields["stock_rax"]), ("488b4508", None),
                                    ("488905", fields["stock_ret"]), ("415e415f5dc3", None)])
                assert invoke(3) == (0, 1, base + link) and field("stock_rax") == 0x69
                assert invoke(3, parent=0) == (0, 0, base + link)

        word(surface_vtable + 0x230, base + stock)
        link = ui.SURFACE_DRAW[0] + ui.SHIFT + len(bytes.fromhex(ui.SURFACE_DRAW[1]))
        put(link, rip(link, "e9", exit_))
        put(code, ui.build_surface_frontier(code).finish())
        assert invoke(1) == (1, 0, 0)
        assert invoke(1, parent=0) == (0, 0, base + link) and field("stock_rax") == 0x69
        word(receiver + 0x258, 1)
        assert invoke(1) == (0, 0, base + link) and field("stock_rax") == 0x69
        word(receiver + 0x258, 0)

        for row in ui.RING_FRONTIERS:
            va, sig, callee, optional_slot = row
            if optional_slot is not None:
                # r101: the +FD8 / +FE0 cache unlock goes through the op-3 bridge.
                put(code, ui.build_frontier(code, row, ring=True, log_iat=iat).finish())
                link = va + ui.SHIFT + len(bytes.fromhex(sig))
                put(link, rip(link, "e9", exit_))
                word(receiver + optional_slot, base + data + 0xE000)
                for parent in (0x00512F20, ui.RING_CALLER_RETURNS[1]):
                    assert invoke(1, parent=parent) == (0, 1, 0), hex(va)   # admitted: stock replay
                    assert [field(f"a{i}") for i in range(4)] == [base, ui.UNLOCK_OP, va, base + receiver]
                    assert invoke(2, parent=parent) == (1, 2, 0), hex(va)   # refused + frontier log, UD2
                assert invoke(2, parent=0) == (0, 0, 0)                     # unrelated caller: stock
                word(receiver + 0x9BA0, 1)
                assert invoke(2, parent=0x00512F20) == (0, 0, 0)            # live console context: stock
                word(receiver + 0x9BA0, 0)
                word(receiver + optional_slot, 0)
                assert invoke(2, parent=0x00512F20) == (0, 0, 0)            # null slot: stock skips
                continue
            put(code, ui.build_frontier(code, row, ring=True).finish())
            link = va + ui.SHIFT + len(bytes.fromhex(sig))
            put(link, rip(link, "e9", exit_))
            if callee is not None:
                # Real target can be beyond the fixture mapping. Redirect
                # its generated relative transfer to the local stock probe.
                t = ui.build_frontier(code, row, ring=True)
                t.fixups = [(offset, stock if dest == callee + ui.SHIFT else dest)
                            for offset, dest in t.fixups]
                put(code, t.finish())
            if optional_slot is not None:
                word(receiver + optional_slot, 1)
            assert invoke(0, parent=0x00512F20) == (1, 0, 0)
            # r78: the explicit-state ring caller 005141C6 is admitted the same way.
            assert invoke(0, parent=ui.RING_CALLER_RETURNS[1]) == (1, 0, 0)
            # Unrelated caller replays the original setup or calls stock.
            assert invoke(0, parent=0) == (0, 0, base + link if callee is not None else 0)
            # A live console context [HAL+9BA0] keeps the stock ring.
            word(receiver + 0x9BA0, 1)
            assert invoke(0, parent=0x00512F20) == (0, 0, base + link if callee is not None else 0)
            word(receiver + 0x9BA0, 0)
            if optional_slot is not None:
                word(receiver + optional_slot, 0)
                assert invoke(0, parent=0x00512F20) == (0, 0, 0)

        # r78: item vcalls are admitted only for the mapped complex-mesh methods.
        for row in ui.RING_VCALLS:
            va, sig, targets = row
            built = ui.build_ring_vcall(code, row, log_iat=iat).finish()
            assert b"\x0f\x0b" not in bytes(built), hex(va)      # r333: no UD2 arm
            put(code, built)
            link = va + ui.SHIFT + len(bytes.fromhex(sig))
            put(link, rip(link, "e9", exit_))
            for target in targets:
                word(raxcell, base + target + ui.SHIFT)
                got = invoke(0, parent=0x00512F20)
                assert got == (0, 0, 0), (hex(target), got)
            # r333: any other target logs (op 4, site, target) once and runs stock.
            word(raxcell, base + 0x1234)
            assert invoke(0, parent=0x00512F20) == (0, 1, 0), hex(va)
            assert [field(f"a{i}") for i in range(4)] == [base, ui.VCALL_TARGET_OP, va, base + 0x1234], hex(va)
            assert invoke(0, parent=0) == (0, 0, 0)
            word(raxcell, 0x69)

        # r99: the batch flush 005126D0 and the complex-mesh emit side paths stop
        # only under a null console context; the flush's item vcalls admit the
        # complex-mesh methods; slot rows stop only for a nonnull callback.
        assert [r[0] for r in ui.FLUSH_FRONTIERS] == [0x005127AE, 0x005129AA, 0x005129C8, 0x00512B0E,
                                                     0x005129E1, 0x00512A01, 0x00512AD3, 0x00512AF3]
        assert [r[0] for r in ui.EMIT_SIDE_FRONTIERS] == [0x01A1FF3C, 0x01A1FF60]
        assert [r[0] for r in ui.FLUSH_FRONTIERS if r[2] == "unlock"] == [0x005129E1, 0x00512A01, 0x00512AD3, 0x00512AF3]
        assert [(r[0], r[3]) for r in ui.RING_FRONTIERS if r[3] is not None] == [(0x00514121, 0xFD8), (0x00514141, 0xFE0)]
        for rows, reg in ((ui.FLUSH_FRONTIERS, "rbx"), (ui.EMIT_SIDE_FRONTIERS, "r14")):
            for row in rows:
                va, sig, kind, arg = row
                t = ui.build_null_frontier(code, row, hal_reg=reg, log_iat=iat if kind in ("unlock", "vcall") else None)
                if kind == "call":
                    t.fixups = [(offset, stock if dest == arg + ui.SHIFT else dest) for offset, dest in t.fixups]
                put(code, t.finish())
                link = va + ui.SHIFT + len(bytes.fromhex(sig))
                put(link, rip(link, "e9", exit_))
                passed = base + link if kind == "call" else 0
                if kind == "unlock":
                    # r101: admitted by the op-3 bridge (status 1) -> stock; refused (2) -> log + UD2.
                    word(receiver + arg, base + data + 0xE000)
                    assert invoke(1, parent=0) == (0, 1, 0), hex(va)
                    assert [field(f"a{i}") for i in range(4)] == [base, ui.UNLOCK_OP, va, base + receiver]
                    assert invoke(2, parent=0) == (1, 2, 0), hex(va)   # bridge refusal + frontier log
                    word(receiver + 0x9BA0, 1)
                    assert invoke(2, parent=0) == (0, 0, 0), hex(va)
                    word(receiver + 0x9BA0, 0)
                    word(receiver + arg, 0)
                    assert invoke(2, parent=0) == (0, 0, 0), hex(va)
                    continue
                if kind == "vcall":
                    for target in arg:
                        word(raxcell, base + target + ui.SHIFT)
                        assert invoke(0, parent=0) == (0, 0, 0), (hex(va), hex(target))
                    # r333: a non-listed target is logged (op 4: site, target) and the
                    # thunk continues into the stock instructions that hold `call rax`.
                    word(raxcell, base + 0x1234)
                    assert invoke(0, parent=0) == (0, 1, 0), hex(va)
                    assert [field(f"a{i}") for i in range(4)] == [base, ui.VCALL_TARGET_OP, va, base + 0x1234], hex(va)
                    body = bytes(t.finish())
                    assert b"\x0f\x0b" not in body, hex(va)
                    stock_tail = bytes.fromhex(sig) + b"\xe9"
                    at = body.rindex(stock_tail)
                    jmp = at + len(stock_tail)
                    resume = t.base + jmp + 4 + struct.unpack_from("<i", body, jmp)[0]
                    assert resume == va + ui.SHIFT + len(bytes.fromhex(sig)), hex(va)   # then 005129B1/`call rax`
                    word(receiver + 0x9BA0, 1)
                    assert invoke(0, parent=0) == (0, 0, 0), hex(va)
                    word(receiver + 0x9BA0, 0)
                    word(raxcell, 0x69)
                    continue
                assert invoke(0, parent=0) == (1, 0, 0), hex(va)
                word(receiver + 0x9BA0, 1)
                assert invoke(0, parent=0) == (0, 0, passed), hex(va)
                word(receiver + 0x9BA0, 0)
                word(raxcell, 0x69)

        for row in ui.LEGACY_FRONTIERS:
            va, sig, test_reg, callee = row
            if test_reg == "tls":
                continue  # would require mutating the process's Windows TLS table
            t = ui.build_frontier(code, row)
            put(code, t.finish())
            link = va + ui.SHIFT + len(bytes.fromhex(sig))
            put(link, rip(link, "e9", exit_))
            if callee is not None:
                target = callee + ui.SHIFT
                put(target, rip(target, "e9", stock))
            addr = {"rdi": rdicell, "rax": raxcell, "rbx": scratch}[test_reg]
            original = word(addr)
            word(addr, 0)
            assert invoke(0) == (1, 0, 0)
            word(addr, base + receiver)
            assert invoke(0) == (0, 0, base + link if callee is not None else 0)
            word(addr, original)

        # 00515217: any null-context caller publishes the stock viewport via op 2.
        site, signature, epilogue = ui.CHILD_VIEWPORT_TAIL
        t = ui.build_child_viewport_tail(code, iat).finish()
        assert bytes.fromhex("48394508") not in t  # no cmp [rbp+8],rax
        put(code, t)
        link = site + ui.SHIFT + len(bytes.fromhex(signature))
        script(link, [("488905", fields["stock_rax"]), ("e9", exit_)])
        put(epilogue + ui.SHIFT, rip(epilogue + ui.SHIFT, "e9", exit_))
        word(rdicell, base + receiver)
        word(rbp, 0x4321)  # frame-cookie for telemetry only; no child-local dereference
        for parent in (0x00514B57, 0x0050CC71, 0x005117BB):
            assert invoke(1, parent=parent) == (0, 1, 0)
            assert [field(f"a{i}") for i in range(6)] == [base, base + receiver, 0, 0x4321, 2, base + rbp]
        assert invoke(2, parent=0x0050CC71) == (1, 1, 0)
        word(receiver + 0x9BA0, 0x9876)
        assert invoke(2, parent=0x005117BB) == (0, 0, 0)
        assert field("stock_rax") == 0x9876
        word(receiver + 0x9BA0, 0)
        word(rbp, 0)
        word(rdicell, 0)

        # ---- package 12c: temporary target producer, setup, ctx skip, block A, typed draw ----
        def capture_link(at):
            script(at, [("488905", fields["got_rax"]), ("4c8905", fields["got_r8"]), ("4c890d", fields["got_r9"]),
                        ("4c8915", fields["got_r10"]), ("c5fe7f05", fields["got_ymm"]), ("e9", exit_)])

        # 00514E2F: the stock 02F66F80 runs first, then (image, renderer, dims, surface).
        site = ui.TEMP_ACQUIRE[0] + ui.SHIFT
        link = site + 5
        put(code, ui.build_temp_acquire(code, iat).finish())
        script(ui.TEMP_ACQUIRE[2] + ui.SHIFT, [("48b8" + (0x7700).to_bytes(8, "little").hex(), None), ("c3", None)])
        capture_link(link)
        word(rbp - 0x60, 0x0000_0010_0000_0020)
        for status, want in ((1, (0, 1, 0)), (0, (0, 1, 0)), (2, (1, 1, 0))):
            field("got_rax", 0)
            assert invoke(status) == want
            assert [field(f"a{i}") for i in range(4)] == [base, base + receiver, 0x0000_0010_0000_0020, 0x7700]
            if status != 2:
                assert field("got_rax") == 0x7700  # the stock surface survives the bridge

        # 0050CB8E: null-ctx arm of 0050C0F0, only for the 00514E8A caller.
        site = ui.TEMP_BEGIN_SITE[0] + ui.SHIFT
        link = site + 12
        put(code, ui.build_temp_begin(code, iat).finish())
        put(link, rip(link, "e9", exit_))
        rejoin = ui.TEMP_BEGIN_REJOIN + ui.SHIFT
        capture_link(rejoin)
        callee = 0x034668A0 + ui.SHIFT
        put(callee, rip(callee, "e9", stock))
        script(stock, [("488905", fields["stock_rax"]), ("488b0424", None), ("488905", fields["stock_ret"]), ("c3", None)])
        word(r13cell, 0x4242)
        word(rbp - 0xC4, 8)
        word(rbp - 0xD8, 0x5555)
        word(rbp - 0xF0, base + data + 0x800)
        word(receiver + 0x258, 0)
        word(receiver + 0x118C, 0)
        assert invoke(1, parent=ui.TEMP_BEGIN_RETURN) == (0, 1, 0)
        assert [field(f"a{i}") for i in range(5)] == [base, base + receiver, 0x4242, 8, base + data + 0x800]
        assert (field("got_r9") & 0xFFFFFFFF, field("got_r8"), field("got_r10")) == (8, 0x5555, 0x4242)
        assert word(receiver + 0x118C) & 0xFF == 1  # the CPU store of 0050CC26
        assert invoke(1, parent=0) == (1, 0, 0)  # unrelated caller: focused UD2 before any bridge call
        assert invoke(2, parent=ui.TEMP_BEGIN_RETURN) == (1, 1, 0)
        # r78: +0x258 is the CPU MatrixState of a live HAL; only a console context
        # [HAL+9BA0] keeps the stock-only begin.
        word(receiver + 0x258, 1)
        got = invoke(1, parent=ui.TEMP_BEGIN_RETURN)
        assert got[:2] == (0, 1), got
        word(receiver + 0x258, 0)
        word(receiver + 0x9BA0, 1)  # console context: the replayed mov+call 034668A0
        traps_, native_, stock_ret_ = invoke(1, parent=0)  # the replay is a real call from the thunk
        assert (traps_, native_) == (0, 0) and stock_ret_ != 0
        word(receiver + 0x9BA0, 0)

        # 00510DE9: skip only the ctx block of 00510D00, continue at the CPU part.
        site = ui.RESTORE_POP_SITE[0] + ui.SHIFT
        link = site + 7
        put(code, ui.build_restore_pop(code, iat).finish())
        put(link, rip(link, "e9", exit_))
        capture_link(ui.RESTORE_POP_REJOIN + ui.SHIFT)
        assert invoke(1) == (0, 1, 0) and [field("a0"), field("a1"), field("a2")] == [base, base + receiver, base + rbp]  # r83: RBP = 00510D00 frame
        assert invoke(2) == (1, 1, 0)
        word(receiver + 0x258, 1)  # r78: MatrixState of a live HAL: native pop, then the CPU block stock
        assert invoke(1) == (0, 1, 0)
        word(receiver + 0x258, 0)
        word(receiver + 0x9BA0, 1)  # console context: stock
        assert invoke(1) == (0, 0, 0)
        word(receiver + 0x9BA0, 0)

        # 00513778: block A is written to [RDX] by the bridge, then loaded into YMM0.
        site = ui.RESTORE_POSITION_SITE[0] + ui.SHIFT
        link = site + 8
        put(code, ui.build_restore_position(code, iat).finish())
        capture_link(link)
        block, stale = data + 0x900, data + 0x1100
        put(block, bytes(range(1, 33)))
        put(stale + 0x2A0, bytes(range(101, 133)))
        word(rdxcell, base + block)
        word(rcxcell, 0)
        assert invoke(1) == (0, 1, 0)
        assert [field(f"a{i}") for i in range(3)] == [base, base + receiver, base + block]
        assert C.string_at(base + fields["got_ymm"], 32) == bytes(range(1, 33))
        assert invoke(2) == (1, 1, 0)
        word(rcxcell, base + stale)  # a legacy ctx exists: the stock load of ctx+0x2A0
        assert invoke(1) == (0, 0, 0) and C.string_at(base + fields["got_ymm"], 32) == bytes(range(101, 133))
        word(rcxcell, 0x2222)
        word(rdxcell, 0x1111)

        # 005137F7 with the native draw bridge: (image, renderer, texture, A, B).
        link = ui.SURFACE_DRAW[0] + ui.SHIFT + len(bytes.fromhex(ui.SURFACE_DRAW[1]))
        put(link, rip(link, "e9", exit_))
        put(code, ui.build_surface_frontier(code, iat).finish())
        assert invoke(1) == (0, 1, 0)
        assert [field(f"a{i}") for i in range(5)] == [base, base + receiver, base + pair, 0x1111, 0x2222]
        assert invoke(2) == (1, 1, 0)
        assert invoke(1, parent=0) == (0, 0, base + link) and field("stock_rax") == 0x69
        # r181: the queued route (00512B40 returning to 0050742B) is the same ordered frame.
        assert ui.QUEUED_CALLER_RETURN == 0x0050742B
        assert invoke(1, parent=0x0050742B) == (0, 1, 0)
        word(receiver + 0x258, 1)
        assert invoke(1) == (0, 0, base + link)
        word(receiver + 0x258, 0)

        # r78 child begin (0050E138 op 0 / 0050E4AB op 1) on an initialised HAL: a
        # non-zero +0x258 is its CPU MatrixState and must not refuse; only +9BA0
        # (the console context) selects the stock replay.
        for op, (va, original, rejoin, caller) in enumerate(ui.CHILD_BEGIN_SITES):
            put(code, ui.build_child_begin(code, op, iat).finish())
            for at in (va + ui.SHIFT + len(bytes.fromhex(original)), rejoin + ui.SHIFT):
                put(at, rip(at, "e9", exit_))
            for matrix in (0, 1):
                word(receiver + 0x258, matrix)
                assert invoke(1, parent=caller) == (0, 1, 0), (op, matrix)
                assert [field(f"a{i}") for i in range(4)] == [base, base + receiver, base + rbp, op]
                assert invoke(2, parent=caller) == (1, 1, 0)
                assert invoke(1, parent=0) == (1, 0, 0)   # foreign frame: focused trap
                word(receiver + 0x9BA0, 1)
                assert invoke(1, parent=caller) == (0, 0, 0)   # live console context: stock replay
                word(receiver + 0x9BA0, 0)
            word(receiver + 0x258, 0)
        print("child begin: +0x258 MatrixState admitted at both sites, +9BA0 replays stock")

        for cell in (rcxcell, rdxcell, r13cell):  # the pre-12c sites ran with these registers clear
            word(cell, 0)
        put(code, ui.build_end(code, iat).finish())
        link = ui.RETURN[0] + ui.SHIFT + 5
        put(link, rip(link, "e9", exit_))
        assert invoke(0) == (0, 1, 0)
        assert invoke(1) == (0, 1, 0)
        assert [field(f"a{i}") for i in range(2)] == [base, base + rbp]
        assert invoke(2) == (1, 1, 0)
        assert invoke(2, parent=0) == (0, 0, 0)
        assert invoke(1, parent=0x0050742B) == (0, 1, 0)   # r181 queued route served

        put(code, viewport.build_ordered_viewport_thunk(code, iat, ui_context=True).finish())
        link = viewport.SITE + len(bytes.fromhex(viewport.ORIGINAL))
        put(link, rip(link, "e9", exit_))
        chain = (ui.CALLER_RETURN, viewport.RET_018E4A50[0], viewport.ORDERED_RECORD_RETURNS[0],
                 viewport.RECORD_WALKER_RETURN, viewport.ROOT_RETURN)
        for i, ret in enumerate(chain):
            f = rbp + i * 0x20
            word(f, base + f + 0x20)
            word(f + 8, base + ret + ui.SHIFT)
        # Read the saved XMM0 inside the bridge, before the thunk releases its spill.
        begin_spy = spy + 0x100
        seen = data + 0x200
        script(begin_spy, [("c5fa6f01", None), ("c5fa7f05", seen), ("e9", spy)])
        word(iat, base + begin_spy)
        pattern = bytes(range(16))
        put(fields["ymm"], pattern)
        assert invoke(1) == (0, 1, 0)
        assert C.string_at(base + seen, 16) == pattern
        assert [field(f"a{i}") for i in (0, 1, 2, 4, 5)] == [base, base + receiver, base + pair, base + rbp, base + pair]
        assert field("a3") & 31 == 0
        assert invoke(2) == (1, 1, 0)
        # r181: no call-chain admission; any 00512B40 caller reaches the bridge, which decides
        # the route from [RBP+8] (direct / queued 0050742B / other) and logs any refusal.
        assert invoke(1, parent=0) == (0, 1, 0)
    finally:
        k.RemoveVectoredExceptionHandler(veh)
        k.VirtualFree(base, 0, 0x8000)
    print("x64 ABI: begin arguments, exact stock return words/rax, all gate outcomes, epilogue and UD2 verified")


def integrated_attach(dll, base_commit=None):
    scratch = Path(os.environ["BH_AGENT_WORKSPACE"]) if "BH_AGENT_WORKSPACE" in os.environ else Path.home() / "AppData/Local/hermes/cache/scratch"
    with tempfile.TemporaryDirectory(prefix="ui-context-", dir=scratch) as root:
        root = Path(root)
        modules = HERE
        if base_commit:
            repo_path = "tools/title-startup"
            archive = subprocess.check_output(["git", "archive", base_commit, repo_path], cwd=ROOT)
            with tarfile.open(fileobj=io.BytesIO(archive)) as bundle:
                bundle.extractall(root, filter="data")
            modules = root / repo_path
            for name in ("attach_ps5_ui_context.py", "attach_ps5_prim_menugaps.py"):
                shutil.copyfile(HERE / name, modules / name)
        original = (modules / "installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
        import_line = "from installers.ui.attach_ps5_prim_menugaps import install_ordered_viewport_guard\n"
        name_line = "        b\"skylinevice_publish_ordered_ui_viewport\",\n"
        assert original.count(import_line) == original.count(name_line) == 1
        context_import = "from installers.ui.attach_ps5_ui_context import EXPORTS as UI_CONTEXT, install_ui_context\n"
        integrated = original
        if context_import not in original:
            integrated = original.replace(import_line, import_line + context_import)
            integrated = integrated.replace(name_line, name_line + "        *UI_CONTEXT,\n")
            start = integrated.index("    install_ordered_viewport_guard(scene_code, scene_code_rva, export_iat_rva, app_retarget)")
            end = integrated.index("    # This one stock sentinel", start)
            integrated = integrated[:start] + (
                "    install_ordered_viewport_guard(scene_code, scene_code_rva, export_iat_rva, app_retarget, ui_context=True)\n"
                "    install_ui_context(scene_code, scene_code_rva, export_iat_rva, app_retarget)\n\n"
            ) + integrated[end:]
        else:
            assert original.count(context_import) == 1 and original.count("        *UI_CONTEXT,\n") == 1
        # Run the actual full script with only the local integration delta. Keep
        # __file__ anchored at the repository for its relative paths.
        script = root / "attach-integrated.py"
        output = root / "retail-ui-context.exe"
        script.write_text(integrated, encoding="utf-8")
        env = os.environ.copy()
        env["PYTHONPATH"] = str(modules)
        subprocess.run([sys.executable, "-c",
                        "import sys; p=sys.argv.pop(1); sys.argv.pop(0); __file__=sys.argv[0]; exec(compile(open(p, encoding='utf-8').read(), __file__, 'exec'))",
                        str(script), str(modules / "installers/abi/attach_ps5_arena.py"), str(PES["ps5-boot-current"]), str(output)],
                       env=env, cwd=ROOT, check=True)
        read = pe_reader(output)
        for va in (viewport.SITE - ui.SHIFT, ui.RETURN[0], ui.SURFACE_DRAW[0], ui.TEMP_ACQUIRE[0], ui.TEMP_BEGIN_SITE[0],
                   ui.RESTORE_POP_SITE[0], ui.RESTORE_POSITION_SITE[0], *(row[0] for row in ui.CALLS)):
            assert read(va, 1) == b"\xe9", hex(va)
        imports = subprocess.check_output(["llvm-readobj", "--coff-imports", str(output)], text=True)
        assert all(name.decode() in imports for name in ui.EXPORTS)
        if dll:
            exports = subprocess.check_output(["llvm-readobj", "--coff-exports", str(dll)], text=True)
            import re
            titles = set(re.findall(r"Symbol: (skylinevice_\w+)", imports))
            names = set(re.findall(r"Name: (skylinevice_\w+)", exports))
            assert titles and not titles - names, sorted(titles - names)
            print(f"all {len(titles)} skylinevice imports match the private DLL")
        print("full staged attach: ordered UI windows and imports verified; title not executed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--integrate", action="store_true")
    parser.add_argument("--dll", type=Path, help="compare private DLL exports during full attach")
    parser.add_argument("--base-commit", help="pin the attach dependency set while other workers edit the tree")
    args = parser.parse_args()
    preflight()
    selector_identity()
    batch_vertex_identity()
    thunk_fixture()
    if args.integrate or args.dll or args.base_commit:
        integrated_attach(args.dll, args.base_commit)
