"""Row-180 C08 builder readers after the first format-0x57 texture (ELF VAs).

Evidence: target/handoff-row180-c08-readers.md, re-derived by test_ps5_row180_c08_readers.py.

* Check-only windows: the call sites of the 0x57 pair, its views and the lane colour-target chain, the ten
  stock reader chains of the cells 0B3F4600/4608/4610/4618 (null-guarded pointer copies or id-guarded
  bookkeeping, nothing to hook) and the tail `call 025D3360` at 063294F8. A later installer that starts
  patching one of them fails the attach instead of silently invalidating the disposition.
* Two owner-qualified guards on the unguarded shell dereferences of the C08 dynamic triple (`0B3F4630`) that G5
  admits with the three C08 rows of `g5-c08-triple.patch`. The native triple leaves `[shell+0]` and `[shell+58h+i*8]`
  null (stock stores the null RAX of an admitted cut), and the engine then reads through them without a test:
    - `0325DF1F` in 3256CB0: `mov rax,[r14]; movzx ecx,[rax+0Ch]`  -> AV at 0325DF22
    - `063324DF` in 632F110: `mov rax,[rsi+rdx*8+58h]; mov rdx,[rax+8]` -> AV at 063324E4
  The guard re-executes the original instruction and jumps back when the loaded pointer is non-null; a null
  takes a focused `ud2` (the first unimplemented native operation: dynamic update / binding of the triple).
  No export, no IAT entry; the thunks are position-independent x64 and need no register save.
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

EXPORTS = ()

# (ELF VA, stock bytes). Whole windows; rip-relative displacements are part of the bytes.
CALLS = {
    sym("Row180C06c09CallsSite50"): "e84fe589fb",  # 01BC6540 fmt 0x57 #1 (return 06327FF1)
    sym("Row180C08ReadersCallsSite2"): "e81f178afb",  # 01BC9780 view of it -> cell 0B3F4610
    sym("Row180C06c09CallsSite51"): "e87ae489fb",  # 01BC6540 fmt 0x57 #2 (return 063280C6)
    sym("Row180C08ReadersCallsSite4"): "e84a168afb",  # 01BC9780 view of it -> cell 0B3F4618
    sym("Row180C06c09CallsSite52"): "e830e389fb",  # 01BC6540 lane roots, keys 6F004B/6F006F/670067 (transient arm)
    sym("Row180C08ReadersCallsSite6"): "e8bafa89fb",  # 01BC7E10 key-0 colour backing per lane
    sym("Row180C08ReadersCallsSite7"): "e82cee89fb",  # 01BC71C0 aux view
    sym("Row180C08ReadersCallsSite8"): "e85f138afb",  # 01BC9780 view of the aux view's backing
    sym("Row180C08ReadersCallsSite9"): "e8f31f8afb",  # 01BCA490 sampled view
    sym("Row180C08PostAnchorsAnchor12"): "e8b1bfcefd",  # 040152E0 (0x20000 x 4 structured root + view 014CCAA0)
}
DESC_0X57 = {
    sym("Row180C08ReadersDesc0x57Site11"): "c741060157ff00",  # desc dword @+6: kind 1, fmt 0x57, tile ff
}
# Stock readers of the 0x57 cells: `lea base; mov ..,[base+idx*8]; mov ..,[..+8]; mov ..,[..+28h]`.
READERS = {
    sym("Row180C08ReadersReadersSite12"): "488d0d80b11c0b488b04c1488b4008488b4028",
    sym("Row180C08ReadersReadersSite13"): "488d0d39e1190b488b04c1488b4008488b4028",
    sym("Row180C08ReadersReadersSite14"): "488d0d9918ad0a488b04c1488b4008488b4028",
    sym("Row180C08ReadersReadersSite15"): "488d1d7c0cad0a488b0cc3488b4908488b4928",
    sym("Row180C08ReadersReadersSite16"): "488d15427c0e054189c641c1ee02488b0cca488b4908488b4928",
    sym("Row180C08ReadersReadersSite17"): "488d15c6660e054189c641c1ee02488b0cca488b4908488b4928",
    sym("Row180C08ReadersReadersSite18"): "4c8d3d14520c05498b04c7488b4008488b4028",
    sym("Row180C08ReadersReadersSite19"): "488d15060c0c054189c641c1ee02488b0cca488b4908488b4928",
    sym("Row180C08ReadersReadersSite20"): "488d15ae0a0c054189c641c1ee02488b0cca488b4908488b4928",
    sym("Row180C08ReadersReadersSite21"): "4c8d35ea28d507498b04c64885c07448",
}
# The tail triple: stock call, and the three inner `call 025D58D0` cuts (stock call or G5's 5-byte JMP).
TRIPLE_CALL = (sym("Row180C08ReadersTripleCallAnchor22"), "e8639e2afc")
TRIPLE_CUTS = {
    sym("Row189ResourcesRoot"): "e8a5240000",
    sym("Row189ResourcesRoot2"): "e873240000",
    sym("Row189ResourcesRoot3"): "e848240000",
}
# Guards: (site, window, resume = site + len(window)).
GUARDS = (
    (sym("Row180C08ReadersGuardsAnchor26"), "498b060fb7480c", "498b06", "0fb7480c"),
    (sym("Row180C08ReadersGuardsAnchor27"), "488b44d658488b5008", "488b44d658", "488b5008"),
)


def _rel32(origin, end, target):
    return struct.pack("<i", target - end)


def build_guard(base, site, window, first, second):
    """`first` (loads RAX), test, jz trap, `second` (dereferences RAX), jmp resume, trap: ud2."""
    code = bytearray()
    code += bytes.fromhex(first)
    code += bytes.fromhex("4885c0")  # test rax, rax
    code += b"\x0f\x84"  # jz trap (patched below)
    jz_at = len(code)
    code += b"\0\0\0\0"
    code += bytes.fromhex(second)
    resume = _pe(site) + len(bytes.fromhex(window))
    code += b"\xe9" + _rel32(None, base + len(code) + 5, resume)
    trap = len(code)
    code += bytes.fromhex("0f0b")  # focused UD2: native triple has no object here
    code[jz_at:jz_at + 4] = struct.pack("<i", trap - (jz_at + 4))
    return bytes(code)


def _check(read_instructions, elf, raw, what):
    expected = bytes.fromhex(raw)
    if read_instructions(_pe(elf), len(expected)) != expected:
        raise ValueError(f"Unexpected C08 {what} bytes at ELF {elf:#010x}")


def install_row180_c08_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for table, what in ((CALLS, "call site"), (DESC_0X57, "description"), (READERS, "reader window")):
        for elf, raw in table.items():
            _check(read_instructions, elf, raw, what)
    _check(read_instructions, *TRIPLE_CALL, "triple call")
    for elf, raw in TRIPLE_CUTS.items():
        got = read_instructions(_pe(elf), 5)
        # stock call, or the 5-byte JMP that the G5 / row 189 installers replaced it with
        if got != bytes.fromhex(raw) and got[:1] != b"\xe9":
            raise ValueError(f"Unexpected C08 triple cut bytes at ELF {elf:#010x}")
    for site, window, *_ in GUARDS:
        _check(read_instructions, site, window, "guard window")
    # Every check passed: now emit.
    code, patches = bytearray(), []
    for site, window, first, second in GUARDS:
        base = scene_code_rva + len(scene_code) + len(code)
        code.extend(build_guard(base, site, window, first, second))
        patches.append((_pe(site), window, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
