"""Static fixture for the r78 Scaleform HAL draw / BeginFrame installers on real retail bytes.

1. Every window and anchor of attach_ps5_sf_hal_draw against the ELF.
2. Each window's resume target is the byte-checked continuation, the cut
   windows are disjoint from every other UI installer window, and from each
   other.
3. The installer builds every thunk; a damaged byte in any window is refused.
4. The narrowed ring (attach_ps5_ui_context RING_FRONTIERS / RING_VCALLS)
   matches the ELF and the admitted vcall targets are the mapped complex-mesh
   item methods (vtable slots resolved from the ELF RELA table).
5. The scheduler arm 0524F80F is no longer a UD2 site in the arena installer.

Usage: py -3.12 test_ps5_sf_hal_draw.py [--elf PATH]
Needs SKYLINEVICE_RUNTIME_SYMBOLS (svsym with the r78 names).
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import argparse
import struct
from pathlib import Path

import installers.ui.attach_ps5_sf_hal_draw as mod
import installers.ui.attach_ps5_ui_context as ui
import installers.ui.attach_ps5_sf_publish as pub
import installers.ui.attach_ps5_sf_material as mat
import installers.ui.attach_ps5_sf_hal_init as init
from installers.symbols import sym


class Elf:
    def __init__(self, path):
        self.data = Path(path).read_bytes()
        phoff, = struct.unpack_from('<Q', self.data, 32)
        entsize, count = struct.unpack_from('<HH', self.data, 54)
        self.loads = [struct.unpack_from('<IIQQQQ', self.data, phoff + entsize * i) for i in range(count)]

    def read(self, va, size):
        for kind, _, offset, start, _, filesz in self.loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return self.data[offset + va - start:offset + va - start + size]
        raise ValueError(f'not file-backed: {va:#x}')


def preflight(elf):
    for va, raw in mod.windows():
        assert elf.read(va, len(raw) // 2).hex() == raw, f'ELF differs at {va:#x}'
    # Resume targets: the windows end exactly where the mapped console work starts.
    assert mod.CONST_SITE[0] + 28 == 0x01A20D8B
    assert mod.CONST_SITE[2] == 0x01A20E2E and mod.DECL_SITE[2] == mod.DECL_SITE[0] + 0x18
    # 01A210AC jz target is the colour store's successor 01A210FC.
    jz = mod.BLEND_LOAD[0] + 11
    assert jz + 2 + elf.read(jz + 1, 1)[0] == mod.COLOUR_SITE[2]
    # 01A21276 is the RendererDrawIndexed call the submit cut replaces.
    assert elf.read(sym('SubmitRetailUiIndexedBatch'), 5) == bytes.fromhex('e8b5cc66fe')
    # One owner: the submit taps are no longer installed by sf_publish / listed by ui_batches.
    assert not {va for _, va, *_ in mod.PUBLISH_TAPS} & {va for va, *_ in pub.SITES}
    assert mod.SUBMIT_SITE[2] == sym('SubmitRetailUiIndexedBatch') + 0x1A
    owned = [(va, raw) for va, raw, _ in mod.SITES] + [(va, raw) for _, va, raw, _ in mod.PUBLISH_TAPS]
    others = list(pub.WINDOWS) + [(va, sig) for va, sig, *_ in (*ui.CALLS, *ui.RING_FRONTIERS, *ui.RING_VCALLS)]
    others += [(va, raw) for va, raw in init.windows()]
    others += [(va, raw) for va, raw, *_ in getattr(mat, 'SITES', ())]
    spans = sorted((va, va + len(raw) // 2, i < len(owned)) for i, (va, raw) in enumerate(owned + others))
    for (a, end, mine), (b, _, mine2) in zip(spans, spans[1:]):
        assert end <= b or not (mine or mine2), f'overlap {a:#x}..{end:#x} / {b:#x}'
    return len(mod.windows())


def install(read):
    code, imports, patches = bytearray(), {}, {}

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        assert read(rva, len(bytes.fromhex(original))) == bytes.fromhex(original)
        patches[rva] = target

    n = mod.install_sf_hal_draw(code, 0x10100000,
                                lambda name: imports.setdefault(name, 0x10110000 + 8 * len(imports)),
                                patch, read)
    return n, code, imports, patches


def damaged(elf):
    for va, raw in mod.windows():
        def read(rva, count, va=va):
            data = bytearray(elf.read(rva - 0x10000, count))
            if rva <= va + 0x10000 < rva + count:
                data[va + 0x10000 - rva] ^= 0xFF
            return bytes(data)
        try:
            install(read)
        except ValueError:
            continue
        raise AssertionError(f'damaged window {va:#x} accepted')
    return len(mod.windows())


def ring(elf):
    for va, sig, *_ in (*ui.RING_FRONTIERS, *ui.RING_VCALLS):
        assert elf.read(va, len(sig) // 2).hex() == sig, f'ring window {va:#x}'
    served = {sym('DispatchRetailUiPreparedPrimitiveDraw'), sym('UiContextRingFrontiersAnchor40'),
              sym('UiContextRingFrontiersAnchor42'), sym('UiContextRingFrontiersAnchor44'),
              sym('UiContextRingFrontiersAnchor47')}
    assert not served & {row[0] for row in ui.RING_FRONTIERS}
    # Emit methods tail-jump (01A1FDDF / 08F0A4xx) to DrawRetailScaleformComplexMeshRuns 01A1FDF0.
    for target in (sym('SfHalComplexEmitDispatch'), sym('SfHalComplexEmitDispatchAlt')):
        code = elf.read(target, 0x60)
        hits = [i for i in range(len(code) - 4) if code[i] == 0xE9
                and target + i + 5 + struct.unpack_from('<i', code, i + 1)[0] == 0x01A1FDF0]
        assert hits and code[:4] == bytes.fromhex('837a3000'), hex(target)
    # Prepare methods share the [item+2C] guard of the complex-mesh prepare.
    for target in (sym('SfHalAlternatePrepare'), sym('SfHalAlternatePrepareAlt')):
        assert elf.read(target, 4) == bytes.fromhex('837a2c00'), hex(target)
    for row in ui.RING_VCALLS:
        t = ui.build_ring_vcall(0x0F00_0000, row, log_iat=0x0E00_0000)
        assert bytes(t.finish()).endswith(b'\x0f\x0b')
    return len(ui.RING_FRONTIERS) + len(ui.RING_VCALLS)


def arena_arm():
    text = (Path(_SV_START) / 'installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    assert '(pe_sym("SelectActiveSchedulerCleanupRoots"), bytes.fromhex(' not in text
    assert 'SF_HAL_DRAW_EXPORTS' in text and 'install_sf_hal_draw(' in text
    return 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--elf', default='D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
    a = ap.parse_args()
    elf = Elf(a.elf)
    print('preflight windows', preflight(elf))
    n, code, imports, patches = install(lambda rva, count: elf.read(rva - 0x10000, count))
    assert n == len(mod.SITES) + len(mod.PUBLISH_TAPS) and list(imports) == [mod.EXPORT, mod.PUBLISH_EXPORT], imports
    assert len(patches) == n and all(rva - 0x10000 in {va for va, *_ in mod.SITES} | {va for _, va, *_ in mod.PUBLISH_TAPS} for rva in patches)
    print('installed', n, 'thunks,', len(code), 'bytes')
    print('damaged windows refused', damaged(elf))
    print('ring rows', ring(elf))
    print('arena arm', arena_arm())
    print('all Scaleform HAL draw static fixtures passed')


if __name__ == '__main__':
    main()
