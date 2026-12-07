"""Engine cuts into deferred ranges and graphics depth clear (retail ELF VAs)."""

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

DEFERRED = sym("EnterNormalizedDeferredRendererGroup")  # sorted/normalized records; the zero-count edge bypasses this
DEFERRED_EXIT = sym("ReaderDeferredDeferredExit")  # stock canary and epilogue
CLEAR = sym("ReaderDeferredClear")  # after stock deferred drain, before depth-register construction
CLEAR_EXIT = sym("ReaderDeferredClearExit")  # stock CPU cache invalidation and epilogue
WINDOWS = (
    (DEFERRED, 'c4e279230d0727c709'),
    (CLEAR, 'c5f8100d30ec5801'),
)
ANCHORS = (
    (sym("ProcessDeferredRendererOperations"), '554889e5'),  # original caller word at [RBP+8]
    (sym("SaveDeferredEmbeddedDcb"), '48897b78'),  # incoming DCB saved at [RBX+78]
    (sym("DeferredDecoderSaveRawRecordCount"), '48895340'),  # raw record count at [RBX+40]
    (sym("DeferredDecoderSaveRawRecordSpan"), '4889b310040000'),  # raw records at [RBX+410]
    (sym("ReaderDeferredAnchorsAnchor9"), '4585db0f8474eb0000'),  # normalized count and empty edge
    (sym("ReaderDeferredAnchorsAnchor10"), 'b90a010000'),  # bit-10 extraction control
    (sym("ReaderDeferredAnchorsAnchor11"), 'b808010000'),  # bit-8 extraction control
    (sym("ReaderDeferredAnchorsAnchor12"), '41f7c10000002075e3'),  # typed records bypass range prepass
    (sym("CollectDeferredDcbLocalEventBits8And10"), 'c44278f7d9c5e1dbd94508dec44270f7d9'),  # local event flag extraction
    (sym("LoadDeferredPresentPortAndSlot"), '8b350ba6390e8b153d8a790e488b7b78'),  # title VideoOut port/slot and owning DCB
    (sym("call_sceAgcCbReleaseMem_22fd5"), 'e8665ff408'),  # DCB-local release
    (sym("call_sceAgcDcbWaitRegMem_22ffd"), 'e8de61f408'),  # matching wait
    (sym("ReaderDeferredAnchorsAnchor17"), '41f6c7600f94c00a03a8010f84d0000000'),  # global acquire predicate
    (sym("SkipOutOfRangeDeferredTypedOpcode"), '4180fe060f87e9feffff'),  # unrecognized typed byte goes to next record
    (sym("ResolveSelectedOutputForDccRetile"), '8b050e7f790e488b0df780790e'),  # op 2 selects current output (not record operands)
    (sym("ReaderDeferredAnchorsAnchor20"), '488b4b7848b8fff0020070000000480981a8fdffff'),  # ctx+123B8 dirty OR
    (sym("InvalidateDeferredRetileCachedTargetAndCount"), '48c78108dafeff00000000c78118c1000000000000'),  # ctx+18 and DCB+C118 invalidation
    (sym("LoadDeferredTrailingAcquireAddressAndSize"), '4d8b4710458b4f08'),  # resource-local trailing acquire: address and length
    (sym("ReaderDeferredAnchorsAnchor23"), '488d0d224c780e'),  # retile program cell A
    (sym("ReaderDeferredAnchorsAnchor24"), '488d0dcf17780e'),  # retile program cell B
    (sym("ReaderDeferredAnchorsAnchor25"), '4489e2c1e20809d18908'),  # typed ordinal in header
    (sym("ReaderDeferredAnchorsAnchor26"), 'e8445ff408'),
    (DEFERRED_EXIT, '488b053d863b0a'),
    (sym("ReaderDeferredAnchorsAnchor27"), '0008080002000100'),  # decoder masks (ELF rodata)
    (sym("ReaderDeferredAnchorsAnchor28"), '60102004'),
    (sym("ReaderDeferredAnchorsAnchor29"), '448ba790e60100'),
    (sym("ReaderDeferredAnchorsAnchor30"), '41f7c100000f00'),
    (sym("ReaderDeferredAnchorsAnchor31"), 'c5fa1044116c'),
    (CLEAR_EXIT, '488bb5a8f9ffff'),
    # Contract anchors outside the decoder: stock callers pass the embedded
    # DCB (ctx+12610). The selected UI rollover sources ctx from the HAL.
    (sym("ReaderDeferredAnchorsAnchor32"), '4c8dbf10260100'),
    (sym("rollover_process_deferred_operations"), 'e886b5e2fe'),
    (sym("ReaderDeferredAnchorsAnchor34"), '4d8bb424a09b0000'),
    (sym("RollScaleformRendererCommandContextCall"), 'e8425d7dff'),
    (sym("ReaderDeferredAnchorsAnchor36"), '4c8dbf10260100'),
    (sym("ReaderDeferredAnchorsAnchor37"), 'e820aa0d02'),
)
SYMBOLS = {
    'deferred': b'skylinevice_reader_deferred_ranges',
    'clear': b'skylinevice_reader_deferred_depth_clear',
}
EXPORTS = tuple(SYMBOLS.values())


def emit_thunk(base, site, original, iats):
    t = _Thunk(base, _pe(site), original, iats)
    if site == DEFERRED:
        t.emit('488b7378')  # RSI = stock DCB (ctx+12610)
        t.emit('4c89fa')  # RDX = normalized record array
        t.emit('4c8b9c2400020000418b0b')  # ECX = saved r11d (normalized count)
        t.emit('4c8b4508')  # R8 = original ProcessDeferredRendererOperations return PC
        t.emit('4989d9')  # R9 = stock decoder locals (witness only)
        key, done, displacement = 'deferred', DEFERRED_EXIT, 5
    elif site == CLEAR:
        t.emit('488bb5a8f9ffff')  # RSI = ctx
        t.emit('4c89fa')  # RDX = backing (r15)
        t.emit('8b8decf9ffff')  # ECX = saved packed logical range
        key, done, displacement = 'clear', CLEAR_EXIT, 4
    else:
        raise ValueError(f'unknown deferred cut {site:#x}')
    t.image()
    t.call(key)
    t.emit('83f801')
    t.rel('0f84', 'native')
    t.emit('85c0')
    t.rel('0f85', 'reject')
    t.restore()
    t.replay(disp_offset=displacement, rip_end=len(bytes.fromhex(original)))
    t.at('native')
    t.restore()
    t.resume(done)
    return t.finish()


def install_reader_deferred(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for va, raw in WINDOWS + ANCHORS:
        value = bytes.fromhex(raw)
        if read_bytes(_pe(va), len(value)) != value:
            raise ValueError(f'unexpected deferred-reader bytes at ELF {va:#010x}')
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    code, patches = bytearray(), []
    for site, original in WINDOWS:
        start = scene_code_rva + len(scene_code) + len(code)
        code.extend(emit_thunk(start, site, original, iats))
        patches.append((_pe(site), original, start, b'\xe9'))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
