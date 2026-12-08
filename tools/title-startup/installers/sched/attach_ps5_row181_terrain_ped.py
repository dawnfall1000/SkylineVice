"""World-feature readers that keep a fence (phase 2 of the cut rework, family 'world').

The resources (row-181 terrain/PED, depth-pyramid companion, particle state banks) are
created by the stock calls through the shared primitive owners; their engine cells hold
real records. Only the readers whose function goes on to a console call (AGC/AgcDriver
import or the thread render context at fs:[0]-0x28) keep a fence. The fence loads the
record the stock instruction loads, asks `skylinevice_world_record_native` whether a
shared registry owns a native half for it, refuses (UD2 after a named log line) when it
does, and otherwise replays the stock instruction. Class table: target/wk-p2-world.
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

import struct
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b'skylinevice_world_record_native',)

# Class-4 readers of the row-181 terrain/PED cells (ELF site, original RIP-relative load).
# Functions: 000500F0, 009345D0, 01319F00, 05C74B50 (PED workspace), 0354A0F0, 06445EB0
# (terrain VT cell 0C36BA48), 0091F4A0 (terrain geometry cells 0BDCAA10..28).
READS = (
    (0x00055894, '488b3585d8ea0b'), (0x000558B9, '488b3588d8ea0b'),
    (0x0091F8E7, '488b053ab14a0b'), (0x0091F951, '488b0dd0b04a0b'), (0x0091FB4A, '488b05d7ae4a0b'),
    (0x0091FBC4, '488b0d5dae4a0b'), (0x0091FC0C, '488b0505ae4a0b'), (0x0091FC6F, '488b15a2ad4a0b'),
    (0x0091FFFC, '488b150daa4a0b'), (0x00920067, '488b15a2a94a0b'), (0x009200BE, '488b0563a94a0b'),
    (0x0092023F, '488b35daa74a0b'),
    (0x0093460C, '488b150deb5c0b'), (0x0093464C, '488b15f5ea5c0b'), (0x009346CF, '48833d49ea5c0b00'),
    (0x009346F3, '488b1526ea5c0b'), (0x00934728, '48833d18ea5c0b00'), (0x00934754, '488b15ede95c0b'),
    (0x0131AD62, '488b05af83be0a'), (0x0131AD80, '488b05b983be0a'),
    (0x0354A8CD, '488b057411e208'), (0x0354A94C, '488b0df510e208'),
    (0x05C74B5F, '488b0db2e52806'), (0x05C74B8B, '488b1586e52806'), (0x05C74BD8, '48833d60e5280600'),
    (0x05C74C0B, '488b0d2ee52806'), (0x05C74C77, '488b0dc2e42806'),
    (0x06445EC9, '488b05785bf205'), (0x06445F48, '488b0df95af205'), (0x06446180, '488b05c158f205'),
)


def rip_cell(site, original):
    """ELF cell addressed by a 7/8-byte REX.W RIP-relative mov/lea/cmp-imm8 at `site`."""
    raw = bytes.fromhex(original)
    if raw[0] not in (0x48, 0x4c) or raw[1] not in (0x8b, 0x8d, 0x83) or raw[2] & 0xc7 != 0x05:
        raise ValueError(f'world fence: not a RIP-relative load at ELF {site:08x}: {original}')
    end = 8 if raw[1] == 0x83 else 7
    if len(raw) != end:
        raise ValueError(f'world fence: unexpected length at ELF {site:08x}: {original}')
    return site + end + struct.unpack_from('<i', raw, 3)[0], end


def world_fence(base, site, original, iat):
    """Thunk for one class-4 reader: RSI = [cell], EDX = site, call, refuse on 1, else replay."""
    cell, end = rip_cell(site, original)
    t = _Thunk(base, _pe(site), original, {'native': iat})
    t.rel('488b35', _pe(cell))          # mov rsi, [cell] (the record the stock load reads)
    t.emit(b'\xba' + struct.pack('<I', site))
    t.image()
    t.call('native')
    t.emit('85c0')
    t.rel('0f85', 'reject')
    t.restore()
    t.replay(3, end)
    return t.finish()


def install_world_fences(sites, scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Byte-check every reader, then append one fence thunk per site and retarget."""
    for site, original in sites:
        if read_bytes(_pe(site), len(bytes.fromhex(original))) != bytes.fromhex(original):
            raise ValueError(f'world fence: unexpected bytes at ELF {site:08x}')
    iat = export_iat_rva(EXPORTS[0])
    fragment, pending = bytearray(), []
    for site, original in sites:
        at = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(world_fence(at, site, original, iat))
        pending.append((_pe(site), original, at, b'\xe9'))
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(pending)


def install_row181_terrain_ped(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    return install_world_fences(READS, scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes)
