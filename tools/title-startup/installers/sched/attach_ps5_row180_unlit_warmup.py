"""Row 180's unlit effect publication and exact warm / frame consumers."""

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
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

PUBLISH = sym("Row180UnlitWarmupPublish")
PUBLISH_END = sym("Row180UnlitWarmupPublishEnd")
PUBLISH_DIGEST = 'f2d89847b1c8137eeb11eae1de284ed547bfde2d8969bba6f325ee2c2f1eaab7'
WARM = sym("Row180UnlitWarmupWarm")
FRAME_BIND = sym("Row180UnlitWarmupFrameBind")
EXPORTS = tuple(b'skylinevice_row180_unlit_' + n for n in (b'publish', b'warm', b'is_native'))
WINDOWS = {WARM: 'e8e2860602', FRAME_BIND: 'e8a662b2fd'}
ANCHORS = {
    sym("Row180UnlitWarmupAnchorsSite5"): 'e88817fdfb',
    sym("CallRetailModeTwoGeometryInitializer"): 'e8639dfeff',
    sym("Row180UnlitWarmupAnchorsSite7"): '488b35e96d8d050fb615ea6d8d054c8b058394ef07',
    sym("Row180UnlitWarmupAnchorsSite8"): '4d8b7c2408418b742404488d95c0fbffff4c89e94c89ffe8168506024d85ff',
    sym("Row180UnlitWarmupAnchorsSite9"): '4c8b35697a6f08',
    sym("Row180UnlitWarmupAnchorsSite10"): '0fb615577a6f084c89f731c9488bb0d8ffffff',
    sym("ResolveRetailTechniquePassAndRecipe"): '4c8b87680c0000',
    sym("ReadRetailGraphicsRecipeEffectPassTable"): '488bbe980c0000',
    sym("Row180UnlitWarmupAnchorsSite13"): '488905c7327b0b',
}


def emit_unlit_publication(export_iat_rva):
    """Use in place of (not layered on) the existing inline unlit-state arm."""
    code = bytearray()

    def rel(op, target):
        code.extend(bytes.fromhex(op))
        code.extend(struct.pack('<i', target - (_pe(PUBLISH) + len(code) + 4)))

    rel('488d3d', 0)                              # RDI: mapped title base
    code.extend(bytes.fromhex('488b7508'))        # RSI: original producer return
    rel('ff15', export_iat_rva(EXPORTS[0]))
    code.extend(bytes.fromhex('84c075020f0b'))    # existing native-owner failure
    rel('e9', _pe(PUBLISH_END))
    return code


def install_row180_unlit_warmup(scene_code, scene_code_rva, export_iat_rva,
                                app_retarget, read_instructions):
    for elf, raw in (WINDOWS | ANCHORS).items():
        expected = bytes.fromhex(raw)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f'Unexpected unlit warmup bytes at ELF {elf:#010x}')
    iats = {key: export_iat_rva(name) for key, name in zip(('warm', 'frame'), EXPORTS[1:], strict=True)}
    pending, blob = [], bytearray()
    for elf, raw in WINDOWS.items():
        base = scene_code_rva + len(scene_code) + len(blob)
        t = _Thunk(base, _pe(elf), raw, iats)
        if elf == WARM:
            # RDI replaced with image; original RSI effect, EDX selector,
            # ECX topology and R8 layout. R9 carries the exact worker return.
            t.emit('4d85c9')
            t.rel('0f85', 'reject')
            t.emit('4c8b4d08')
            t.image()
            t.call('warm')
            t.emit('85c0')
            t.rel('0f84', 'stock')
            t.emit('83f801')
            t.rel('0f85', 'reject')
            t.restore()
            t.emit('41bf00000000')               # no guest temporary rows to free
            t.resume(sym("Row180TailRow180TailSite5"))                 # preserve both original list frees
            stock = sym("AppendRetailGraphicsRecipeStageRows")
        else:
            t.emit('4889fe')                     # classify exact bound effect
            t.image()
            t.call('frame')
            t.emit('85c0')
            t.rel('0f85', 'reject')              # no native renderer for this batch
            stock = sym("ResolveRetailTechniquePassAndRecipe")
        t.at('stock')
        t.restore()
        t.emit('50')
        t.rel('488d05', _pe(elf + 5))
        t.emit('48870424')                       # exact stock return word, RAX intact
        t.rel('e9', _pe(stock))
        blob.extend(t.finish())
        pending.append((_pe(elf), raw, base, b'\xe9'))
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(blob)
