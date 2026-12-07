"""Row 180 weathering, round 3 (ELF VAs; PE RVA = VA + 0x10000).

Replaces ``install_row180_weathering2`` (never stack it with v1/v2: the declaration,
second-selector, seed, recipe and 42 semantic windows are the same bytes).

* ``0252F389`` declaration: v1 snapshot + the retained CPU effect, stored into
  ``0B3F4EB8`` where the stock store at ``0252F38E`` would put the registry object.
* ``0252F803`` seeded vertex buffer ``02C1F370``: native host-visible vertex buffer
  (same bytes the stock call would copy from the stack span).
* ``0252F993`` recipe loop: **not replaced**. The gate pre-validates the 130 interns
  through the render-configuration interner; the stock loop then runs unchanged.
* ``03160A1F`` per-frame update ``026A900`` and ``0633A1FE`` shell destructor
  ``0330C590`` for the native shell.
* Eight direct loads of ``0B3F4EB8`` get owner-qualified focused traps, except the generator
  block (r54-p9, below).
* ``0633C8E8`` (generator, CS 5-3147) is a **cut**: the window from the effect-cell reader through
  the ``call 00920B80`` at ``0633CA6A`` is skipped and the thunk resumes at the join ``0633CA6F``
  after the native owner recorded the same dispatch. ``tools/census/r54_p9_cut_liveness.py`` proves
  the skip pure: no callee-saved register or stack slot written by the window is read after the
  join, and no branch from outside lands inside it.
* ``0315DCFC`` (reset, CS 5-3148) is a **cut** (r55-n3): the window through the ``call 00920B80`` at
  ``0315DED9`` is skipped after the native owner recorded the reset; the thunk then reproduces the
  two values the stock window leaves live at the join ``0315DEDE``: ``R14D = ((R14D >> EBX) >> 1) + 7``
  and ``[RSP+0x60] = (R9D >> 1) + 7`` (``0315DD0F``, ``0315DE64..0315DEA6``).
* ``0633AF55`` (accumulate, CS 5-3145, ctx = ``RBX``) and ``0633BFE2`` (classifier, CS 5-3146, ctx =
  ``R14``) are **cuts** of the same kind (r55-n3): pure skips through their ``call 00920B80``
  (``0633B0F3``/``0633C15A``), join ``0633B0F8``/``0633C15F``. The ctx slot binds before the windows stay
  stock; the native owner reads the engine's ctx slot tables (``startup_weathering_compute``).
* ``041EAFBB`` (tile-resource factory ``041EA650``): captures the pixel extent
  (``R14D = w + 31``, ``R12D = h``) that the tile counts in ``[0B3F53E4/E8]`` no longer carry.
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

from installers.symbols import sym
import hashlib

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_weathering import (
    ANCHORS as V1_ANCHORS, BUFFER, CALLS, DECLARE, RECIPE, SECOND, SEM_WINDOWS, _BODY,
)

EXPORTS = (
    b'skylinevice_drop_row180_weathering',
    b'skylinevice_prepare_row180_weathering3',
    b'skylinevice_row180_weathering3_effect',
    b'skylinevice_row180_weathering3_seed',
    b'skylinevice_row180_weathering3_gate',
    b'skylinevice_row180_weathering3_update',
    b'skylinevice_row180_weathering3_retire',
    b'skylinevice_row180_weathering3_reader',
    b'skylinevice_weathering_generator',
    b'skylinevice_weathering_extent',
    b'skylinevice_weathering_reset',
    b'skylinevice_weathering_accumulate',
    b'skylinevice_weathering_classifier',
)
_KEYS = ('drop', 'prepare', 'effect', 'seed', 'gate', 'update', 'retire', 'reader',
         'generator', 'extent', 'reset', 'accumulate', 'classifier')

UPDATE = (sym("Row180Weathering3UpdateAnchor5"), 'e8dc9e10fd')   # call 026A900 (full-range type-1 update of the shell)
RETIRE = (sym("Row180Weathering2AnchorsAnchor10"), 'e88d23fdfc')   # call 0330C590 (shell destructor)
READERS = (                           # mov reg,[0B3F4EB8]; each 7 bytes, rip-relative at +3
    (sym("Row180Weathering2AnchorsAnchor1"), '488b1dbb5c0a0a'), (sym("Row180Weathering2AnchorsAnchor2"), '488b1dbd5a0a0a'),
    (sym("Row180Weathering2AnchorsAnchor3"), '488b05b5712908'), (sym("Row180Weathering2AnchorsAnchor4"), '488b055c9f0b05'),
    (sym("Row180Weathering2AnchorsAnchor5"), '488b05cf8e0b05'), (sym("Row180Weathering2AnchorsAnchor6"), '488b3dcc8a0b05'),
    (sym("Row180Weathering2AnchorsAnchor7"), '488b05c9850b05'), (sym("Row180Weathering2AnchorsAnchor8"), '488b0517750b05'),
)
RESET = READERS[2]                     # 0315DCFC mov rax,[0B3F4EB8]: the reset cut, not a reader
assert RESET[0] == sym("Row180Weathering2AnchorsAnchor3")
RESET_JOIN = sym("Row180Weathering3ResetJoin")                # first byte after `call 00920B80` at 0315DED9
RESET_CTX = '4c89e2'                   # mov rdx,r12 (ctx, [r12+12198] is the first window store)
# Registers live at the join, reproduced from the entry values (EBX = mip shift, R9D = width >> EBX
# from 0315DCF7, R14D = height from 0315DCB7): 0315DD0F, 0315DE64, 0315DE8F, 0315DEA2, 0315DEA6.
RESET_LIVE = ('c44263f7f6'       # shrx r14d,r14d,ebx
              '41d1e9'           # shr r9d,1
              '41d1ee'           # shr r14d,1
              '4183c107'         # add r9d,7
              '4183c607'         # add r14d,7
              '44894c2460')      # mov [rsp+0x60],r9d
ACCUMULATE = READERS[3]                # 0633AF55 mov rax,[0B3F4EB8]: the accumulate cut
CLASSIFIER = READERS[4]                # 0633BFE2 mov rax,[0B3F4EB8]: the classifier cut
assert (ACCUMULATE[0], CLASSIFIER[0]) == (sym("Row180Weathering2AnchorsAnchor4"), sym("Row180Weathering2AnchorsAnchor5"))
ACCUMULATE_JOIN = sym("Row180Weathering3AccumulateJoin")           # first byte after `call 00920B80` at 0633B0F3
CLASSIFIER_JOIN = sym("Row180Weathering3ClassifierJoin")           # first byte after `call 00920B80` at 0633C15A
ACCUMULATE_CTX = '4889da'              # mov rdx,rbx (ctx: the window stores [rbx+12198])
CLASSIFIER_CTX = '4c89f2'              # mov rdx,r14 (ctx: the window stores [r14+12198])
GENERATOR = READERS[6]                 # 0633C8E8 mov rax,[0B3F4EB8]: the generator cut, not a reader
assert GENERATOR[0] == sym("Row180Weathering2AnchorsAnchor7")
GENERATOR_JOIN = sym("Row180Weathering3GeneratorJoin")            # first byte after `call 00920B80` at 0633CA6A
GENERATOR_CTX = '4c89f2'               # mov rdx,r14 (ctx, set at 0633C728 before the window)
EXTENT = (sym("Row180Weathering3ExtentAnchor9"), '418d44241f')    # lea eax,[r12+0x1F] in the tile-resource factory 041EA650
WINDOWS = (DECLARE, SECOND, BUFFER, RECIPE, *SEM_WINDOWS, UPDATE, RETIRE, *READERS, EXTENT)
ANCHORS = (
    *V1_ANCHORS,
    (sym("Row180Weathering2AnchorsAnchor9"), '488d0deb750b05'),   # bank 0B3F4FA0 reader behind 0633D99A (covered by it)
    # generator window: the skipped call and the join (r54_p9_cut_liveness.py)
    (sym("Row180Weathering3AnchorsAnchor21"), '4c8bb0d8ffffff'),   # r14 = ctx (tls) before the window
    (sym("DispatchWeatheringBinAndArgsGeneration"), 'e811415efa'),       # call 00920B80 (the stock dispatch the cut replaces)
    (sym("Row180Weathering3GeneratorJoin"), '4d8bbe18210100'),   # join: mov r15,[r14+12118]
    # reset window: the live-value computation the thunk reproduces and its join (r55-n3)
    (sym("Row180Weathering3AnchorsAnchor24"), 'e8885a5efa'),       # call 00920B80 (accumulate dispatch the cut replaces)
    (sym("Row180Weathering3AccumulateJoin"), '4c8bb318210100'),   # accumulate join: mov r14,[rbx+12118]
    (sym("Row180Weathering3AnchorsAnchor26"), 'e8214a5efa'),       # call 00920B80 (classifier dispatch the cut replaces)
    (sym("Row180Weathering3ClassifierJoin"), '4d8ba618210100'),   # classifier join: mov r12,[r14+12118]
    (sym("Row180Weathering3AnchorsAnchor28"), 'c46263f7c8'),       # shrx r9d,eax,ebx (runs before the window)
    (sym("Row180Weathering3AnchorsAnchor29"), 'c44263f7f6'),       # shrx r14d,r14d,ebx
    (sym("Row180Weathering3AnchorsAnchor30"), '41d1e941d1ee'),     # shr r9d,1 ; shr r14d,1
    (sym("Row180Weathering3AnchorsAnchor31"), '4183c107'),         # add r9d,7
    (sym("Row180Weathering3AnchorsAnchor32"), '4183c607'),         # add r14d,7
    (sym("Row180Weathering3AnchorsAnchor33"), '44894c2460'),       # mov [rsp+0x60],r9d
    (sym("DispatchWeatheringTileAndArgsReset"), 'e8a22c7cfd'),       # call 00920B80 (the stock dispatch the cut replaces)
    (sym("Row180Weathering3ResetJoin"), '498b9c2418210100'), # join: mov rbx,[r12+12118]
    (sym("Row180Weathering3AnchorsAnchor36"), 'c16c246003'),       # shr dword [rsp+0x60],3 (reader of the reproduced value)
    # factory: R14D = w + 31 after cmovns, R12D = h at the window (extent capture)
    (sym("Row180Weathering3AnchorsAnchor37"), '418d461f'),         # lea eax,[r14+1F]
    (sym("Row180Weathering3AnchorsAnchor38"), '4183c63e'),         # add r14d,3E
    (sym("Row180Weathering3AnchorsAnchor39"), '85c0'),             # test eax,eax
    (sym("Row180Weathering3AnchorsAnchor40"), '440f49f0'),         # cmovns r14d,eax
    # 041EAFB2 `mov rcx,fs:[0]` is rewritten by the PE conversion (jmp + 4 nops that resume at
    # 041EAFBB), so the extent window starts exactly at that resume point and is not anchored here.
    (sym("Row180Weathering3AnchorsAnchor41"), '41c1fe0541c1fc05'),    # sar r14d,5 ; sar r12d,5 (tile counts)
)
# 026A900's own entry is owned by startup_reader_draws (COPY), so it is not an anchor here:
# the UPDATE cut sits at its call site and replays the stock call into that entry cut.


def validate(read):
    for va, hex_bytes in (*WINDOWS, *ANCHORS):
        expected = bytes.fromhex(hex_bytes)
        if read(_pe(va), len(expected)) != expected:
            raise ValueError(f'Weathering3 original bytes differ at ELF {va:08X}')
    lo, hi, digest = _BODY
    if hashlib.sha256(read(_pe(lo), hi - lo)).hexdigest() != digest:
        raise ValueError(f'Weathering3 body mismatch at ELF {lo:08X}')


def build(scene_code_rva, iats, scene_len=0):
    """Return (fragment, patches) for a code section that will start at
    ``scene_code_rva + scene_len``. Pure: used by the installer and the fixture."""
    fragment, patches = bytearray(), []

    def begin(spec, saved=True):
        va, raw = spec
        base = scene_code_rva + scene_len + len(fragment)
        patches.append((_pe(va), raw, base, b'\xe9'))
        t = _Thunk(base, _pe(va), raw, iats)
        if not saved:
            t.code.clear()
        return t

    def stock_call(t, site):
        s = _StockCall(t.base + len(t.code))
        s.stock_call(site, t.original)
        t.emit(s.code)

    # 0252F389: v1 declaration + retained CPU effect published like the stock store.
    t = begin(DECLARE)
    t.emit('4889f24889fe488b4d08')           # RDX=flags, RSI=name, RCX=parent return
    t.image()
    t.call('prepare')
    t.emit('488943704885c0')                 # lane-local [rbx+70] = snapshot (0 on refusal)
    t.rel('0f84', 'stock')
    t.image()
    t.call('effect')                         # RAX = owned CPU effect object
    t.emit('4885c0')
    t.rel('0f84', 'reject')
    t.keep_result()
    t.restore()
    t.rel('488905', _pe(sym("Row180Weathering3BuildGlobal44")))         # the stock store at 0252F38E
    t.emit('488b43708a10')                   # selector 0 in DL
    t.rel('8815', _pe(sym("Row180Weathering3BuildGlobal45")))
    t.emit('8a5001')                         # selector 1; stock 0252F3E3 stores DL
    t.resume(sym("Row180Weathering3BuildSite42"))
    t.at('stock')
    t.restore()
    stock_call(t, DECLARE[0])
    fragment.extend(t.finish())

    # 0252F83C: second selector pair (v1).
    t = begin(SECOND, saved=False)
    t.emit('9c48837b7000')
    t.rel('0f84', 'stock')
    t.emit('9d')
    t.rel('668905', _pe(sym("Row180Weathering3BuildGlobal46")))
    t.emit('4189c6488b43708a5002')
    t.rel('8815', _pe(sym("Row180Weathering3BuildGlobal47")))
    t.emit('8a5003')
    t.resume(sym("Row180Weathering3BuildSite43"))
    t.at('stock')
    t.emit('9d')
    t.replay(3, 7)
    fragment.extend(t.finish())

    # 0252F803: seeded vertex buffer.
    t = begin(BUFFER)
    t.emit('488b73704885f6')                 # RSI = lane snapshot
    t.rel('0f84', 'stock')
    t.emit('488b9424000200004889e9')         # RDX = frozen spill, RCX = RBP
    t.image()
    t.call('seed')
    t.emit('83f801')
    t.rel('0f84', 'native')
    t.emit('83f803')
    t.rel('0f84', 'false')                   # allocation failure: the stock call returns false
    t.rel('e9', 'reject')
    t.at('false')
    t.emit('31c0')
    t.keep_result(low_byte=True)
    t.restore()
    t.resume()
    t.at('native')
    t.emit('b001')
    t.keep_result(low_byte=True)
    t.restore()
    t.resume()
    t.at('stock')
    t.restore()
    stock_call(t, BUFFER[0])
    fragment.extend(t.finish())

    # 0252F993: gate on the first iteration only (r14=0x40 set at 0252F96C), then the stock loop.
    t = begin(RECIPE)
    # Keep the r16 thunk footprint: both branches to the nearby stock tail
    # use rel8, and balanced pushes/pops marshal the two arguments in 4 bytes.
    t.emit('488b73704885f6')
    no_snapshot = len(t.code)
    t.emit('7400')                           # je stock
    t.emit('4983fe40')                       # cmp r14,0x40: 0252F993 is the loop head (64 iterations)
    later_iteration = len(t.code)
    t.emit('7500')                           # jne stock: only iteration 0 runs the gate
    t.emit('5355595a')                       # push rbx; push rbp; pop rcx; pop rdx
    t.image()
    t.call('gate')
    t.emit('83f801')
    t.rel('0f85', 'reject')
    t.at('stock')
    for branch in (no_snapshot, later_iteration):
        displacement = t.labels['stock'] - t.base - (branch + 2)
        assert 0 <= displacement <= 0x7f
        t.code[branch + 1] = displacement
    t.restore()
    t.replay(3, 7)
    fragment.extend(t.finish())

    # Last semantic lookup drops the snapshot (v1).
    def drop(t):
        t.emit('488b7b7048c7437000000000')
        t.call('drop')

    for index, spec in enumerate(SEM_WINDOWS):
        last = index == len(SEM_WINDOWS) - 1
        t = begin(spec, saved=last)
        if not last:
            t.emit('9c50')
        t.emit('488b43704885c0')
        t.rel('0f84', 'stock')
        t.emit(b'\x0f\xb7\x40' + bytes([4 + 2 * index]))
        if last:
            t.keep_result()
            drop(t)
            t.restore()
        else:
            t.emit('488d6424089d')
        t.resume()
        t.at('stock')
        if last:
            t.restore()
        else:
            t.emit('589d')
        stock_call(t, spec[0])
        fragment.extend(t.finish())

    # 03160A1F: update of the native shell, otherwise stock 026A900.
    t = begin(UPDATE)
    t.image()                                # RSI/RDX are the stock descriptors
    t.call('update')
    t.emit('85c0')
    t.rel('0f84', 'stock')
    t.emit('83f801')
    t.rel('0f85', 'reject')
    t.restore()
    t.resume()
    t.at('stock')
    t.restore()
    stock_call(t, UPDATE[0])
    fragment.extend(t.finish())

    # 0633A1FE: retire the native owner, then the stock destructor (null +0x18 safe).
    t = begin(RETIRE)
    t.emit('4889fe')                         # RSI = shell
    t.image()
    t.call('retire')
    t.restore()
    stock_call(t, RETIRE[0])
    fragment.extend(t.finish())

    # Four direct readers of the effect cell (0315DCFC reset, 0633AF55 accumulate, 0633BFE2 classifier and
    # 0633C8E8 generator are cuts).
    for spec in READERS:
        if spec in (GENERATOR, RESET, ACCUMULATE, CLASSIFIER):
            continue
        t = begin(spec)
        t.rel('488d35', _pe(spec[0]))        # RSI = address of this site
        t.image()
        t.call('reader')
        t.emit('83f802')
        t.rel('0f84', 'reject')
        t.restore()
        t.replay(3, 7)
        fragment.extend(t.finish())

    # 0315DCFC: reset cut. 0 stock (foreign effect), 1 native -> join with the live values, else stop.
    t = begin(RESET)
    t.rel('488d35', _pe(RESET[0]))           # RSI = address of this site
    t.emit(RESET_CTX)                        # RDX = ctx (guest R12)
    t.image()
    t.call('reset')
    t.emit('83f802')
    t.rel('0f84', 'reject')
    t.emit('83f801')
    t.rel('0f84', 'native')
    t.restore()
    t.replay(3, 7)
    t.at('native')
    t.restore()
    t.emit(RESET_LIVE)
    t.resume(RESET_JOIN)
    fragment.extend(t.finish())

    # 0633AF55 / 0633BFE2: accumulate and classifier cuts, same protocol as the generator.
    for spec, ctx_reg, join, name in ((ACCUMULATE, ACCUMULATE_CTX, ACCUMULATE_JOIN, 'accumulate'),
                                      (CLASSIFIER, CLASSIFIER_CTX, CLASSIFIER_JOIN, 'classifier')):
        t = begin(spec)
        t.rel('488d35', _pe(spec[0]))        # RSI = address of this site
        t.emit(ctx_reg)                      # RDX = ctx
        t.image()
        t.call(name)
        t.emit('83f802')
        t.rel('0f84', 'reject')
        t.emit('83f801')
        t.rel('0f84', 'native')
        t.restore()
        t.replay(3, 7)
        t.at('native')
        t.restore()
        t.resume(join)
        fragment.extend(t.finish())

    # 0633C8E8: generator cut. 0 stock (foreign effect), 1 native -> join, else focused stop.
    t = begin(GENERATOR)
    t.rel('488d35', _pe(GENERATOR[0]))       # RSI = address of this site
    t.emit(GENERATOR_CTX)                    # RDX = ctx (guest R14)
    t.image()
    t.call('generator')
    t.emit('83f802')
    t.rel('0f84', 'reject')
    t.emit('83f801')
    t.rel('0f84', 'native')
    t.restore()
    t.replay(3, 7)
    t.at('native')
    t.restore()
    t.resume(GENERATOR_JOIN)
    fragment.extend(t.finish())

    # 041EAFBB: publish the pixel extent, then replay the factory's own `lea eax,[r12+1F]`.
    t = begin(EXTENT)
    t.emit('4489f6')                         # mov esi,r14d  (w + 31)
    t.emit('4489e2')                         # mov edx,r12d  (h)
    t.image()
    t.call('extent')
    t.restore()
    t.replay()
    fragment.extend(t.finish())
    return fragment, patches


def install_row180_weathering3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Use in place of (never in addition to) install_row180_weathering/2."""
    validate(read_bytes)
    iats = dict(zip(_KEYS, map(export_iat_rva, EXPORTS), strict=True))
    fragment, patches = build(scene_code_rva, iats, len(scene_code))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
