"""Row 180 next-stops round 2: native semantic-id fallback at ``0299ADE0``.

One checked entry detour (ELF VA; PE RVA = VA + 0x10000):

* ``0299ADE0``  ``push rbx; shl esi,4; test edi,edi`` (first three whole
  instructions, 6 bytes). ``LookupClassedFxdbSemanticId(edi = hash, esi = class)``
  returns the registered ``u16`` id or ``0`` (stock table filled only by the stock
  effect build). The hook runs the stock probe first through a 6-byte replay
  trampoline (the original window plus ``jmp 0299ADE6``); only a ``0`` result
  reaches ``skylinevice_row180_next2_semantic(image, hash, class, guest return)``
  in :mod:`startup_row180_next2`. A non-zero Rust answer replaces the miss;
  anything else keeps the stock ``0``.

The thunk is a plain SysV function wrapper, not a spill-everything frame: the
primitive is a leaf that already clobbers every caller-saved register, so the
hook preserves RBX/RBP/R12-R15 (callee-saved) and keeps the 16-byte stack
alignment the Rust side needs. Stock hits cost one extra call and a test.

Install after every installer that byte-checks the prologue of ``0299ADE0``
(none today: the round-4 PE leaves the window untouched; call-site arms such
as ``row180_weathering`` and ``row180_late_effects`` patch callers, never the
entry, and keep precedence).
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
import struct

from installers.sched.attach_ps5_row188_189 import _pe

EXPORTS = (b"skylinevice_row180_next2_semantic",)

ENTRY = (sym("LookupClassedFxdbSemanticId"), "53c1e60485ff")  # push rbx; shl esi,4; test edi,edi
RESUME = sym("Row180Next2Resume")                   # je 0299AEA5 follows the replayed TEST

# Byte-checked context (whole instructions; position independent in ELF and PE).
ANCHORS = (
    (sym("Row180Next2Resume"), "0f84b9000000" "488d0505bda00b" "8b0c06" "85c9" "0f84a7000000"),
    (sym("Row180Next2AnchorsAnchor4"), "4585c975d531c085ff74f3"),   # cold tails: miss -> xor eax,eax
    (sym("Row180Next2AnchorsAnchor5"), "0f8543ffffff31c0e941ffffff"),
)


def _code(base, iat):
    """Entry thunk and replay trampoline. ``base`` is the PE RVA of its first byte."""
    code = bytearray()
    fixups = []

    def emit(raw):
        code.extend(bytes.fromhex(raw) if isinstance(raw, str) else raw)

    def rel(opcode, target):
        emit(opcode)
        fixups.append((len(code), target))
        emit(b"\0\0\0\0")

    labels = {}
    emit("55" "4889e5")      # push rbp; mov rbp,rsp          (rsp now 16-aligned)
    emit("57" "56")          # push rdi (hash); push rsi (class)  (still aligned)
    rel("e8", "tramp")       # stock probe with the caller's registers
    emit("85c0")             # test eax,eax
    rel("0f85", "done")      # stock hit -> return it
    emit("488b4d08")         # mov rcx,[rbp+8]   guest return word
    emit("8b55f0")           # mov edx,[rbp-16]  class
    emit("8b75f8")           # mov esi,[rbp-8]   hash
    rel("488d3d", 0)         # lea rdi,[rip+image base]
    emit("c5f877")           # vzeroupper
    rel("ff15", iat)         # call [rip+native]
    emit("89c0")             # mov eax,eax  (zero-extend like the stock movzx)
    labels["done"] = base + len(code)
    emit("c9" "c3")          # leave; ret
    labels["tramp"] = base + len(code)
    emit(ENTRY[1])           # replay push rbx / shl esi,4 / test edi,edi
    rel("e9", _pe(RESUME))
    for offset, target in fixups:
        if isinstance(target, str):
            target = labels[target]
        struct.pack_into("<i", code, offset, target - base - offset - 4)
    return code


def install_row180_next2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Checked entry hook; the stock probe stays first for every caller."""
    for elf, stock in (ENTRY, *ANCHORS):
        raw = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected row 180 next2 bytes at ELF {elf:#010x}")
    elf, stock = ENTRY
    base = scene_code_rva + len(scene_code)
    code = _code(base, export_iat_rva(EXPORTS[0]))
    app_retarget(_pe(elf), stock, base, b"\xe9")
    scene_code.extend(code)
