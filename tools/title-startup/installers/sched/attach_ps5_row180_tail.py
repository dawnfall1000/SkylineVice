"""Row-180 tail unlit owner. ELF VAs; one owner per patched window."""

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

from hashlib import sha256

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_unlit_warmup import (
    ANCHORS as UNLIT_ANCHORS,
    EXPORTS as UNLIT_EXPORTS,
    FRAME_BIND,
    PUBLISH,
    PUBLISH_DIGEST,
    PUBLISH_END,
    WARM,
    WINDOWS,
    emit_unlit_publication,
)

EXPORTS = (UNLIT_EXPORTS[0], b'skylinevice_row180_tail_warm', UNLIT_EXPORTS[2])
ANCHORS = UNLIT_ANCHORS | {
    sym("Row180C08ReadersTripleCallAnchor22"): 'e8639e2afc4883c4204d89e6813d2ab10c',
    sym("Row180TailAnchorsSite2"): 'cd41',
    sym("Row180PhG1AncestrySite93"): '4889dfe81b83b1f9ff0d3550ed074889dfe8bd82b1f9b0014883c4085b5dc3',
}


def replace_row180_tail_unlit(replace_instructions, export_iat_rva):
    """Use at the incumbent inline publisher, never layered onto it."""
    replace_instructions(_pe(PUBLISH), _pe(PUBLISH_END), PUBLISH_DIGEST,
                         emit_unlit_publication(export_iat_rva))


def preflight_publication(read_instructions):
    raw = read_instructions(_pe(PUBLISH), PUBLISH_END - PUBLISH)
    if sha256(raw).hexdigest() != PUBLISH_DIGEST:
        raise ValueError(f'Unexpected row-180 tail publication bytes at ELF {PUBLISH:#010x}')


def install_row180_tail(scene_code, scene_code_rva, export_iat_rva,
                        app_retarget, read_instructions):
    for elf, raw in (WINDOWS | ANCHORS).items():
        expected = bytes.fromhex(raw)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f'Unexpected row-180 tail bytes at ELF {elf:#010x}')
    iats = {key: export_iat_rva(name) for key, name in zip(('warm', 'frame'), EXPORTS[1:], strict=True)}
    pending, blob = [], bytearray()
    for elf, raw in WINDOWS.items():
        base = scene_code_rva + len(scene_code) + len(blob)
        t = _Thunk(base, _pe(elf), raw, iats)
        if elf == WARM:
            # Keep original R9 saved. Invalid R9 is part of *native* admission,
            # not a reason to block another owner's untouched stock call.
            t.emit('4d85c9')                      # test r9, r9
            t.rel('0f85', 'check_owner')          # R9 still nonzero: normalize to invalid ret below
            t.emit('4c8b4d08')                    # r9 = parent return word
            t.rel('e9', 'classify')
            t.at('check_owner')
            t.emit('4531c9')                      # r9d = 0
            t.at('classify')
            t.image()
            t.call('warm')
            t.emit('85c0')
            t.rel('0f84', 'stock')
            t.emit('83f801')
            t.rel('0f85', 'reject')
            t.restore()
            t.emit('41bf00000000')                # no stock temporary row vector
            t.resume(sym("Row180TailRow180TailSite5"))                  # preserve the two original CPU list frees
            stock = sym("AppendRetailGraphicsRecipeStageRows")
        elif elf == FRAME_BIND:
            t.emit('4889fe')                      # classify exact bound effect
            t.image()
            t.call('frame')
            t.emit('85c0')
            t.rel('0f85', 'reject')               # only owned, nonempty unported bind
            stock = sym("ResolveRetailTechniquePassAndRecipe")
        else:
            raise AssertionError(f'Unexpected row-180 tail cut {elf:#x}')
        t.at('stock')
        t.restore()
        t.emit('50')
        t.rel('488d05', _pe(elf + 5))
        t.emit('48870424')                        # exact original return; keep RAX and outgoing stack
        t.rel('e9', _pe(stock))
        blob.extend(t.finish())
        pending.append((_pe(elf), raw, base, b'\xe9'))
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(blob)
