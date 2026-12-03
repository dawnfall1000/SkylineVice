"""Preserve the stock external-root constructor and qualify its native atlas shell."""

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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

SITE = 0x0643DDB1  # after the 0643DD8F call, stack cleanup, and shell+59 publication
ORIGINAL = '488b0d38c13208'  # mov rcx,[DEFAULT_A]
DEFAULT_A = 0x0E769EF0
PRESET = 0x0BE8472C
DEFAULT_RESUME = 0x0643E041
FIVE_WAY = 0x0643E2E2
FIVE_WAY_ORIGINAL = '488b051fd7f205'  # mov rax,[BA08]
FIVE_WAY_RESUME = 0x0643E383  # stock CPU bookkeeping, not a bypass of it
RESTORE_DEFAULT = 0x0643EE70
RESTORE_DEFAULT_ORIGINAL = '488b0579b03208'
RESTORE_DEFAULT_RESUME = 0x0643EED7
WINDOWS = ((SITE, ORIGINAL), (FIVE_WAY, FIVE_WAY_ORIGINAL),
           (RESTORE_DEFAULT, RESTORE_DEFAULT_ORIGINAL))
ANCHORS = (
    (0x0643DCE9, '48890530ddf205'),  # shell publication
    (0x0643DD02, '488b352fddf205488b0d18ddf205'),  # atlas vector and backing
    (0x0643DD56, '4889c7be2805000041b9010000004531c0'),
    (0x0643DD88, 'c7042401000000e89c0b91024883c440'),  # external mode and call
    (0x0643DDAD, '44886859'),
    (0x08D4EA09, '498946184d896e2049897e2849894e30'),  # owned/borrowed fields
    (0x08D4EB49, '49c704c400000000'),  # external-mode empty vector entry
    (0x0643DE29, '488b15b0231008'),  # second default root
    (0x0643DEBE, '488b3d33f33308'),  # third default root
    (DEFAULT_RESUME, 'b9020000000f42ca'),
    (0x0643E027, '8b15ff66a405'),
    (0x0643E375, 'c605fc11f30501c6057d4df30500'),
    (FIVE_WAY_RESUME, 'e878d49afd'),
    (RESTORE_DEFAULT_RESUME, 'c705238af20500000000'),
    (0x0023F8B5, '4c8b1d9cc3570e0fb74212'),  # access bookkeeping registry and backing ID
    (0x0354A54D, '488b0d0c15e20889c2c1ea02'),  # BA60 semantic slot
    (0x0374568B, '0fb64858488b44c818'),  # shell mode -> source backing
    (0x03745721, 'e8da51b2fc'),  # actual copy (not 0023F890)
    (0x09AB28F0, '00000000000000000000000042000000'),  # first four source box coordinates
)
EXPORTS = (b'skylinevice_row181_terrain_shell', b'skylinevice_row181_terrain_index_mode')


def install_row181_terrain_consumers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, raw in WINDOWS + ANCHORS:
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f'Unexpected terrain consumer bytes at ELF {elf:#010x}')
    target = scene_code_rva + len(scene_code)
    t = _Thunk(target, _pe(SITE), ORIGINAL, {'shell': export_iat_rva(EXPORTS[0])})
    t.emit('4889c6')  # rsi = RAX, stock shell (before changing rdi)
    t.image()
    t.call('shell')
    # The mounted owner leaves only CPU scalar publications; no pool indices.
    t.emit('83f803')
    t.rel('0f84', 'mounted')
    t.restore()
    t.replay(disp_offset=3, rip_end=7)
    t.at('mounted')
    t.restore()
    t.rel('8b15', _pe(PRESET))  # edx = stock preset
    t.emit('83fa02')  # E041's cmovb consumes these exact flags.
    t.resume(DEFAULT_RESUME)
    code = t.finish()
    patches = [(_pe(SITE), ORIGINAL, target, b'\xe9')]
    for mode, (site, original, resume) in enumerate((
        (FIVE_WAY, FIVE_WAY_ORIGINAL, FIVE_WAY_RESUME),
        (RESTORE_DEFAULT, RESTORE_DEFAULT_ORIGINAL, RESTORE_DEFAULT_RESUME),
    )):
        address = target + len(code)
        t = _Thunk(address, _pe(site), original, {'index': export_iat_rva(EXPORTS[1])})
        t.image()
        t.emit(b'\xbe' + mode.to_bytes(4, 'little'))
        t.call('index')
        t.emit('85c0')
        t.rel('0f85', 'native')
        t.restore()
        t.replay(disp_offset=3, rip_end=7)
        t.at('native')
        t.restore()
        t.resume(resume)
        code.extend(t.finish())
        patches.append((_pe(site), original, address, b'\xe9'))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(WINDOWS)
