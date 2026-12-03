"""Attach the five hair scope identities at the stock CPU-shell producer."""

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


import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {key: f"skylinevice_{symbol}".encode() for key, symbol in (
    ("prepare", "prepare_row180_named_scope"),
    ("graph", "prepare_row180_graph_scope"),
    ("project", "project_row180_named_scope"),
    ("retire", "retire_row180_named_scope"),
    ("mask", "row180_named_scope_mask"),
    ("generic", "prepare_row180_generic_scope"),
    ("generic_retire", "retire_row180_generic_scope"),
)}
EXPORTS = tuple(_SYMBOLS.values())

_CTOR = (0x02F38E5A, "488b15af62480b")
_CTORS = (
    # Argument sequence start, cell, hash, kind, policy, actual return PC.
    (0x02F38D04, 0x0BF00068, 0x825C49F7, 1, 2, 0x02F38D1F),
    (0x02F38D1F, 0x0BF00070, 0xB3EECA53, 2, 1, 0x02F38D3A),
    (0x02F38D3A, 0x0BF00078, 0xB5534D20, 2, 2, 0x02F38D55),
    (0x0647CEB7, 0x0BF00088, 0x082D9447, 1, 2, 0x0647CED2),
    (0x0647CED2, 0x0BF00090, 0xE6338380, 2, 1, 0x0647CEED),
)
_GRAPH = (
    # Compute-graph owners reaching the same constructor. Fields: constructor
    # return PC, hash, kind, policy, wrapper-return word at [rbp+0x28] (first
    # shell of a heap pair via the non-tail 02F38D98 call; else None), return
    # of the owning function found by the rbp chain (None for static cells),
    # frame hops from the constructor rbp to that owner's rbp, static cell.
    # First shells: ctor rbp -> wrapper rbp -> owner rbp (2 hops). Second
    # shells are the wrapper's tail JMP: ctor rbp is already the owner rbp's
    # saved value (1 hop). The wrapper itself is the 02F38D60 two-shell helper.
    (0x02F38D9D, 0x59994470, 1, 2, 0x03871607, 0x064D3DB1, 2, None),
    (0x03871607, 0x1EF94FC0, 2, 1, None, 0x064D3DB1, 1, None),
    (0x02F38D9D, 0x5019564C, 1, 2, 0x029972F8, 0x064D7F00, 2, None),
    (0x029972F8, 0x60257299, 2, 1, None, 0x064D7F00, 1, None),
    (0x02F36927, 0x56A22F7A, 1, 2, None, None, 0, 0x0BEFBC60),
    (0x064D7EEC, 0xF87E20C3, 2, 1, None, None, 0, 0x0BEFBC68),
)
_GRAPH_WRAPPER = 0x02F38D60
_CONSUMERS = (
    # These are recorder branch reads, not startup/menu availability tests.
    (0x001258B8, "488b3dc9a7dd0b", 3),  # ACb scope helper
    (0x00126196, "488b3dcb9edd0b", 0),  # ACb scope helper
    (0x00127400, "4c8b3d718cdd0b", 2),  # ACb release arm
    (0x00127475, "4c8b3df48bdd0b", 1),  # ACb release arm
    (0x030F2A4A, "4c8b3537d6e008", 3),  # wait
    (0x030F2B58, "4c8b3509d5e008", 0),  # wait
    (0x030F5DD7, "4c8b3db2a2e008", 4),  # release
    (0x030F611A, "4c8b35579fe008", 2),  # wait
    (0x030F61DA, "488b3d8f9ee008", 1),  # DCB scope helper
    (0x06456218, "488b3d719eaa05", 4),  # DCB scope helper
)
_NONEMPTY = (
    (0x001257A6, "48833d12452c0a00"),
    (0x0012615D, "803d1c9fdd0b01"), (0x030F29B6, "803d2309e10801"),
)
_RETIRE = (
    # Leave the original destructor CALL, clear stores and all CPU frees intact.
    (0x064DEDDA, "488b3d8712a205", 0, 0x064DEE26),
    (0x064DEE40, "488b3d2912a205", 1, 0x064DEE82),
    (0x064DEE9C, "488b3dd511a205", 2, 0x064DEEDE),
    (0x064DEEED, "488b3d9c11a20548c7057911a20500000000", 4, 0x064DEF3A),
    (0x064DEF54, "488b3d2d11a205", 3, 0x064DEF96),
)
_PROJECT = (0x000B4528, "8b705029d6c1ee05")
_SCANS = (
    (0x044A42FE, "4e8b0c0e4939c1", "4885f6"),  # RSI = stock backing
    (0x04F51372, "4e8b04024939c0", "4885d2"),  # RDX = stock backing
)
_RESET = (0x063E7368, "4c8935098db105")
# Entry of the shared stock shell destructor (lea rax,[A295D00]); every family
# reaches it after its inline freelist push.
_SHELL_DTOR = (0x03E11690, "488d0569464806")
_FULL = 0x02F38EEC  # stock registry-full INT 41 (index >= 0x80)


def _i32(value):
    return struct.pack("<i", value)


def _init(t):
    for index, (_, cell, _, _, _, ret) in enumerate(_CTORS):
        t.rel("488d05", _pe(ret))
        t.emit("48394508")  # rbp+8 is the exact original CALL's return PC.
        t.rel("0f85", f"next_{index}")
        t.rel("488d05", _pe(cell))
        t.emit("4939c6")  # R14 = captured original output cell.
        t.rel("0f85", "reject")
        t.rel("e9", "native")
        t.at(f"next_{index}")
    for index, (ret, _, _, _, parent, owner_ret, hops, cell) in enumerate(_GRAPH):
        t.rel("488d05", _pe(ret))
        t.emit("48394508")
        t.rel("0f85", f"gnext_{index}")
        if cell is not None:
            t.rel("488d05", _pe(cell))
            t.emit("4939c6")
            t.rel("0f85", "reject")
        else:
            if parent is not None:
                t.rel("488d05", _pe(parent))
                t.emit("48394528")  # wrapper's return into the owner function
                t.rel("0f85", f"gnext_{index}")
            t.emit("488b45004885c0")  # RAX = wrapper rbp (2 hops) or owner rbp
            t.rel("0f84", "reject")
            if hops == 2:
                t.emit("488b00")
            t.rel("488d15", _pe(owner_ret))
            t.emit("48395008")
            t.rel("0f85", f"gnext_{index}")
        t.rel("e9", "native_graph")
        t.at(f"gnext_{index}")
    # Every other caller of the constructor: native regime only (stock backing
    # null), observed key pairs only. 0 stock, 1 native, 2 trap, 3 registry full.
    t.emit("4c89f64889ca4489e14589f84189d9")
    t.image()
    t.call("generic")
    t.emit("83f801")
    t.rel("0f84", "generic_ok")
    t.emit("83f803")
    t.rel("0f84", "generic_full")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay(3, 7)  # Original freelist head load: stock for a live stock namespace.
    t.at("generic_ok")
    t.restore()
    t.resume(0x02F38EC5)
    t.at("generic_full")
    t.restore()
    t.resume(_FULL)  # Original registry-full INT 41.
    t.at("native_graph")
    t.emit("4c89f64889ca4489e14589f84189d9")
    t.image()
    t.call("graph")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(0x02F38EC5)
    t.at("native")
    # RDI=image, RSI=cell, RDX=shell, ECX=hash, R8D=kind, R9D=policy.
    t.emit("4c89f64889ca4489e14589f84189d9")
    t.image()
    t.call("prepare")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(0x02F38EC5)  # Original kind/policy stores, cell store and RET.


def _shell_retire(t):
    t.emit("4889fe")  # RSI = shell being destroyed
    t.image()
    t.call("generic_retire")
    t.emit("85c0")
    t.rel("0f85", "reject")  # Still leased by a recorder: never free it.
    t.restore()
    t.replay(3, 7)


def _project(t):
    t.emit("4889c6")  # original RAX = shell from stock linked list
    t.image()
    t.call("project")
    t.emit("85c0")
    t.rel("0f85", "reject")  # Native projected byte may not enter the stock bank.
    # Check the saved RDX (the stock base). Don't mutate RDX or original flags.
    t.emit("4c8b9c240002000049837b3000")
    t.rel("0f84", "reject")
    t.restore()
    t.replay()


def _scan(t, test):
    # This point is reached only for a selected index >= 0. The untouched
    # signed sentinel exit and bank rotation handle an actual empty phase.
    t.emit(test)
    t.rel("0f84", "reject")
    t.restore()
    t.replay()


def _guard(t, mask, disp_offset=3):
    t.test_mask("mask", mask)
    t.rel("0f85", "reject")
    t.restore()
    t.replay(disp_offset, len(t.original))


def _retire(t, ordinal, destructor_call):
    cell = _CTORS[ordinal][1]
    t.rel("488d35", _pe(cell))
    t.image()
    t.call("retire")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")
    t.restore()
    t.rel("488b3d", _pe(cell))
    if ordinal == 4:
        # The prior shell's cell is cleared in this window. A RIP-relative
        # instruction with an immediate ends four bytes after its displacement.
        t.rel("48c705", _pe(_CTORS[2][1]) - 4)
        t.emit("00000000")
    t.resume(destructor_call)
    t.at("stock")
    t.restore()
    t.rel("488b3d", _pe(cell))
    if ordinal == 4:
        t.rel("48c705", _pe(_CTORS[2][1]) - 4)
        t.emit("00000000")
    t.resume()


def install_row180_named_scopes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append byte-checked thunks; leave the separate SMH registry owner untouched."""
    specs = [(*_CTOR, _init), (*_PROJECT, _project), (*_RESET, lambda t: _guard(t, 0x1f)),
             (*_SHELL_DTOR, _shell_retire)]
    specs.extend((elf, raw, lambda t, i=i: _guard(t, 1 << i)) for elf, raw, i in _CONSUMERS)
    specs.extend((elf, raw, lambda t, offset=(3 if raw.startswith("48") else 2):
                  _guard(t, 0x1f, offset)) for elf, raw in _NONEMPTY)
    specs.extend((elf, raw, lambda t, test=test: _scan(t, test)) for elf, raw, test in _SCANS)
    specs.extend((elf, raw, lambda t, i=i, call=call: _retire(t, i, call))
                 for elf, raw, i, call in _RETIRE)

    def check(elf, raw):
        expected = bytes.fromhex(raw) if isinstance(raw, str) else raw
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 named scope bytes at ELF {elf:#x}")

    for elf, raw, _ in specs:
        check(elf, raw)
    for start, cell, name, kind, policy, ret in _CTORS:
        check(start, b"\x48\x8d\x3d" + _i32(cell - start - 7) + b"\xbe"
              + struct.pack("<I", name) + b"\xba" + _i32(kind) + b"\xb9" + _i32(policy)
              + b"\xe8" + _i32(0x02F38DC0 - ret))
    for _, _, _, call in _RETIRE:
        check(call, b"\xe8" + _i32(0x03E11690 - call - 5))
    ctor = 0x02F38DC0
    for site, op, target in (
        (0x02F38D98, 0xe8, ctor), (0x02F38DB0, 0xe9, ctor),  # 02F38D60 wrapper
        (0x02F36922, 0xe8, ctor), (0x02F3695B, 0xe9, ctor),  # 02F365B0 globals
        (0x03871602, 0xe8, _GRAPH_WRAPPER), (0x029972F3, 0xe8, _GRAPH_WRAPPER),
        (0x064D3DAC, 0xe8, 0x038701F0), (0x064D7EFB, 0xe8, 0x02997010),
        (0x064D7EE7, 0xe8, 0x02F365B0),
    ):
        check(site, bytes((op,)) + _i32(target - site - 5))
    for elf, raw in (
        (0x02F38D9D, "4c89f789de" + "ba02000000b901000000"),  # first/second wrapper shells
        (0x02F38D60, "554889e5415653488d"),
        (0x03871607, "488b3d3a8dc70a"),  # owner cell reads continue after both shells
    ):
        check(elf, raw)
    for elf, raw in (
        (0x02F38E57, "488911"),
        (_FULL, "cd41eb8e"),  # registry-full INT 41 (the stock failure path)
        (0x02F38EC5, "4488794888594949890e4883c4085b415c415d415e415f5dc3"),
        (0x02F38D55, "66c7052273fc0800005dc3"),  # both hair scalar bytes
        (0x030F299B, "48833d5d3c580b000f8457360000"),  # mask predicate
        (0x030F29A9, "f6054609e108010f844a360000"),
        (0x0628A6C2, "8b05ccbe3e084885c00f841f020000"),  # zero active instances
        (0x0628A8F0, "31db4531f64c893504bd3e0848891d05bd3e08"),  # original mask stores
        (0x000B4511, "488b47284885c0742c"),  # empty linked list
        (0x000B4530, "408831"),  # stock bank append not available to native
        (0x044A42ED, "4c0fbe043a4d85c07829"),
        (0x04F5135D, "480fbe3c314885ff0f8891000000"),
    ):
        check(elf, raw)

    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    base, fragment, patches = scene_code_rva + len(scene_code), bytearray(), []
    for elf, raw, emit in specs:
        addr = base + len(fragment)
        t = _Thunk(addr, _pe(elf), raw, iats)
        emit(t)
        fragment.extend(t.finish())
        patches.append((_pe(elf), raw, addr, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
