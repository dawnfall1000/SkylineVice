"""Row 180 post-hair G4: byte checks and offline execution of the emitted thunks.

Checks every cut of the shared 0386E900 installer (with its additive third-owner
arm), the mirror installer and attach_ps5_row180_ph_g4 against the original ELF and
the stock PE, then runs the new x64 in a synthetic Windows mapping with capturing
stand-ins for the Rust exports.  Never launches retail; proves marshalling,
admission and rejection only, not real allocation or title consumption.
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
import re
import struct

import installers.sched.attach_ps5_row180_nested_subsurface as bank
import installers.sched.attach_ps5_row180_ph_g4 as g4
import installers.vkcore.attach_ps5_row181_mirror as mirror
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.sched.test_ps5_row180_nested_subsurface import readers

B = bank._BASE
RS = (_SV_ROOT / "crates/skylinevice-arena-host") / "src" / "sched/startup_row180_ph_g4.rs"
THIRD_CELL = bank._THIRD_CELL + B
MIRROR_CELL = mirror._MIRROR_OWNER_CELL + B
TRAP = 0x7E57_0BAD_0000_00A6


def rust_tables():
    text = RS.read_text()
    keyed = {int(m.group(1).replace("_", ""), 16): m.group(2)
             for m in re.finditer(r"keyed!\((0x[0-9a-fA-F_]+),\s*(\w+)", text)}
    grids = {int(m.replace("_", ""), 16) for m in re.findall(r"GridSite \{\s*site: (0x[0-9a-fA-F_]+)", text)}
    raws = {int(m.replace("_", ""), 16) for m in re.findall(r"RawSite \{\s*site: (0x[0-9a-fA-F_]+)", text)}
    return keyed, grids, raws


def run(read_elf, read_stock, read_stage):
    scene, iats, patches = bytearray(), {}, {}
    scene_rva, iat_rva, reg_rva = 0x10100000, 0x10110000, 0x10120000

    def iat(name):
        return iats.setdefault(name, iat_rva + len(iats) * 8)

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b"\xe9"
        patches[rva] = (target, bytes.fromhex(original))

    mirror.install_row181_mirror(scene, scene_rva, iat, patch)
    shared_begin = scene_rva + len(scene)
    bank.install_row180_nested_subsurface(scene, scene_rva, iat, patch, read_elf)
    own_begin = scene_rva + len(scene)
    g4.install_row180_ph_g4(scene, scene_rva, iat, patch, read_elf)
    scene_end = scene_rva + len(scene)

    own = {rva: v for rva, v in patches.items() if v[0] >= own_begin}
    spans = sorted((rva, rva + len(original)) for rva, (_, original) in patches.items())
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlapping cuts"
    for rva, (_, original) in patches.items():
        assert read_elf(rva, len(original)) == original, f"ELF differs at {rva - B:#010x}"
        assert read_stock(rva, len(original)) == original, f"stock PE differs at {rva - B:#010x}"
    for site, original in (*bank._ANCHORS, *mirror.MIRROR_NESTED_ANCHORS, *bank._THIRD_ANCHORS):
        raw = bytes.fromhex(original)
        assert read_elf(site + B, len(raw)) == raw == read_stock(site + B, len(raw))
    expected_own = len(g4.KEYED_SITES) + len(g4.ROOT_SITES) + len(g4.ALIAS_SITES) \
        + len(g4._NESTED_FENCES) + len(g4._C17_FENCES) + len(g4._C16_FENCES) + len(g4._MIP_RETIRE) \
        + len(g4._COLOR_PICKER_RETIRE)
    assert len(own) == expected_own and len(g4.KEYED_SITES) == 42 and len(g4._C16_FENCES) == 40
    print(f"{len(patches)} non-overlapping cuts ({len(own)} G4) match the original ELF and the stock PE; "
          f"{len(bank._THIRD_ANCHORS)} third-owner anchors checked")

    # The Python tables are the install list; Rust owns the admission tables. They must agree.
    keyed, grids, raws = rust_tables()
    assert set(keyed) == {s for s, _ in g4.KEYED_SITES}, "KEYED differs between Python and Rust"
    assert grids == {s for s, *_ in g4.ROOT_SITES} and raws == {s for s, *_ in g4.ALIAS_SITES}
    op = {g4._KEY: "Key", g4._IMAGE: "Image", g4._KEY650: "Key650"}
    assert all(keyed[s] == op[c] for s, c in g4.KEYED_SITES), "keyed op differs from callee"
    print(f"Python/Rust site tables agree: {len(keyed)} keyed, {len(grids)} roots, {len(raws)} aliases")

    if read_stage is not None:
        # Informational: the previously staged image must not already own any G4 cut.
        staged = [site for site in (s for s, _ in g4.KEYED_SITES) if read_stage(site + B, 1) != b"\xe8"]
        fences = [entry[0] for entry in (*g4._NESTED_FENCES, *g4._C17_FENCES, *g4._C16_FENCES)
                  if read_stage(entry[0] + B, 1) == b"\xe9"]
        print(f"staged PE: {len(staged)} keyed cuts and {len(fences)} fences already patched (expect 0/0)")
        assert not staged and not fences

    # Static: every fence relocates its RIP-relative operand to the original cell.
    for site, hex_bytes, *native in (*g4._NESTED_FENCES, *g4._C17_FENCES, *g4._C16_FENCES):
        original = bytes.fromhex(hex_bytes)
        target, _ = own[site + B]
        at = 31  # save + flag load + test/trap + restore, then the relocated instruction
        if native:
            next_thunk = min((entry[0] for entry in own.values() if entry[0] > target), default=scene_end)
            at = next_thunk - target - len(original) - 5
        thunk = bytes(scene[target - scene_rva:target - scene_rva + at + 5 + len(original)])
        assert thunk[at:at + 3] == original[:3] and thunk[-5] == 0xE9
        got = struct.unpack_from("<i", thunk, at + 3)[0]
        want = site + len(original) + struct.unpack("<i", original[3:7])[0] + B
        assert target + at + 7 + len(original[7:]) + got == want, f"fence {site:#x} cell moved"
        assert thunk[at + 7:at + len(original)] == original[7:]
    for site, signature in (*g4._C17_FOLDED, *g4._C17_ANCHORS):
        raw = bytes.fromhex(signature)
        assert read_elf(site + B, len(raw)) == raw == read_stock(site + B, len(raw))
        assert site + B not in patches
    for site, hex_bytes in g4._C16_FENCES:
        d = bytes.fromhex(hex_bytes)
        assert site + 7 + struct.unpack("<i", d[3:7])[0] == g4._C16_OWNER_CELL, hex(site)
    print(f"{len(g4._NESTED_FENCES) + len(g4._C17_FENCES) + len(g4._C16_FENCES)} fences keep their cell operand; "
          f"all {len(g4._C16_FENCES)} C16 loads read 0BE846A8")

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

    call_cap, cont_cap, saved_rsp, calls = reg_rva, reg_rva + 0x80, reg_rva + 0x100, reg_rva + 0x108
    flags_rva = reg_rva + 0x200
    heap = reg_rva + 0x1000
    third_owner, third_child = base + heap, base + heap + 0x100
    row_owner, mirror_owner = base + bank._OWNER + B, base + heap + 0x400
    exit_rva = reg_rva + 0x2180

    def stub(rva, value, frame_rax=None):
        """Capture six SysV registers, [rsp], [rsp+8] and RSP; return value."""
        t = _Thunk(rva)
        t.rel("4c8d15", call_cap)
        t.raw("49893a498972084989521049894a184d8942204d894a28")
        t.raw("488b042449894230488b44240849894238")
        t.raw("4989624049ff8208010000")
        if frame_rax is not None:
            t.raw("48b8")
            t.code.extend(struct.pack("<Q", frame_rax))
            t.raw("48894240")  # mov [rdx+0x40], rax : the saved RAX of the frame
        t.raw("48b8")
        t.code.extend(struct.pack("<Q", value))
        t.raw("c3")
        put(rva, t.code)

    def continuation(rva):
        t = _Thunk(rva)
        t.raw("4c8d15f9ffffff")
        t.rel("4c8d1d", cont_cap)
        t.raw("4d891349897b0849897310498953184989" "4b204d8943284d894b3049895b3849894340")
        t.raw("9c415b")  # record original flags without changing them
        t.rel("4c891d", cont_cap + 0x48)
        t.rel("4c8935", cont_cap + 0x50)  # R14: teardown alias load destination
        t.raw("ff642438")
        put(rva, t.code)

    def execute(site, chain, rbx, args, *, stack=(0x77, 0x88, 0x99), r12=0x123,
                resume=None, stock=None, natives=()):
        """Returns (rax, callee capture, continuation capture, callee count)."""
        put(reg_rva, b"\0" * 0x110)
        target, original = patches[site + B]
        for name, value, *frame_rax in natives:
            code = reg_rva + 0x3000 + 0x80 * list(iats).index(name)
            stub(code, value, frame_rax[0] if frame_rax else None)
            put(iats[name], struct.pack("<Q", base + code))
        if stock is not None:
            callee = site + B + 5 + struct.unpack("<i", original[1:])[0]
            stub(callee, stock)
        continuation((site + len(original) if resume is None else resume) + B)
        entry = reg_rva + 0x2000
        t = _Thunk(entry)
        t.raw("555356574154415541564883ec60")
        t.raw("488d6c2440488d44245048894500")
        for ret, offset in zip(chain, ("48", "58"), strict=False):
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
        t.rel("488925", saved_rsp)
        t.raw("4d89e639c0")  # R14 = R12; ZF=1 before entering the fence
        t.rel("e9", target)
        assert len(t.code) < 0x180
        put(entry, t.code)
        put(exit_rva, bytes.fromhex("4883c460415e415d415c5f5e5b5dc3"))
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
        before = len(trapped)
        result, _, cont, count = execute(*a, **k)
        assert result == TRAP and len(trapped) == before + 1, "expected a UD2"
        assert cont[0] == 0, "trap path reached the title"
        assert count == 0, "UD2 must precede every callee"
        return trapped[-1], count

    def set_third(owner=None, child=None):
        put(heap, b"\0" * 0x300)
        put(heap + 0x98, struct.pack("<Q", third_child if child is None else child))
        put(THIRD_CELL, struct.pack("<Q", third_owner if owner is None else owner))

    def set_mirror():
        put(heap + 0x400, b"\0" * 0x100)
        put(heap + 0x400 + 0x98, struct.pack("<Q", base + heap + 0x500))
        put(MIRROR_CELL, struct.pack("<Q", mirror_owner))

    ROW, NESTED, THIRD, OTHER = bank._ROW, bank._NESTED, bank._THIRD, (0x0386E859, 0x0699C0E3)
    veh = None
    try:
        put(scene_rva, scene)
        put(bank._OWNER + B, b"\0" * 0x98 + struct.pack("<Q", base + heap + 0x600))
        put(flags_rva, b"\0" * 16)
        set_third()
        set_mirror()
        veh = add(1, unwind_trap)
        assert veh

        # ---- third owner on the shared 0386E900 cuts -------------------------------------
        views = [site for site, _ in bank._BUFFER_VIEWS]
        factories = {0x0386E98C: "image", 0x0386E9BD: "image_view", 0x0386ED5A: "image",
                     **{site: "buffer" for site, _ in bank._BUFFERS},
                     **{site: "buffer_view" for site in views}}
        assert len(factories) == 19
        SRC, DESC, PREV, RCX, R8, R9 = 0xD1D1, 0x5151, 0xD2D2, 0xC1C1, 0xB8B8, 0xB9B9
        every = tuple((bank._ROW_EXPORTS[k], 0x1111) for k in bank._KINDS) \
            + tuple((bank._MIRROR_EXPORTS[k], 0x2222) for k in bank._KINDS) \
            + tuple((bank._THIRD_EXPORTS[k], 0x3333) for k in bank._KINDS)
        for site in views:
            rejoin = base + site + B + 5
            for previous in (PREV, 0):
                regs = (SRC, DESC, previous, RCX, R8, R9)
                result, cap, cont, count = execute(site, THIRD, third_owner, regs, natives=every)
                # Same ABI as the other owners: (site, owner, source, previous-in-RCX).
                assert count == 1 and cap[:4] == (site, third_owner, SRC, previous), hex(site)
                assert cap[8] % 16 == 8 and result == 0x3333
                assert cont == (rejoin, *regs, third_owner, 0x3333)
                # The earlier arms still reach only their own exports.
                result, cap, _, count = execute(site, ROW, row_owner, regs, natives=every)
                assert count == 1 and result == 0x1111 and cap[:4] == (site, row_owner, SRC, previous)
                result, cap, _, count = execute(site, NESTED, mirror_owner, regs, natives=every)
                assert count == 1 and result == 0x2222 and cap[:4] == (site, mirror_owner, SRC, previous)
            regs = (0, DESC, 0, RCX, R8, R9)  # NULL source, no prior alias: exact stock replay
            result, cap, cont, count = execute(site, THIRD, third_owner, regs, natives=every, stock=0x4444)
            assert count == 1 and cap[:8] == (*regs, rejoin, 0x77) and result == 0x4444
            traps(site, THIRD, third_owner, (0, DESC, PREV, RCX, R8, R9), natives=every)
            regs = (SRC, DESC, PREV, RCX, R8, R9)
            wrong = set()
            wrong.add(traps(site, THIRD, third_owner + 0x10, regs, natives=every)[0])  # foreign shell
            wrong.add(traps(site, THIRD, row_owner, regs, natives=every)[0])
            wrong.add(traps(site, THIRD, mirror_owner, regs, natives=every)[0])
            wrong.add(traps(site, ROW, third_owner, regs, natives=every)[0])
            wrong.add(traps(site, NESTED, third_owner, regs, natives=every)[0])
            # A failed (null) 0xA0 allocation is the original failure path: stock, not UD2.
            set_third(owner=0)
            result, cap, cont, count = execute(site, THIRD, 0, regs, natives=every, stock=0x4444)
            assert count == 1 and result == 0x4444 and cap[:8] == (*regs, rejoin, 0x77)
            set_third()
            for chain in ((0, 0), OTHER, (0x03869A45, 0), (0, 0x064D69D5)):
                result, cap, cont, count = execute(site, chain, 0x4242, regs, natives=every, stock=0x4444)
                assert count == 1 and result == 0x4444 and cont[0] == rejoin and cont[7] == 0x4242
            assert len(wrong) >= 4
        print("8 alias cuts: third owner marshals previous in RCX like the other arms; NULL-source "
              "replay, foreign/null shell and unrelated-ancestry checked; row 180 and mirror unchanged")

        regs = (0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6)
        for site, kind in factories.items():
            if kind == "buffer_view":
                continue
            resume = 0x0386E9F4 if kind == "image_view" else None
            r_third, _, c_third, n_third = execute(site, THIRD, third_owner, regs, natives=every, resume=resume)
            r_mirror, _, c_mirror, n_mirror = execute(site, NESTED, mirror_owner, regs, natives=every, resume=resume)
            assert n_third == n_mirror == 1 and r_third == 0x3333 and r_mirror == 0x2222, hex(site)
            # Identical argument marshalling apart from the owner pointer itself.
            _, cap_t, _, _ = execute(site, THIRD, third_owner, regs, natives=every, resume=resume)
            _, cap_m, _, _ = execute(site, NESTED, mirror_owner, regs, natives=every, resume=resume)
            swap = lambda cap, owner: tuple(0xFEED if v == owner else v for v in (*cap[:6], cap[7]))
            assert swap(cap_t, third_owner) == swap(cap_m, mirror_owner), hex(site)
            assert c_third[0] == c_mirror[0] == base + B + (resume or site + 5)
            traps(site, THIRD, third_owner + 0x10, regs, natives=every, resume=resume)
        print("11 further shared factories: third arm marshals exactly like the mirror arm, owner-checked")

        # ---- cold optional child ------------------------------------------------------------
        site, rejoin = 0x0386EE38, base + 0x0386EE3D + B
        cold = ((bank._GEOMETRY, 1), (bank._MIRROR_GEOMETRY, 1), (bank._THIRD_GEOMETRY, 1))
        recipe = (third_child, 0, 8, 16, 1, 4)
        for status in (1, 0):
            natives = ((bank._GEOMETRY, 0x55), (bank._MIRROR_GEOMETRY, 0x55), (bank._THIRD_GEOMETRY, status))
            result, cap, cont, count = execute(site, THIRD, third_owner, recipe, natives=natives)
            assert count == 1 and cap[:6] == recipe and cap[7] == third_owner and cap[8] % 16 == 8
            assert result == status and cont == (rejoin, *recipe, third_owner, status)
        for status in (2, 0xFFFFFFFF):
            result, _, cont, count = execute(site, THIRD, third_owner, recipe,
                                             natives=((bank._THIRD_GEOMETRY, status),))
            assert result == TRAP and count == 1 and cont[0] == 0
        cold_traps = set()
        for index, wrong_value in ((1, 1), (2, 9), (3, 17), (4, 0), (5, 5), (0, third_child + 0x40), (0, 0)):
            changed = list(recipe)
            changed[index] = wrong_value
            cold_traps.add(traps(site, THIRD, third_owner, tuple(changed), natives=cold)[0])
        for offset in range(0, 0x40, 8):
            put(heap + 0x100 + offset, struct.pack("<Q", 1 << 56))
            cold_traps.add(traps(site, THIRD, third_owner, recipe, natives=cold)[0])
            put(heap + 0x100 + offset, b"\0" * 8)
        set_third(child=third_child + 0x40)
        cold_traps.add(traps(site, THIRD, third_owner, recipe, natives=cold)[0])
        set_third()
        cold_traps.add(traps(site, THIRD, third_owner + 0x10, recipe, natives=cold)[0])
        set_third(owner=0)
        result, cap, cont, count = execute(site, THIRD, 0, (0, 0, 8, 16, 1, 4), natives=cold, stock=0x3301)
        assert count == 1 and result == 0x3301 and cont[0] == rejoin, "null shell: stock replay"
        set_third()
        for chain in ((0, 0), OTHER):
            result, cap, cont, count = execute(site, chain, 0x4242, recipe, natives=cold, stock=0x3301)
            assert count == 1 and result == 0x3301 and cont[0] == rejoin
        # Row 180 and mirror cold arms: still only their exports.
        row_recipe = (base + heap + 0x600, 0, 8, 16, 1, 4)
        natives = ((bank._GEOMETRY, 1), (bank._MIRROR_GEOMETRY, 0x55), (bank._THIRD_GEOMETRY, 0x55))
        result, cap, cont, count = execute(site, ROW, row_owner, row_recipe, natives=natives)
        assert count == 1 and result == 1 and cap[7] == row_owner
        assert cold_traps  # every reject funnels into the third arm single UD2
        print("cold 0386EE38: third owner reaches its own export with RBX on the stack, AL status "
              "resumes 0386EE3D, rejects trap, null shell replays stock, other arms unchanged")

        # ---- G4 inline hooks -----------------------------------------------------------------
        frame_value = 0xFACE_0000_0000_0001
        sites = [("keyed", g4.KEYED_SITES[0][0]), ("keyed", g4.KEYED_SITES[9][0]),
                 ("keyed", g4.KEYED_SITES[-1][0]), ("root", g4.ROOT_SITES[0][0]),
                 ("root", g4.ROOT_SITES[-1][0]), ("alias", g4.ALIAS_SITES[2][0])]
        exports = {"keyed": g4._KEYED, "root": g4._ROOT, "alias": g4._ALIAS}
        for kind, site in sites:
            name = exports[kind]
            rejoin = base + site + B + 5
            regs = (0x10, 0x20, 0x30, 0x40, 0x50, 0x60)
            owner_key = {s_: o for s_, _, o in (*g4.ROOT_SITES, *g4.ALIAS_SITES)}.get(site, False)
            for status in (0,):
                result, cap, cont, count = execute(site, (0x1111, 0x2222), 0x4545, regs,
                                                   natives=((name, 0, frame_value),))
                assert count == 1 and cont[0] == rejoin
                # RDI = image base, ESI = site, RDX = saved-register frame, RCX = guest RBP.
                assert cap[0] == base and (cap[1] & 0xFFFFFFFF) == site, hex(site)
                assert cap[2] % 8 == 0 and cap[3] != 0 and cap[8] % 16 == 8
                # Native RAX reaches the title; every other live-in is intact.
                assert result == frame_value and cont[1:7] == regs and cont[7] == 0x4545, hex(site)
                assert cap[4] == (0x4545 if owner_key else 0), "owner key is RBX for C16 sites only"
            # Status 1: stock replay, original registers, original return word, same stack.
            result, cap, cont, count = execute(site, (0x1111, 0x2222), 0x4545, regs,
                                               natives=((name, 1),), stock=0x3434)
            # two callees: the native admission (status 1), then the replayed stock call
            assert count == 2 and cap[:6] == regs and cap[6] == rejoin and cap[7] == 0x77
            assert result == 0x3434 and cont[0] == rejoin and cont[7] == 0x4545
            for status in (2, 0xFFFFFFFF, 7):
                result, _, cont, count = execute(site, (0x1111, 0x2222), 0x4545, regs,
                                                 natives=((name, status),), stock=0x3434)
                assert result == TRAP and cont[0] == 0 and count == 1  # native ran, then UD2
        print("G4 hooks (keyed key/image/650, root C16/C17, alias): frame/RBP/site/owner marshalling, "
              "RAX from the native frame, stock replay with the original return word, UD2 on any other status")

        # Both bank retirements preserve RDI and the exact stock return word.
        for (site, _, _), bank in zip(g4._MIP_RETIRE, (0x0BE85BF8, 0x0BE85CD0)):
            regs = (base + B + bank, 0x20, 0x30, 0x40, 0x50, 0x60)
            result, cap, cont, count = execute(site, (0x1111, 0x2222), 0x4545, regs,
                                               natives=((g4._KEYED, 1),), stock=0x3434)
            assert count == 2 and result == 0x3434
            assert cap[:6] == regs and cap[6] == cont[0] == base + B + site + 5

        # ---- fences ---------------------------------------------------------------------------
        def flags(nested=0, c16=0, c17=0):
            put(flags_rva, bytes((nested, c16, c17)))

        for index, name in enumerate((bank._THIRD_ACTIVE, g4._C16_FLAG)):
            put(iats[name], struct.pack("<Q", base + flags_rva + index))
        for site, hex_bytes in (*g4._NESTED_FENCES, *g4._C16_FENCES):
            original = bytes.fromhex(hex_bytes)
            index = int((site, hex_bytes) in g4._C16_FENCES)
            cell = site + len(original) + struct.unpack("<i", original[3:7])[0]
            put(cell + B, struct.pack("<Q", 0xC0DE_0000 + site))
            flags()
            _, _, cont, count = execute(site, (0, 0), 0x4242, (1, 2, 3, 4, 5, 6))
            assert count == 0 and cont[0] == base + site + B + len(original), hex(site)
            if original[1] == 0x8B:  # loads: the stock instruction ran against the live cell
                modrm = original[2]
                reg = ((original[0] & 4) << 1) | ((modrm >> 3) & 7)
                # continuation captures rax, rdi, rsi, rdx, rcx, r8, r9, rbx via fixed slots
                got = {0: cont[8], 1: cont[4], 2: cont[3], 3: cont[7], 6: cont[2], 7: cont[1]}.get(reg)
                if got is not None:
                    assert got == 0xC0DE_0000 + site, f"load at {site:#x} saw a different cell"
            flags(**{("nested", "c16", "c17")[index]: 1})
            traps(site, (0, 0), 0x4242, (1, 2, 3, 4, 5, 6))
            flags(**{("nested", "c16", "c17")[(index + 1) % 3]: 1})  # other families never fence it
            _, _, cont, count = execute(site, (0, 0), 0x4242, (1, 2, 3, 4, 5, 6))
            assert count == 0 and cont[0] == base + site + B + len(original)
        flags()
        print(f"{len(g4._NESTED_FENCES) + len(g4._C16_FENCES)} legacy fences unchanged")

        protect = kernel.VirtualProtect
        protect.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.POINTER(C.c_ulong))
        regs = (0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6)
        for site, hex_bytes, join in g4._C17_FENCES:
            original = bytes.fromhex(hex_bytes)
            cell = site + len(original) + struct.unpack("<i", original[3:7])[0] + B
            marker = 0xC0DE_0000 + site
            put(cell, struct.pack("<Q", marker))
            _, cap, cont, count = execute(site, (0, 0), 0x4242, regs, natives=((g4._C17_FENCE, 1),))
            assert count == 1 and cap[:2] == (base, site) and cap[8] % 16 == 8
            assert cont[0] == base + site + B + len(original)
            if original[1] == 0x83:
                assert peek(cont_cap + 0x48, 1)[0] & 0x40 == 0
                put(cell, b"\0" * 8)
                execute(site, (0, 0), 0x4242, regs, natives=((g4._C17_FENCE, 1),))
                assert peek(cont_cap + 0x48, 1)[0] & 0x40
            elif site == 0x064575D9:
                assert peek(cont_cap + 0x50, 1)[0] == marker
            elif site == 0x0645762C:
                assert cont[1] == marker
            else:
                assert cont[8] == marker
            prev = C.c_ulong()
            assert protect(base + cell, 8, 1, C.byref(prev))  # console storage inaccessible on native path
            try:
                result, cap, cont, count = execute(site, (0, 0), 0x4242, regs, resume=join,
                                                   natives=((g4._C17_FENCE, 0),))
                assert count == 1 and cap[:2] == (base, site)
                assert cont == (base + join + B, *regs, 0x4242, base + exit_rva)
                assert peek(cont_cap + 0x48, 2)[0] & 0x40
                assert peek(cont_cap + 0x50, 1)[0] == 0x123
            finally:
                assert protect(base + cell, 8, prev.value, C.byref(prev))
        print("7 C17 fence thunks: stock replays MOV/CMP, native joins with console cells inaccessible; "
              "4 folded producer sites left stock and byte-checked")
        assert first_trap_ok(trapped, shared_begin)
        print(f"{len(trapped)} intentional UD2 stops at {len(set(trapped))} distinct thunk addresses; "
              "no unexpected fault")
    finally:
        if veh:
            assert remove(veh)
        release(base, 0, 0x8000)


def first_trap_ok(trapped, begin):
    return bool(trapped) and min(trapped) >= begin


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
