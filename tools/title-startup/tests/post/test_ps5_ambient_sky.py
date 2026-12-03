"""Preflight and Rust/RTX tests for the SkyClassified (passes 10-13) compute lowering.

Usage: py -3.12 tools/title-startup/tests/post/test_ps5_ambient_sky.py --scratch <dir> [--vulkan]

There is no installer for this module: the lowering is called by `record_arm`, so nothing in the
retail image is patched. The preflight only proves that the stock scheduler-arm facts the lowering
replaces (`02D75D6F..02D75E1F`) are intact in the ELF and both staged PEs. The Rust tests read the
local dump (G:/GTAVIPS5/shaders.rpf, or SKYLINEVICE_SHADERS_RPF); no title bytes are stored.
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
import mmap
import os
from pathlib import Path
import subprocess
import tempfile

from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
PES = [ROOT / f'target/{stage}/retail.exe' for stage in (
    'ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe')]

# Stock arm facts the SkyClassified lowering replaces (ELF VA, bytes). RIP-relative operands are
# not compared (they are identical in the PEs, but are not what the lowering depends on).
ARM_FACTS = (
    (0x02D75D6F, 'ff5068'),                           # +68 pass entry 0x0B+2q (pass 11 / 13)
    (0x02D75D8A, 'ff90d8000000'),                     # +D8 semantic D0B55B2 = root inline view (B2)
    (0x02D75D9D, '31d2ff9070010000'),                 # xor edx,edx ; +170 indirect (args + 0)
    (0x02D75DE6, 'ff5068'),                           # +68 pass entry 0x0A+2q (pass 10 / 12)
    (0x02D75E01, 'ff90d8000000'),                     # +D8 semantic D0B55B2
    (0x02D75E14, 'ba20000000ff9070010000e9a7000000'), # edx=0x20 ; +170 indirect (args + 0x20) ; jmp 02D75ECB
    (0x02D75E1F, 'e9a7000000'),                       # arm exit to the join
)


def preflight():
    with (ROOT / '_decomp/ps5-retail/eboot.elf').open('rb') as f, \
            mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, hex_bytes in ARM_FACTS:
            assert elf_bytes(elf, va, len(hex_bytes) // 2) == bytes.fromhex(hex_bytes), hex(va)
    for path in PES:
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            for va, hex_bytes in ARM_FACTS:
                assert pe_bytes(pe, va + 0x10000, len(hex_bytes) // 2) == bytes.fromhex(hex_bytes), (path, hex(va))
    print(f'preflight: {len(ARM_FACTS)} stock arm facts in the ELF and {len(PES)} PEs; '
          'no patch windows (nothing to overlap with the integrated set)', flush=True)


def run_rust(scratch, vulkan):
    arena = ROOT / 'crates/skylinevice-arena-host/src'
    dep = ROOT / 'target/arena-host/release/deps'
    mods = ('startup_effect_db', 'startup_effect_readiness', 'startup_ambient_sky')
    fixture = '''#![allow(dead_code)]
mod renderer_memory {
    pub(crate) fn with_startup_device<T>(
        _: impl FnOnce(&ash::Instance, ash::vk::PhysicalDevice, &ash::Device) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> { anyhow::bail!("renderer entry routing is not installed in the fixture") }
}
''' + ''.join(f'#[path = "{(arena / (m + ".rs")).as_posix()}"]\nmod {m};\n' for m in mods)
    with tempfile.TemporaryDirectory(prefix='ambsky-', dir=scratch) as out:
        source, binary = Path(out, 'fixture.rs'), Path(out, 'fixture.exe')
        source.write_text(fixture, encoding='utf-8')
        subprocess.run(['rustc', '--edition=2024', '--test', str(source), '-o', str(binary),
                        '-L', f'dependency={dep}', '--extern', f'ash={dep / "libash-1a73d902eb6b27d5.rlib"}',
                        '--extern', f'anyhow={dep / "libanyhow-f75d33db06c286de.rlib"}'], check=True)
        env = dict(os.environ, VK_LOADER_LAYERS_DISABLE='~implicit~')
        subprocess.run([str(binary), '--nocapture', '--test-threads=1', 'startup_ambient_sky::']
                       + (['--include-ignored'] if vulkan else []), check=True, timeout=600, env=env)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--scratch', required=True, type=Path)
    parser.add_argument('--vulkan', action='store_true')
    args = parser.parse_args()
    preflight()
    run_rust(args.scratch, args.vulkan)


if __name__ == '__main__':
    main()
