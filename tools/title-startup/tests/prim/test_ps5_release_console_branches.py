"""S1 1.3.5 console storage branch cuts of release and constructor arms (texfamily `free` which 6..15).

GPU-free and boot-free: checks every window and anchor against the retail ELF, runs the texfamily
installer on a synthetic reader over the ELF, and decodes the emitted thunks (selector, export
call, refusal and stock paths, the relocated RIP-relative replay and both rejoin jumps).

    py -3.12 test_ps5_release_console_branches.py [eboot.elf]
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
import struct
import sys
from pathlib import Path

import installers.prim.attach_ps5_prim_texfamily as edge
from installers.symbols import sym

PE = 0x10000
SCENE, IAT = 0x10010000, 0x10020000


def elf_reader(elf):
    phoff, = struct.unpack_from("<Q", elf, 32)
    entsize, count = struct.unpack_from("<HH", elf, 54)
    loads = [struct.unpack_from("<IIQQQQ", elf, phoff + entsize * i) for i in range(count)]

    def read(rva, size):
        va = rva - PE
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return elf[offset + va - start:offset + va - start + size]
        raise ValueError(f"not file-backed: {va:#x}")

    return read


def find_rel(code, base, opcode, target):
    """Offsets of `opcode rel32` in `code` (at RVA `base`) whose target is `target`."""
    hits, op = [], bytes.fromhex(opcode)
    start = 0
    while (i := code.find(op, start)) >= 0:
        end = i + len(op) + 4
        if end <= len(code):
            disp, = struct.unpack_from("<i", code, i + len(op))
            if base + end + disp == target:
                hits.append(i)
        start = i + 1
    return hits


def check_typed_grid_corruption(read):
    """Each dependency must fail before the installer allocates an IAT or emits a patch."""
    for anchor, corrupt in (
        (0x002F0BFD, 0x002F0BFF),  # RBX record copy
        (0x002F0C0A, 0x002F0C0C),  # [RDI+18h] source
        (0x002F0C0A, 0x002F0C12),  # null branch
        (0x002F0C0A, 0x002F0C19),  # ownership flag
        (0x002F0C1C, 0x002F0C22),  # RIP-relative pool base
        (0x002F0C26, 0x002F0C2E),  # unsigned pool branch
        (0x002F0C48, 0x002F0C4D),  # bucket vtable slot
        (0x002F0C4E, 0x002F0C52),  # registration release target
    ):
        def altered(rva, size):
            data = bytearray(read(rva, size))
            offset = corrupt + PE - rva
            if 0 <= offset < size:
                data[offset] ^= 1
            return bytes(data)

        def unexpected(*args):
            raise AssertionError(f"installer mutated output after corruption at {corrupt:#x}")

        scene = bytearray()
        try:
            edge.install_prim_texfamily(scene, SCENE, unexpected, unexpected, altered)
        except ValueError as exc:
            assert str(exc) == f"Unexpected release console-storage bytes at ELF {anchor:#010x}"
            assert not scene
        else:
            raise AssertionError(f"unguarded typed-grid byte at {corrupt:#x}")


def check_append_corruption(read, name, windows):
    """Both release windows must be intact before either thunk is appended."""
    for anchor, size in windows:
        for corrupt in range(anchor, anchor + size):
            def altered(rva, length):
                data = bytearray(read(rva, length))
                offset = PE + corrupt - rva
                if 0 <= offset < length:
                    data[offset] ^= 1
                return bytes(data)

            def unexpected(*args):
                raise AssertionError(f"output changed after corruption at {corrupt:#x}")

            scene = bytearray(b"prior scene")
            try:
                edge.install_color_backing_prior_storage(scene, SCENE, unexpected, unexpected, altered)
            except ValueError as exc:
                assert str(exc) == f"Unexpected {name} storage bytes at ELF {anchor:#010x}"
                assert scene == b"prior scene"
            else:
                raise AssertionError(f"unguarded {name} byte at {corrupt:#x}")


def main():
    default = _SV_ROOT / "_decomp/ps5-retail/eboot.elf"
    if not default.is_file():
        default = Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
    elf_path = Path(sys.argv[1] if len(sys.argv) > 1 else os.environ.get("SKYLINEVICE_ELF", default))
    read = elf_reader(elf_path.read_bytes())

    # Spec addresses (S1 1.3.5) and windows.
    expected = {
        sym("ReleaseRetailBufferRootConsoleStorageBranch"): (0x00C957FA, 6, 0x00C9582C),
        sym("ReleaseTextureBackingReferenceConsoleStorageBranch"): (0x00C87A17, 7, 0x00C87A49),
        0x002F2164: (0x002F2164, 8, 0x002F2196),
        0x01BCBD6D: (0x01BCBD6D, 9, 0x01BCBFD3),
        0x040D425A: (0x040D425A, 10, 0x040D4522),
        sym("ReleaseCameraConstantConsoleStorageBranch"): (0x0330C5BA, 11, 0x0330C5EE),
        sym("KeyedBufferPriorStorageBranch"): (0x0386BC5A, 12, 0x0386BDA3),
        sym("TypedGridDefaultConsoleStorageBranch"): (0x002F0C1C, 13, 0x002F0C4E),
        sym("ColorBackingPriorStorageBranch"): (0x01BC7EFE, 14, 0x01BC811E),
        sym("UnlinkedBackingStorageBranch"): (0x03E935C2, 15, 0x03E935C1),
    }
    branches = (*edge.CONSOLE_STORAGE_BRANCHES, edge.COLOR_BACKING_PRIOR, edge.UNLINKED_BACKING)
    assert len(branches) == len(expected)
    for elf, which, window, ptr_move, relocation, rejoin in branches:
        va, want_which, want_rejoin = expected[elf]
        assert (elf, which, rejoin) == (va, want_which, want_rejoin), hex(elf)
        assert ptr_move == {10: "4c89e1", 11: "4889f9", 15: "4889f9"}.get(which, "4889d9")
        assert relocation == (() if which == 12 else (6, 10))
        if which == 11:
            unwind = read(rejoin + PE, 11)
            assert unwind[:6] == bytes.fromhex("4883c4085b5d")
            assert find_rel(unwind, rejoin, "e9", 0x002F2630) == [6]
        if which == 13:
            assert window == "4889f0482b056ae10c0e"
            assert rejoin == sym("TypedGridDefaultRegistrationRejoin")
            assert find_rel(read(rejoin + PE, 8), rejoin, "4889dfe8", 0x002F2630) == [0]
            check_typed_grid_corruption(read)
        if which == 14:
            assert window == "4889f0482b05886e7f0c"
            assert rejoin == sym("ColorBackingPriorStorageRejoin")
            assert find_rel(read(0x01BC7EE4 + PE, 26), 0x01BC7EE4, "0f84", rejoin) == [7, 20]
            assert find_rel(read(0x01BC7F08 + PE, 13), 0x01BC7F08, "0f82", 0x01BC8409) == [7]
            check_append_corruption(read, "color backing prior", (
                (0x01BC7EE4, 26), (0x01BC7EFE, 10), (0x01BC7F08, 34),
                (0x01BC8111, 13), (0x01BC811E, 15), (0x01BC8409, 86)))
        if which == 15:
            assert window == "4889f0482b05c4b7520a"
            assert rejoin == sym("UnlinkedBackingStorageReturn")
            assert read(rejoin + PE, 1) == bytes.fromhex("c3")
            assert read(0x03E935D3 + PE, 2) == bytes.fromhex("721e")
            assert read(0x03E935F1 + PE, 2) == bytes.fromhex("ffe0")
            check_append_corruption(read, "unlinked backing", (
                (0x03E935AF, 18), (0x03E935C1, 1), (0x03E935C2, 10),
                (0x03E935CC, 39), (0x03E935F3, 78)))
        assert read(elf + PE, len(window) // 2) == bytes.fromhex(window), hex(elf)
        # Selector 12 resumes just before the pool-base read. Its RBX copy
        # must precede _SAVE, which borrows R11 as a spill pointer.
        if which == 12:
            assert read(elf + PE - 12, 3) == bytes.fromhex("4c89db")
            assert window == "498b73184889f0"
        sub = elf + (7 if which == 12 else 3)
        assert find_rel(read(sub + PE, 7), sub, "482b05", sym("RendererLegacyStorageBaseInput")) == [0]
    anchors = edge.CONSOLE_STORAGE_ANCHORS + edge.COLOR_BACKING_ANCHORS + edge.UNLINKED_BACKING_ANCHORS
    for elf, window in anchors:
        assert read(elf + PE, len(window) // 2) == bytes.fromhex(window), hex(elf)
    # The segment-arm compare reads base + 0x18 (RendererLegacyStorageOffsetInput), as the native
    # decision does; the bucket arm loads [0E7911C0] / [0E7911B0].
    for elf, which, _, _, _, _ in branches:
        cmp_at = elf + (14 if which == 12 else 10)
        cmp = read(cmp_at + PE, 7)
        disp, = struct.unpack_from("<i", cmp, 3)
        assert cmp_at + 7 + disp == sym("RendererLegacyStorageBaseInput") + 0x18
        if elf in (0x01BCBD6D, 0x040D425A):
            continue  # These constructor arms branch to separate bucket tails (anchored rejoin).
        # 0330C590 uses a short pool jump and saves RDI in RBX after the jump.
        first = 0x1B if elf == 0x0330C5BA else 0x1C
        offsets = (0x34, 0x125) if which == 12 else (first, first + 9)
        if which == 14:
            offsets = (0x01BC7F1E - elf, 0x01BC8111 - elf)
        if which == 15:
            offsets = (0x18, 0x21)
        for off, cell in zip(offsets, (0x10, 0x0)):
            mov = read(elf + off + PE, 7)
            assert mov[:3] == bytes.fromhex("488b3d"), (hex(elf), mov.hex())
            disp, = struct.unpack_from("<i", mov, 3)
            assert elf + off + 7 + disp == sym("RenderConfigurationBucketAllocator") + cell, hex(elf + off)

    # No other texfamily window overlaps the new ones.
    spans = sorted([(e, e + len(w) // 2) for e, _, w, _, _ in edge.ENTRIES]
                   + [(e, e + len(w) // 2) for e, _, w, _, _, _ in edge.RETIRES]
                   + [(e, e + len(w) // 2) for e, _, w, _, _ in edge.CPU_LOCKS]
                   + [(e, e + len(w) // 2) for e, _, w, _, _, _ in edge.STATE_PROMOTIONS]
                   + [(e, e + len(w) // 2) for e, _, w, _, _, _ in branches])
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlapping windows"

    # Install on the stock bytes and decode each thunk.
    scene, iats, patches = bytearray(), {}, {}

    def patch(site, stock, entry, opcode):
        assert site not in patches
        patches[site] = (entry, opcode, stock)

    edge.install_prim_texfamily(scene, SCENE, lambda n: iats.setdefault(n, IAT + 8 * len(iats)), patch, read)
    free_iat = iats[edge.EXPORT_FREE]
    prior = bytes(scene)
    existing = patches.copy()
    site = 0x01BC7EFE + PE
    unlinked = 0x03E935C2 + PE
    assert site not in existing and unlinked not in existing
    edge.install_color_backing_prior_storage(scene, SCENE, iats.__getitem__, patch, read)
    assert scene[:len(prior)] == prior and patches.keys() - existing.keys() == {site, unlinked}
    assert patches[site][0] == SCENE + len(prior)
    assert patches[unlinked][0] > patches[site][0]
    entries = sorted(entry for entry, _, _ in patches.values())
    for elf, which, window, ptr_move, _, rejoin in branches:
        entry, opcode, stock = patches[elf + PE]
        assert opcode == b"\xe9" and stock == window
        nxt = next((e for e in entries if e > entry), SCENE + len(scene))
        code = bytes(scene[entry - SCENE:nxt - SCENE])
        assert code.find(bytes.fromhex(ptr_move + "488d3d")) >= 0, "RCX = object before RDI = image"
        assert code.find(b"\xba" + which.to_bytes(4, "little")) >= 0, f"EDX = {which}"
        assert len(find_rel(code, entry, "ff15", free_iat)) == 1, "one call through the free export"
        assert code.find(bytes.fromhex("85c00f84")) >= 0 and code.find(bytes.fromhex("83f8010f85")) >= 0, "0/1/2 dispatch"
        assert len(find_rel(code, entry, "e9", rejoin + PE)) == 1, "native rejoin after both console arms"
        if which == 12:
            # Pop R11 through RAX (including R9 and RCX), flags and red zone
            # before either jumping to publication or replaying [R11+18h].
            restored = bytes.fromhex("415b415a415941585f5e5a59589d488da42480000000")
            for target, replay in ((rejoin, b""), (elf + 7, bytes.fromhex(window))):
                assert len(find_rel(code, entry, (restored + replay).hex() + "e9", target + PE)) == 1
        else:
            replay = find_rel(code, entry, "4889f0482b05", sym("RendererLegacyStorageBaseInput") + PE)
            assert len(replay) == 1, "relocated replay"
            assert len(find_rel(code, entry, "e9", elf + 10 + PE)) == 1, "stock resume"
            if which in (13, 14, 15):
                restored = "415b415a415941585f5e5a59589d488da42480000000"
                assert len(find_rel(code, entry, restored + "e9", rejoin + PE)) == 1
                assert code[:replay[0]].endswith(bytes.fromhex(restored))
                assert find_rel(code, entry, "e9", elf + 10 + PE) == [replay[0] + 10]
        assert code.endswith(bytes.fromhex("0f0b")), "refusal ends in the focused UD2"
    print(f"console storage branches: {len(expected)} cuts, {len(anchors)} anchors match {elf_path.name}; "
          f"{len(patches)} texfamily windows installed without overlap")


if __name__ == "__main__":
    main()
