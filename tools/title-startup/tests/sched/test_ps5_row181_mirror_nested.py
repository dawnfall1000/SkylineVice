"""Row 181 Cut B: mirror arm of the shared 0386E900 cuts, executed offline.

Byte-checks every cut of both installers against the original ELF and the
stock PE, then runs the newly emitted x64 in a synthetic Windows mapping with
capturing stand-ins for the Rust exports. Never launches retail and does not
establish real allocation or title consumption.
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
import mmap
from pathlib import Path
import struct

import installers.sched.attach_ps5_row180_nested_subsurface as bank
import installers.vkcore.attach_ps5_row181_mirror as mirror
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.sched.test_ps5_row180_nested_subsurface import readers

B = bank._BASE
CELL = mirror._MIRROR_OWNER_CELL + B
TRAP = 0x7E57_0BAD_0000_00A6


def run(read_elf, read_stock, read_stage):
    scene, iats, patches = bytearray(), {}, {}
    scene_rva, iat_rva, reg_rva = 0x10100000, 0x10110000, 0x10120000

    def iat(name):
        return iats.setdefault(name, iat_rva + len(iats) * 8)

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b"\xe9"
        patches[rva] = (target, bytes.fromhex(original))

    mirror.install_row181_mirror(scene, scene_rva, iat, patch)
    first_shared = scene_rva + len(scene)
    bank.install_row180_nested_subsurface(scene, scene_rva, iat, patch, read_elf)
    scene_end = scene_rva + len(scene)

    # One owner per byte: both installers together, original ELF == stock PE.
    spans = sorted((rva, rva + len(original)) for rva, (_, original) in patches.items())
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlapping cuts"
    for rva, (_, original) in patches.items():
        assert read_elf(rva, len(original)) == original, f"ELF differs at {rva - B:#010x}"
        assert read_stock(rva, len(original)) == original, f"stock PE differs at {rva - B:#010x}"
    for site, original in (*bank._ANCHORS, *mirror.MIRROR_NESTED_ANCHORS):
        raw = bytes.fromhex(original)
        assert read_elf(site + B, len(raw)) == raw == read_stock(site + B, len(raw))
    assert all(site + B in patches for site, _ in mirror._OWNER_READS)
    print(f"{len(patches)} non-overlapping cuts and {len(bank._ANCHORS) + 3} anchors match "
          "the original ELF and the stock PE")

    views = [site for site, _ in bank._BUFFER_VIEWS]
    shared = {0x0386E98C, 0x0386E9BD, 0x0386ED5A, 0x0386EE38, *views,
              *(site for site, _ in bank._BUFFERS)}
    assert len(shared) == 20 and len(views) == 8
    if read_stage is not None:
        # Informational: the previously staged emitter, read through its JMPs.
        defect, fresh = bytes.fromhex("4989d04889fa4889de"), 0
        for site in views:
            jump = read_stage(site + B, 5)
            assert jump[0] == 0xE9, f"no staged hook at {site:#x}"
            target = site + B + 5 + struct.unpack("<i", jump[1:])[0]
            fresh += defect in read_stage(target, 0x400)
        reads = sum(read_stage(site + B, 1) == b"\xe9" for site, _ in mirror._OWNER_READS)
        cold = read_stage(0x0386EE38 + B, 5)
        print(f"staged PE: {fresh}/8 alias thunks still marshal previous into R8; "
              f"{reads}/6 owner-load fences present; cold cut staged={cold[0] == 0xE9}")
    for site in views:
        target = patches[site + B][0]
        end = min((t for t, _ in patches.values() if t > target), default=scene_end)
        body = bytes(scene[target - scene_rva:end - scene_rva])
        assert bytes.fromhex("4989d0") not in body, "mirror arm still writes R8"
        assert body.count(bytes.fromhex("4889d14889fa4889de")) == 2

    kernel = C.WinDLL("kernel32", use_last_error=True)
    allocate = kernel.VirtualAlloc
    allocate.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    allocate.restype = C.c_void_p
    release = kernel.VirtualFree
    release.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong)
    base = allocate(None, 0x10130000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    def put(rva, body):
        for page in range(rva & -0x1000, (rva + len(body) + 0xfff) & -0x1000, 0x1000):
            if not allocate(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, bytes(body), len(body))

    def peek(rva, count):
        return struct.unpack(f"<{count}Q", C.string_at(base + rva, 8 * count))

    # reg+0x00: last callee capture; +0x80: continuation capture;
    # +0x100: harness RSP; +0x108: callee count.
    call_cap, cont_cap, saved_rsp, calls = reg_rva, reg_rva + 0x80, reg_rva + 0x100, reg_rva + 0x108
    flags_rva = reg_rva + 0x200  # host AtomicU8 stand-ins
    heap = reg_rva + 0x1000      # mirror's heap 0xA0 owner and its 0x40 child
    mirror_owner, mirror_child = base + heap, base + heap + 0x100
    row_owner, row_child = base + bank._OWNER + B, base + heap + 0x200
    exit_rva = reg_rva + 0x2180

    def stub(rva, value):
        """Capture six SysV registers, [rsp], [rsp+8] and RSP; return value."""
        t = _Thunk(rva)
        t.rel("4c8d15", call_cap)
        t.raw("49893a498972084989521049894a184d8942204d894a28")
        t.raw("488b042449894230488b44240849894238")
        t.raw("4989624049ff8208010000")  # [r10+40]=rsp; inc qword [r10+108]
        t.raw("48b8")
        t.code.extend(struct.pack("<Q", value))
        t.raw("c3")
        put(rva, t.code)

    def continuation(rva):
        """Record which title address resumed and the live registers there."""
        t = _Thunk(rva)
        t.raw("4c8d15f9ffffff")  # r10 = this address
        t.rel("4c8d1d", cont_cap)
        t.raw("4d891349897b0849897310498953184989" "4b204d8943284d894b3049895b3849894340")
        t.raw("ff642438")
        put(rva, t.code)

    def execute(site, chain, rbx, args, *, stack=(0x77, 0x88, 0x99), r12=0x123,
                resume=None, stock=None, natives=()):
        """Returns (rax, callee capture, continuation capture, callee count)."""
        put(reg_rva, b"\0" * 0x110)
        target, original = patches[site + B]
        for name, value in natives:
            code = reg_rva + 0x3000 + 0x80 * list(iats).index(name)
            stub(code, value)
            put(iats[name], struct.pack("<Q", base + code))
        if stock is not None:
            callee = site + B + 5 + struct.unpack("<i", original[1:])[0]
            stub(callee, stock)
        continuation((site + len(original) if resume is None else resume) + B)
        entry = reg_rva + 0x2000
        t = _Thunk(entry)
        t.raw("55535657415441554883ec68")  # save RBP/RBX/RSI/RDI/R12/R13
        t.raw("488d6c2440488d44245048894500")
        for ret, offset in zip(chain, ("48", "58"), strict=True):
            t.rel("488d05", ret + B)
            t.raw("48894424" + offset)
        for value, encoding in zip((*args, rbx, r12),
                                   ("48bf", "48be", "48ba", "48b9", "49b8", "49b9", "48bb", "49bc"),
                                   strict=True):
            t.raw(encoding)
            t.code.extend(struct.pack("<Q", value))
        t.raw("4d89e5")
        for offset, value in zip(("00", "08", "10"), stack, strict=True):
            t.raw("48b8")
            t.code.extend(struct.pack("<Q", value))
            t.raw("48894424" + offset)
        t.rel("488d05", exit_rva)
        t.raw("4889442438")
        t.rel("488925", saved_rsp)  # the scoped handler unwinds to this RSP
        t.rel("e9", target)
        assert len(t.code) < 0x180
        put(entry, t.code)
        put(exit_rva, bytes.fromhex("4883c468415d415c5f5e5b5dc3"))
        result = C.CFUNCTYPE(C.c_uint64)(base + entry)()
        return result, peek(call_cap, 9), peek(cont_cap, 9), peek(calls, 1)[0]

    trapped = []
    callback_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @callback_type
    def unwind_trap(pointers):
        record, context = pointers[:2]
        pc = C.c_uint64.from_address(context + 0xf8)
        if (C.c_uint32.from_address(record).value != 0xc000001d
                or not base + scene_rva <= pc.value < base + scene_end
                or C.string_at(pc.value, 2) != b"\x0f\x0b"):
            return 0
        trapped.append(pc.value - base)
        C.c_uint64.from_address(context + 0x78).value = TRAP
        C.c_uint64.from_address(context + 0x98).value = peek(saved_rsp, 1)[0]
        pc.value = base + exit_rva
        return -1

    add = kernel.AddVectoredExceptionHandler
    add.argtypes = (C.c_ulong, callback_type)
    add.restype = C.c_void_p
    remove = kernel.RemoveVectoredExceptionHandler
    remove.argtypes = (C.c_void_p,)

    def traps(*a, **k):
        """Intentional UD2 inside the emitted thunks, before any callee."""
        before = len(trapped)
        result, _, cont, count = execute(*a, **k)
        assert result == TRAP and len(trapped) == before + 1, "expected a UD2"
        assert count == 0 and cont[0] == 0, "trap path reached a callee or the title"
        return trapped[-1]

    def set_mirror(owner=None, child=None):
        put(heap, b"\0" * 0x300)
        put(heap + 0x98, struct.pack("<Q", mirror_child if child is None else child))
        put(CELL, struct.pack("<Q", mirror_owner if owner is None else owner))

    veh = None
    try:
        put(scene_rva, scene)
        put(bank._OWNER + B, b"\0" * 0x98 + struct.pack("<Q", row_child))
        put(flags_rva, b"\0" * 16)
        set_mirror()
        for index, name in enumerate((mirror._ACTIVE, mirror._NESTED_ACTIVE, bank._ACTIVE)):
            put(iats[name], struct.pack("<Q", base + flags_rva + index))
        veh = add(1, unwind_trap)
        assert veh
        ROW, NESTED, OTHER = bank._ROW, bank._NESTED, (0x0386E859, 0x0699C0E3)
        row_view = bank._ROW_EXPORTS["buffer_view"]
        mirror_view = bank._MIRROR_EXPORTS["buffer_view"]
        both = ((row_view, 0x1111), (mirror_view, 0x2222))
        # Distinct sentinels: RDI source, RSI descriptor, RDX previous alias,
        # RCX and R8 dead values the old thunk could have forwarded.
        SRC, DESC, PREV, RCX, R8, R9 = 0xD1D1, 0x5151, 0xD2D2, 0xC1C1, 0xB8B8, 0xB9B9
        for site in views:
            rejoin = base + site + B + 5
            for previous in (PREV, 0):
                regs = (SRC, DESC, previous, RCX, R8, R9)
                result, cap, cont, count = execute(site, NESTED, mirror_owner, regs, natives=both)
                assert count == 1 and cap[:4] == (site, mirror_owner, SRC, previous), hex(site)
                assert cap[3] not in (RCX, R8) and cap[4] == R8, "previous must arrive in RCX"
                assert cap[8] % 16 == 8, "callee entered with a misaligned stack"
                # Native result in RAX at exactly site+5, every live-in intact.
                assert result == 0x2222 and cont == (rejoin, *regs, mirror_owner, 0x2222)
                # Row 180's own arm is unchanged and keeps the same marshalling.
                result, cap, cont, count = execute(site, ROW, row_owner, regs, natives=both)
                assert count == 1 and cap[:4] == (site, row_owner, SRC, previous)
                assert result == 0x1111 and cont == (rejoin, *regs, row_owner, 0x1111)
            # NULL source without a prior alias: the stock alias constructor
            # (and its 0135E038 assertion) runs with untouched live-ins.
            regs = (0, DESC, 0, RCX, R8, R9)
            for chain, owner in ((NESTED, mirror_owner), (ROW, row_owner)):
                result, cap, cont, count = execute(site, chain, owner, regs, natives=both, stock=0x3333)
                assert count == 1 and cap[:8] == (*regs, rejoin, 0x77), hex(site)
                assert result == 0x3333 and cont[0] == rejoin and cont[7] == owner
            # NULL source with a prior alias must never be replayed by stock.
            ud2 = {traps(site, NESTED, mirror_owner, (0, DESC, PREV, RCX, R8, R9), natives=both)}
            # Invalid ownership on the admitted mirror ancestry.
            regs = (SRC, DESC, PREV, RCX, R8, R9)
            ud2.add(traps(site, NESTED, mirror_owner + 0x10, regs, natives=both))
            ud2.add(traps(site, NESTED, row_owner, regs, natives=both))
            ud2.add(traps(site, ROW, mirror_owner, regs, natives=both))
            set_mirror(owner=0)  # 064AEA2D published a failed (null) owner
            ud2.add(traps(site, NESTED, 0, regs, natives=both))
            ud2.add(traps(site, NESTED, mirror_owner, regs, natives=both))
            set_mirror()
            assert len(ud2) >= 4
            # Unrelated ancestry and owner: exact stock replay, no native call.
            for chain in ((0, 0), OTHER):
                result, cap, cont, count = execute(site, chain, 0x4242, regs, natives=both, stock=0x3333)
                assert count == 1 and cap[:8] == (*regs, rejoin, 0x77)
                assert result == 0x3333 and cont[0] == rejoin and cont[7] == 0x4242
        print("8 alias cuts: previous null/non-null in RCX, exact site+5 rejoin, stock "
              "NULL-source replay, prior-alias/ownership rejects and unrelated replay checked")

        # The other shared factories now also require the published owner.
        kinds = {0x0386E98C: "image", 0x0386E9BD: "image_view", 0x0386ED5A: "image",
                 **{site: "buffer" for site, _ in bank._BUFFERS}}
        regs = (0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6)
        for site, kind in kinds.items():
            natives = ((bank._ROW_EXPORTS[kind], 0x1111), (bank._MIRROR_EXPORTS[kind], 0x2222))
            resume = 0x0386E9F4 if kind == "image_view" else None
            result, cap, cont, count = execute(site, NESTED, mirror_owner, regs, natives=natives,
                                               resume=resume)
            expected = {
                0x0386E98C: (site, mirror_owner, 0xA4, 0x77, 0xA5, 0xA3),
                0x0386E9BD: (mirror_owner, 0x123, 0xA3),
                0x0386ED5A: (site, mirror_owner, 0x123, 0xA5, 0, 0xA3),
            }.get(site) or (site, mirror_owner,
                            *((0xA1, 0xA2, 0x99) if site < 0x0386EB9B else (0xA2, 0xA3, 0x77)))
            assert result == 0x2222 and count == 1 and cap[:len(expected)] == expected, hex(site)
            assert cont[0] == base + B + (resume or site + 5)
            traps(site, NESTED, mirror_owner + 0x10, regs, natives=natives, resume=resume)
        print("11 further shared factories: unchanged mirror ABIs behind the owner check")

        # Cold optional geometry child at 0386EE38.
        site, rejoin = 0x0386EE38, base + 0x0386EE3D + B
        cold = ((bank._GEOMETRY, 1), (bank._MIRROR_GEOMETRY, 1))
        recipe = (mirror_child, 0, 8, 16, 1, 4)
        for status in (1, 0):
            natives = ((bank._GEOMETRY, 0x55), (bank._MIRROR_GEOMETRY, status))
            result, cap, cont, count = execute(site, NESTED, mirror_owner, recipe, natives=natives)
            # Six stock registers unchanged; RBX is the seventh (stack) argument.
            assert count == 1 and cap[:6] == recipe and cap[7] == mirror_owner
            assert cap[8] % 16 == 8, "callee entered with a misaligned stack"
            # Stock AL test at 0386EE3D sees the native status; live-ins intact.
            assert result == status and cont == (rejoin, *recipe, mirror_owner, status)
            # Both banks coexist: row 180's arm still reaches only its export.
            natives = ((bank._GEOMETRY, status), (bank._MIRROR_GEOMETRY, 0x55))
            row_recipe = (row_child, 0, 8, 16, 1, 4)
            result, cap, cont, count = execute(site, ROW, row_owner, row_recipe, natives=natives)
            assert count == 1 and cap[:6] == row_recipe and cap[7] == row_owner
            assert result == status and cont == (rejoin, *row_recipe, row_owner, status)
        cold_traps = set()
        for status in (2, 0xFFFFFFFF):  # diagnostic status never resumes the title
            result, _, cont, count = execute(site, NESTED, mirror_owner, recipe,
                                             natives=((bank._MIRROR_GEOMETRY, status),))
            assert result == TRAP and count == 1 and cont[0] == 0
        del trapped[-2:]
        for index, wrong in ((1, 1), (2, 9), (3, 17), (4, 0), (5, 5), (0, mirror_child + 0x40), (0, 0)):
            changed = list(recipe)
            changed[index] = wrong
            cold_traps.add(traps(site, NESTED, mirror_owner, tuple(changed), natives=cold))
        for offset in range(0, 0x40, 8):  # the shell must still be 64 zero bytes
            put(heap + 0x100 + offset, struct.pack("<Q", 1 << 56))
            cold_traps.add(traps(site, NESTED, mirror_owner, recipe, natives=cold))
            put(heap + 0x100 + offset, b"\0" * 8)
        set_mirror(child=mirror_child + 0x40)  # RDI is not the published +0x98 child
        cold_traps.add(traps(site, NESTED, mirror_owner, recipe, natives=cold))
        set_mirror()
        cold_traps.add(traps(site, NESTED, mirror_owner + 0x10, recipe, natives=cold))
        cold_traps.add(traps(site, NESTED, row_owner, (row_child, 0, 8, 16, 1, 4), natives=cold))
        cold_traps.add(traps(site, ROW, mirror_owner, recipe, natives=cold))
        set_mirror(owner=0)
        cold_traps.add(traps(site, NESTED, 0, recipe, natives=cold))
        set_mirror()
        assert len(cold_traps) >= 4
        for chain in ((0, 0), OTHER):
            result, cap, cont, count = execute(site, chain, 0x4242, recipe, natives=cold, stock=0x3301)
            assert count == 1 and cap[:7] == (*recipe, rejoin)
            assert result == 0x3301 and cont[0] == rejoin and cont[7] == 0x4242
        print("cold 0386EE38: mirror and row 180 admissions reach separate exports with "
              "owner on the stack, AL true/false resumes 0386EE3D, 20 rejects, stock replay")

        # Owner-qualified fences around the mirror owner.
        def flags(pending=0, nested=0, row=0):
            put(flags_rva, bytes((pending, nested, row)))

        for site, original in mirror._OWNER_READS:
            flags(pending=1, row=1)  # unrelated owners do not fence these loads
            _, _, cont, count = execute(site, (0, 0), 0x4242, (1, 2, 3, 4, 5, 6))
            loaded = cont[2] if original[4:6] == "35" else cont[1]
            assert count == 0 and cont[0] == base + site + B + 7 and loaded == mirror_owner
            flags(nested=1)
            traps(site, (0, 0), 0x4242, (1, 2, 3, 4, 5, 6))
        for site in (0x0699E602, 0x064AF26E):
            flags(row=1)
            result, cap, cont, count = execute(site, (0, 0), mirror_owner, (1, 2, 3, 4, 5, 6), stock=0x3302)
            assert count == 1 and cap[:7] == (1, 2, 3, 4, 5, 6, base + site + B + 5)
            assert result == 0x3302 and cont[0] == base + site + B + 5
            for state in ({"pending": 1}, {"nested": 1}, {"pending": 1, "nested": 1}):
                flags(**state)
                traps(site, (0, 0), mirror_owner, (1, 2, 3, 4, 5, 6), stock=0x3302)
        flags()
        print("6 owner-load fences and 2 retirement/reload fences: stock when clear, "
              "UD2 once the mirror nested bank is native")
        assert first_shared <= min(trapped[:48]) and len(set(trapped)) > 40
        print(f"{len(trapped)} intentional UD2 stops at {len(set(trapped))} distinct thunk addresses; "
              "no unexpected fault")
    finally:
        if veh:
            assert remove(veh)
        release(base, 0, 0x8000)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("elf", type=Path)
    parser.add_argument("stock_pe", type=Path)
    parser.add_argument("staged_pe", type=Path, nargs="?")
    paths = parser.parse_args()
    opened = [path.open("rb") for path in (paths.elf, paths.stock_pe, paths.staged_pe) if path]
    maps = [mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ) for handle in opened]
    try:
        read_elf, read_stock = readers(maps[0], maps[1])
        read_stage = readers(maps[0], maps[2])[1] if len(maps) > 2 else None
        run(read_elf, read_stock, read_stage)
    finally:
        for item in (*maps, *opened):
            item.close()


if __name__ == "__main__":
    main()
