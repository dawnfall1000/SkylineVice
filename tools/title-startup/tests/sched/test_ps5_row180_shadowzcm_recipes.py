"""Byte preflight for the row 180 shadowZCM recipe owner (no execution)."""

import argparse
import struct
from pathlib import Path

from installers.sched.attach_ps5_row188_189 import _pe
from installers.sched.attach_ps5_row180_shadowzcm_recipes import (
    ANCHORS, EXPORTS, OWNER_RETURN, WINDOWS, install_row180_shadowzcm_recipes,
)
from installers.sched.attach_ps5_row180_p5_shadowzcm import (
    ANCHORS as DIAG_ANCHORS, WINDOWS as DIAG_WINDOWS,
)
from tests.prim.test_ps5_prim_agcdirect import observations

EXPECTED = {a: bytes.fromhex(h) for a, h in ({k: v[0] for k, v in WINDOWS.items()} | ANCHORS).items()}
SCENE, IAT = 0x10000000, 0x0F100000


def install(data, *, code=None, patches=None):
    code = bytearray() if code is None else code
    patches = [] if patches is None else patches
    install_row180_shadowzcm_recipes(code, SCENE, {EXPORTS[0]: IAT}.__getitem__,
                                     lambda *p: patches.append(p),
                                     lambda rva, n: data[rva - 0x10000][:n])
    return code, patches


def main(root):
    elf = root / '_decomp/ps5-retail/eboot.elf'
    for path in (elf, root / 'target/ps5-boot-current/retail.exe'):
        actual = observations(path, path == elf, [(a, len(b)) for a, b in EXPECTED.items()])
        assert dict(zip(EXPECTED, actual, strict=True)) == EXPECTED, path
    # Disjoint from the opt-in wrapper diagnostic windows it chains through.
    for a, (raw, _) in WINDOWS.items():
        n = len(raw) // 2
        for d in DIAG_WINDOWS:
            m = len(DIAG_WINDOWS[d]) // 2
            assert a + n <= d or d + m <= a, (hex(a), hex(d))
    assert OWNER_RETURN == 0x064D89A6 + 5
    code, patches = install(EXPECTED)
    assert [p[0] for p in patches] == [_pe(a) for a in WINDOWS]
    for site, raw, dst, op in patches:
        assert op == b'\xe9' and len(bytes.fromhex(raw)) >= 5 and SCENE <= dst < SCENE + len(code)
    # Every thunk ends with the focused trap and rejoins at its post-loop label.
    for idx, (site, raw, dst, _) in enumerate(patches):
        end = patches[idx + 1][2] if idx + 1 < len(patches) else SCENE + len(code)
        body = code[dst - SCENE:end - SCENE]
        assert body[-2:] == b'\x0f\x0b'
        rejoin = _pe(list(WINDOWS.values())[idx][1])
        hits = [i for i in range(len(body) - 5) if body[i] == 0xE9 and
                dst + i + 5 + struct.unpack_from('<i', body, i + 1)[0] == rejoin]
        assert hits, f'no rejoin jump in thunk {idx}'
    for a, original in EXPECTED.items():
        for i in range(len(original)):
            bad = bytearray(original)
            bad[i] ^= 1
            code, patches = bytearray(b'sentinel'), [None]
            try:
                install(EXPECTED | {a: bytes(bad)}, code=code, patches=patches)
            except ValueError:
                assert code == b'sentinel' and patches == [None]
            else:
                raise AssertionError(f'accepted mismatch at {a:#x}+{i}')
    print(f'ELF and retail.exe: {len(WINDOWS)} windows, {len(ANCHORS)} anchors; '
          f'rejoins {[hex(r) for _, r in WINDOWS.values()]}; every byte mutation rejected atomically; '
          f'diagnostic windows {sorted(hex(d) for d in DIAG_WINDOWS)} disjoint, anchors {len(DIAG_ANCHORS)}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', type=Path, default=Path('D:/SkylineVice'))
    main(parser.parse_args().root)
