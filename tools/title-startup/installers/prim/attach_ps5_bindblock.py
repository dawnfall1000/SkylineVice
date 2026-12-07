"""PR3 augmentation for the incumbent normalized decoder window. Not a second owner."""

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


import installers.prim.attach_ps5_reader_deferred as prior
from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_bindblock_deferred",)
WINDOWS = prior.WINDOWS
ANCHORS = prior.ANCHORS + (
    (sym("DeferredRecordFlagBits5And6Count"), '41f6c201'),
    (sym("BindblockAnchorsAnchor2"), '4489f841d1efc1e01a4183e720'),
    (sym("BindblockAnchorsAnchor3"), 'b89fffff1f'),
    (sym("BindblockAnchorsAnchor4"), '41f7c600000020'),
    (sym("SkipOutOfRangeDeferredTypedOpcode"), '4180fe060f87e9feffff'),
    (sym("BindblockAnchorsAnchor6"), '488d0dc3bad209486304814801c8ffe0'),
)


def emit_thunk(base, site, original, iats):
    if site != prior.DEFERRED:
        return prior.emit_thunk(base, site, original, iats)
    t = _Thunk(base, _pe(site), original, iats)

    def call(key):
        t.emit('488b73784c89fa4c8b9c2400020000418b0b')  # DCB, records, saved r11d
        t.image()
        t.call(key)
        t.emit('83f801')
        t.rel('0f84', 'native')
        t.emit('85c0')
        t.rel('0f85', 'reject')

    call('new')
    call('deferred')  # zero preserves the old admission/stock decision
    t.restore()
    t.replay(disp_offset=5, rip_end=len(bytes.fromhex(original)))
    t.at('native')
    t.restore()
    t.resume(prior.DEFERRED_EXIT)
    return t.finish()


def install_bindblock(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for va, raw in WINDOWS + ANCHORS:
        value = bytes.fromhex(raw)
        if read_bytes(_pe(va), len(value)) != value:
            raise ValueError(f'unexpected bindblock bytes at ELF {va:#010x}')
    iats = {key: export_iat_rva(name) for key, name in prior.SYMBOLS.items()}
    iats['new'] = export_iat_rva(EXPORTS[0])
    emitted, patches = bytearray(), []
    for va, original in WINDOWS:
        start = scene_code_rva + len(scene_code) + len(emitted)
        emitted.extend(emit_thunk(start, va, original, iats))
        patches.append((_pe(va), original, start, b'\xe9'))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(emitted)
    return len(patches)
