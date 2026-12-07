"""One checked entry owner per spelling of the shared render-config cache."""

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

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_late_im import CALLS, LOADS, WINDOWS as LATE_WINDOWS
from installers.sched.attach_ps5_row180_passtables import EXPORTS as TABLE_EXPORTS

EXPORTS = (b"skylinevice_row180_intern_alt", b"skylinevice_row180_intern_alt_is_config")
INTERN = (sym("InternRenderConfiguration"), sym("InternRenderConfigurationAlternateEntry"))
IM_BIND = sym("Row180InternAltImBind")
WINDOWS = {**dict.fromkeys(INTERN, bytes.fromhex('554889e54157')),
           IM_BIND: bytes.fromhex('483bb7e0210100')}
ANCHORS = {
    sym("Row180InternAltAnchorsSite4"): bytes.fromhex('498b5168'),
    sym("Row180InternAltAnchorsSite5"): bytes.fromhex('cd41'),
    sym("Row180InternAltAnchorsSite6"): bytes.fromhex('cd41'),
    sym("Row180InternAltAnchorsSite7"): bytes.fromhex('e8ff1aa600'),
    sym("Row180InternAltAnchorsSite8"): bytes.fromhex('4c897308'),
    **{site: LATE_WINDOWS[site] for site in CALLS},
}


def intern_alt_passtables_iat(export_iat_rva):
    """Existing SR/bind guards also recognize the general owner's records."""
    return lambda n: export_iat_rva(EXPORTS[1] if n == TABLE_EXPORTS[4] else n)


def install_row180_intern_alt(scene_code, scene_code_rva, export_iat_rva,
                              app_retarget, read_instructions):
    for elf, raw in (*WINDOWS.items(), *ANCHORS.items()):
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f'Unexpected render-config bytes at ELF {elf:#010x}')
    iats = {key: export_iat_rva(name) for key, name in zip(('intern', 'config'), EXPORTS, strict=True)}
    fragment, patches = bytearray(), []
    for elf, raw in WINDOWS.items():
        base = scene_code_rva + len(scene_code) + len(fragment)
        t = _Thunk(base, _pe(elf), raw.hex(), iats)
        if elf in INTERN:
            t.emit('4889fe')  # RSI = original key; the stock second arg remains live on replay
        t.image()
        t.call('intern' if elf in INTERN else 'config')
        # intern returns usize (RAX); is_config returns u32, so only EAX is defined
        # (r50-r3 export-result audit).
        t.emit('4885c0' if elf in INTERN else '85c0')
        if elf in INTERN:
            t.rel('0f84', 'stock')
            t.emit('4883f801')
            t.rel('0f84', 'reject')
            t.emit('4883f802')
            t.rel('0f84', 'assert')
            t.keep_result()
            t.restore()
            t.emit('c3')
            t.at('assert')
            t.restore()
            # Original failure class (not the interior TLS/lock continuation).
            t.emit('cd410f0b')
        else:
            t.rel('0f85', 'reject')
        t.at('stock')
        t.restore()
        t.replay()
        fragment.extend(t.finish())
        patches.append((_pe(elf), raw.hex(), base, b'\xe9'))
    for p in patches:
        app_retarget(*p)
    scene_code.extend(fragment)


def loads_only_retarget(app_retarget):
    """Leave the seven existing CALLs byte-stock; the common entry now owns them."""
    skipped = {_pe(elf) for elf in CALLS}
    return lambda rva, *args: None if rva in skipped else app_retarget(rva, *args)


def readers_only_retarget(app_retarget):
    """Transfer both overlapping entries out of the pass-table installer."""
    skipped = {_pe(elf) for elf in INTERN}
    return lambda rva, *args: None if rva in skipped else app_retarget(rva, *args)
