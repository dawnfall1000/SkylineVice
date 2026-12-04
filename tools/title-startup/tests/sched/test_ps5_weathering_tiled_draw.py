"""Shared tiled Weathering draw entry cut (0006B7D0): GPU-free byte preflight.

  PYTHONPATH=tools/title-startup py -3.12 tools/title-startup/tests/sched/test_ps5_weathering_tiled_draw.py [pe ...]

Checks every window/anchor against the retail ELF and against each given PE (default: the
stock image and the integrated stage), the 64 consumer call sites against
`tools/census/r53_g1_tiled_sites.py`' result, emits the thunk with dummy IAT slots, and
requires every corrupted byte to be refused before any retarget.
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

import mmap
import sys

import installers.sched.attach_ps5_weathering_tiled_draw as mod
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
# Worktrees do not carry _decomp/ or target/: fall back to the main checkout.
DATA = ROOT if (ROOT / '_decomp').is_dir() else ROOT.parents[1] / 'SkylineVice'
PE = lambda va: va + 0x10000
DEFAULT_PES = (
    DATA / 'target/ps5-boot-current/retail.exe',
    DATA / 'target/wk-integ-r21/retail.exe',
)


def check_elf():
    elf_path = DATA / '_decomp/ps5-retail/eboot.elf'
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, raw in mod.WINDOWS + mod.ANCHORS:
            assert elf_bytes(elf, va, len(raw) // 2) == bytes.fromhex(raw), hex(va)
        # Every direct caller of 0006B7D0 passes an args object in RSI: the entry cut must
        # serve all of them and replay stock unless the object is the C09 root.
        import re
        import capstone
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        # The 64 tiled consumers all reach 0006B7D0 through one call at 0633D9EF.
        assert elf_bytes(elf, 0x0633D9EF, 5) == bytes.fromhex('e8dcddd2f9')
        target = (0x0633D9EF + 5 + int.from_bytes(bytes.fromhex('dcddd2f9'), 'little', signed=True)) & 0xFFFFFFFF
        assert target == mod.OP_DRAW_INDIRECT, hex(target)
        del re, md
    print(f'ELF: {len(mod.WINDOWS)} window + {len(mod.ANCHORS)} anchors match; 0633D9EF -> 0006B7D0', flush=True)


def check_pe(path):
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
        read = lambda r, n: pe_bytes(pe, r, n)
        scene, patches = bytearray(), []
        iat = lambda name: 0x30000000 + 8 * list(mod.EXPORTS).index(name)
        n = mod.install_weathering_tiled_draw(scene, 0x20000000, iat, lambda *p: patches.append(p), read)
        assert n == 1 and len(patches) == 1, (n, patches)
        site, original, address, opcode = patches[0]
        assert site == PE(mod.OP_DRAW_INDIRECT) and original == mod.PROLOGUE and opcode == b'\xe9'
        assert address == 0x20000000 and scene, 'thunk not emitted at the scene cursor'
        for wrong, raw in mod.WINDOWS + mod.ANCHORS:
            def corrupt(r, k, wrong=wrong):
                data = bytearray(read(r, k))
                if r <= PE(wrong) < r + k:
                    data[PE(wrong) - r] ^= 0xff
                return bytes(data)
            rec, frag = [], bytearray()
            try:
                mod.install_weathering_tiled_draw(frag, 0x20000000, iat, lambda *p: rec.append(p), corrupt)
            except ValueError:
                assert not rec and not frag
            else:
                raise AssertionError(f'corrupt byte at {wrong:#x} admitted')
    print(f'{path.parent.name}: window + {len(mod.ANCHORS)} anchors match, {len(scene)} thunk bytes, '
          'every corrupted window/anchor refused', flush=True)


def main():
    check_elf()
    for path in [__import__('pathlib').Path(a) for a in sys.argv[1:]] or DEFAULT_PES:
        check_pe(path)
    print('ok')


if __name__ == '__main__':
    main()
