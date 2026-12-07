"""Row-180 billboard stream: preserve the stock seed producer and NULL slot."""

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

_SYMBOLS = {
    'seed': b'skylinevice_row180_tail_a_seed',
    'state': b'skylinevice_row180_tail_a_seed_state',
}
EXPORTS = tuple(_SYMBOLS.values())

CUTS = {
    sym("Row180TailACutsSite1"): 'e80015cafd',       # structured constructor
    sym("Row180TailACutsSite2"): '48833d016fed0900', # existing generation predicate
    sym("Row180C28recIncumbentsSite15"): '488b3d4f235507',   # native descriptor consumer frontier
    sym("Row180C28recIncumbentsSite16"): '488b3d8f09d606',   # retirement before stock release
}
WITNESSES = {
    sym("Row180TailAWitnessesSite5"): '0f85ce000000',     # existing-generation rejoin = 0382849B
    sym("Row180TailAWitnessesSite6"): '4883c4204889052d6eed09',
    sym("Row180TailAWitnessesSite7"): 'e84ce73100',       # 03828380 from billboard
    sym("Row180PhG2AnchorsAnchor129"): 'e8b4f102fd',       # billboard from row 180
    sym("DefaultReadersChecksAnchor9"): '8b0d39e0d7054885c90f8436030000', # nonempty count
    sym("Row180TailAWitnessesSite10"): '4885ff7410',
}


def emit_thunk(site, base, iats):
    original = CUTS[site]
    t = _Thunk(base, _pe(site), original, iats)
    t.image()
    if site == sym("Row180TailACutsSite1"):
        t.emit('488bb424000200004889ea')           # RSI=spill, RDX=guest RBP
        t.call('seed')
        t.emit('85c0')
        t.rel('0f84', 'stock')
        t.emit('83f801')
        t.rel('0f84', 'null')
        t.emit('83f803')
        t.rel('0f85', 'reject')
        t.at('null')
        t.emit('b800000000')
        t.keep_result()
        t.restore()
        t.resume()
        t.at('stock')
        t.restore()
        end = _pe(site) + 5
        callee = end + struct.unpack('<i', t.original[1:])[0]
        # Synthesize the exact CALL return address while preserving live-ins.
        t.emit('50')
        t.rel('488d05', end)
        t.emit('48870424')
        t.rel('e9', callee)
    else:
        t.emit('be01000000' if site == sym("Row180C28recIncumbentsSite16") else 'be00000000')
        t.call('state')
        t.emit('83f801')
        t.rel('0f87', 'reject')
        if site == sym("Row180C28recIncumbentsSite15"):
            t.rel('0f84', 'reject')
        if site == sym("Row180TailACutsSite2"):
            t.rel('0f85', 'stock')
            t.restore()
            t.resume(sym("Row180TailAEmitThunkSite14"))
            t.at('stock')
        t.restore()
        t.replay(3, len(t.original))
    return t.finish()


def install_row180_tail_a(scene_code, scene_code_rva, export_iat_rva,
                          app_retarget, read_instructions):
    for site, original in (CUTS | WITNESSES).items():
        expected = bytes.fromhex(original)
        if read_instructions(_pe(site), len(expected)) != expected:
            raise ValueError(f'Unexpected row-180 tail-A bytes at ELF {site:08X}')
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    for site, original in CUTS.items():
        base = scene_code_rva + len(scene_code)
        thunk = emit_thunk(site, base, iats)
        app_retarget(_pe(site), original, base, b'\xe9')
        scene_code.extend(thunk)
