"""Checked retail engine heap-slab owner cut (ELF ``0847EC30``).

NOT wired into ``attach_ps5_arena.py`` yet; see ``target/handoff-r21-p11.md``
for the integration lines. One detour, one export:

``0847EC62..0847ECCB`` is the stock reserve + allocate + map triple of the
engine heap slab allocator (``mov rax,[0AAF1C00]`` through the
``jnz 0847ECFF`` after ``sceKernelMapDirectMemory``). The thunk calls
``skylinevice_engine_heap_slab(bytes=RBX, kind=R14D, bump=&[0AAF1C00],
out=&[rbp-0x28])``:

* 1: slab claimed natively; ``*out`` holds the base the stock code reads at
  ``0847ECCB``; restore and rejoin there (the stock epilogue advances the bump
  cell and checks the stack guard).
* 0: stock failure edge: ``INT 41``, ``xor eax,eax`` and rejoin ``0847ECD9``
  (result 0, bump cell untouched), exactly the stock ``0847ECFF`` path.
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOL = b"skylinevice_engine_heap_slab"
EXPORTS = (_SYMBOL,)

BUMP_CELL = sym("EngineHeapSlabBumpCell")
SLAB_TRIPLE = (
    sym("EngineHeapSlabReserveAllocateMapWindow"),
    "488b05972f6702488907e86f7dae0085c0757fe8867dae004c8d4dd0b900000100"
    "4889c64889da41b80b00000031ffe85a7dae0085c0756141c1e6044c8b45d0488d"
    "7dd841b9000001004889deb9100040004183e6204181f6f30000004489f2e8497dae0085c07534",
)
SUCCESS = sym("HeapSlabSuccess")   # mov rax,[rbp-28]; add rbx,rax; mov [0AAF1C00],rbx
FAILURE = sym("HeapSlabFailure")   # stock epilogue after INT 41 / xor eax,eax

ANCHORS = (
    (sym("EngineHeapSlabMapReserveAllocateMap"), "554889e54157415653"),                  # prologue
    (sym("HeapSlabAnchorsAnchor6"), "4889fb4189f6488d7dd8"),                # RBX=bytes R14D=kind RDI=&[rbp-28]
    (SUCCESS, "488b45d84801c348891d272f6702"),           # reads mapped base, bumps cell
    (FAILURE, "498b0f483b4de0750b"),                     # stack guard check
    (sym("HeapSlabAnchorsAnchor7"), "cd4131c0ebd4"),                        # stock failure edge
)


def install_heap_slab(scene_code, scene_code_rva, export_iat_rva,
                      app_retarget, read_instructions):
    """Append the checked slab thunk after verifying every window."""
    for site, stock in (*ANCHORS, SLAB_TRIPLE):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected heap slab bytes at ELF {site:#010x}")
    iats = {"slab": export_iat_rva(_SYMBOL)}
    entry = scene_code_rva + len(scene_code)
    site, stock = SLAB_TRIPLE
    t = _Thunk(entry, _pe(site), stock, iats)
    t.emit("4889df")                 # RDI = bytes (RBX)
    t.emit("4489f6")                 # ESI = kind (R14D)
    t.rel("488d15", _pe(BUMP_CELL))  # RDX = &bump cell
    t.emit("488d4dd8")               # RCX = &[rbp-28] (RBP survives the thunk save)
    t.call("slab")
    t.emit("83f801")
    t.rel("0f85", "failed")
    t.restore()
    t.resume(SUCCESS)
    t.at("failed")
    t.restore()
    t.emit("cd4131c0")
    t.rel("e9", _pe(FAILURE))
    fragment = t.finish()
    app_retarget(_pe(site), stock, entry, b"\xe9")
    scene_code.extend(fragment)
