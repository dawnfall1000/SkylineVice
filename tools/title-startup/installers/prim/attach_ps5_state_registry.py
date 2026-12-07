"""Native sampler and draw-state registry (primitive PR2): ELF 0135D4B0,
02F34470, 02F35760 (state interners) and 0394D3F0 (sampler packer).

Four byte-checked entry cuts, one per primitive:

* ``0135D4B0`` InternColorTargetWriteState   (rdi = 68-byte engine key)
* ``02F34470`` InternDepthStencilState       (rdi = 24-byte engine key)
* ``02F35760`` InternRasterState             (rdi = 16-byte engine key)
* ``0394D3F0`` PackSamplerDescriptorForSlot  (rdi = 36-byte key, esi = slot)

Entry thunks mirror engine keys. Three miss cuts suppress console encoding only
for a claimed draw-state owner; stock retains IDs, growth, refs, and key copies.
Three flush guards stop only on live, claimed records, before their retired
payloads are read. The sampler cut is claimed (the packer
only writes the retired console table ``[0E3BECD0]``) when that cell is null
and its owner explicitly armed PR2; it is observed otherwise. A damaged window, anchor, title table or stock body
(the four TLS shim windows already present in the baseline PE are tolerated
and masked) is rejected before any retarget.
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

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "intern": b"skylinevice_state_registry_intern",
    "record": b"skylinevice_state_registry_record",
    "pack": b"skylinevice_state_registry_pack_sampler",
    "sampler_is_native": b"skylinevice_state_registry_sampler_is_native",
    "state_is_native": b"skylinevice_state_registry_state_is_native",
}
EXPORTS = tuple(_SYMBOLS.values())
SAMPLER_OBSERVER_EXPORTS = (b"skylinevice_state_registry_observe_sampler",)
SAMPLER_OWNER_EXPORTS = (b"skylinevice_state_registry_pack_sampler",)

KIND_COLOR, KIND_DEPTH, KIND_RASTER = 0, 1, 2

# (ELF VA, stock window). Every window is the first six bytes of its prologue
# (push rbp; mov rbp,rsp; push r15|r14): position independent, replayed verbatim.
_COLOR = (sym("InternColorTargetWriteState"), "554889e54157")
_DEPTH = (sym("InternDepthStencilState"), "554889e54157")
_RASTER = (sym("InternRasterState"), "554889e54157")
_SAMPLER = (sym("PackSamplerDescriptorForSlot"), "554889e54156")  # push rbp; mov rbp,rsp; push r14
ENTRY_WINDOWS = (_COLOR, _DEPTH, _RASTER, _SAMPLER)

# Stock bytes after each window that the resume point depends on.
_ANCHORS = (
    (sym("StateRegistryAnchorsAnchor5"), "4156"),  # push r14 (second half of the colour prologue)
    (sym("StateRegistryAnchorsAnchor6"), "4156"),
    (sym("StateRegistryAnchorsAnchor7"), "4156"),
    (sym("StateRegistryAnchorsAnchor8"), "53488b0d"),  # push rbx; mov rcx,[rip+SamplerDescriptorCpuTable]
)

# (lo, hi, sha256 prefix of the ELF bytes, TLS windows `mov rax, fs:0`)
_BODIES = (
    (sym("InternColorTargetWriteState"), sym("StateRegistryBodiesSite10"), "cc35ac6e447abaf8", (sym("StateRegistryBodiesSite49"), sym("StateRegistryBodiesSite50"), sym("StateRegistryBodiesSite51"), sym("StateRegistryBodiesSite52"))),
    (sym("InternDepthStencilState"), sym("StateRegistryBodiesSite12"), "932f43c023fc11f9", (sym("StateRegistryBodiesSite53"), sym("StateRegistryBodiesSite54"), sym("StateRegistryBodiesSite55"), sym("StateRegistryBodiesSite56"))),
    (sym("InternRasterState"), sym("StateRegistryBodiesSite14"), "caefdc6434740bce", (sym("StateRegistryBodiesSite57"), sym("StateRegistryBodiesSite58"), sym("StateRegistryBodiesSite59"), sym("StateRegistryBodiesSite60"))),
    (sym("PackSamplerDescriptorForSlot"), sym("StateRegistryBodiesSite16"), "32d1446788b8585b", ()),
)
_TLS_READ = bytes.fromhex("64488b042500000000")

# Title tables the decoders mirror (ELF VA, stock head bytes).
TABLES = (
    (sym("SamplerAddressAxisTableA"), "0000000000f0ff000100000000f0ff000200000000f0ff000600000000f0ff000300000000f0ff00"),  # axis A
    (sym("SamplerAddressAxisTableC"), "0000000000000000400000000000000080000000000000008001000000000000c000000000000000"),  # axis C
    (sym("SamplerAddressAxisTableB"), "00000000000000000800000000000000100000000000000030000000000000001800000000000000"),  # axis B
    (sym("StateRegistryTablesAnchor20"), "000000000000000001000000020000000400000000000000000000000d00000006000000fffffcffffffffff000000000000803f0000c842000000000000803f"),  # reduction index pool
    (sym("StateRegistryTablesAnchor21"), "000000000100000002000000030000000400000005000000060000000700000008000000090000000a00000000000000000000000d0000000e0000000f000000100000001100000012000000"),
    (sym("StateRegistryTablesAnchor22"), "00000000000100000002000000030000000400000005000000060000000700000008000000090000000a00000000000000000000000d0000000e0000000f0000001000000011000000120000"),
    (sym("StateRegistryTablesAnchor23"), "0000000000000100000002000000030000000400000005000000060000000700000008000000090000000a00000000000000000000000d0000000e0000000f00000010000000110000001200"),
    (sym("StateRegistryTablesAnchor24"), "000000000000000100000002000000030000000400000005000000060000000700000008000000090000000a00000000000000000000000d0000000e0000000f000000100000001100000012"),
    (sym("StateRegistryTablesAnchor25"), "0100000002000000030000000400000005000000060000000700000008000000090000000a00000000000000000000000d0000000e000000"),
    (sym("StateRegistryTablesAnchor26"), "000100000002000000030000000400000005000000060000000700000008000000090000000a00000000000000000000000d0000000e0000"),
    (sym("StateRegistryTablesAnchor27"), "00000100000002000000030000000400000005000000060000000700000008000000090000000a00000000000000000000000d0000000e00"),
    (sym("StateRegistryTablesAnchor28"), "0000000020000000800000004000000060000000"),  # blend op map (colour)
    (sym("StateRegistryTablesAnchor29"), "0000000000002000000080000000400000006000"),  # blend op map (alpha)
    (sym("StencilFrontFailOpcodeMap"), "0000000001000000030000000500000006000000070000000800000009000000"),  # stencil op maps
    (sym("StencilFrontPassOpcodeMap"), "0000000010000000300000005000000060000000700000008000000090000000"),
    (sym("StencilFrontDepthFailOpcodeMap"), "0000000000010000000300000005000000060000000700000008000000090000"),
    (sym("StencilBackFailOpcodeMap"), "0000000000100000003000000050000000600000007000000080000000900000"),
    (sym("StencilBackPassOpcodeMap"), "0000000000000100000003000000050000000600000007000000080000000900"),
    (sym("StencilBackDepthFailOpcodeMap"), "0000000000001000000030000000500000006000000070000000800000009000"),
    (sym("StateRegistryTablesAnchor36"), "00008041"),  # 16.0: LOD bias and slope scale
)


def _args_intern(kind):
    def build(t):
        t.emit("4889fe")  # mov rsi,rdi  (key)
        t.emit(bytes((0xBA,)) + kind.to_bytes(4, "little"))  # mov edx,kind
        t.image()  # lea rdi,[image]
        t.call("intern")
        t.emit("83f802")  # cmp eax,2
        t.rel("0f84", "reject")  # STOP -> focused UD2
        t.restore()
        t.replay()  # stock prologue (always)

    return build


def _pack(t):
    t.emit("4889f2")  # mov rdx,rsi  (slot)
    t.emit("4889fe")  # mov rsi,rdi  (key)
    t.image()  # lea rdi,[image]
    t.call("pack")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("83f802")
    t.rel("0f84", "reject")
    t.restore()
    t.replay()  # status 0: stock packer writes the live table
    t.at("native")
    t.restore()
    t.emit("c3")  # ret: entry state, [rsp] is the caller's return address


# Miss paths after allocation and vtable store; title publishes the original
# hash, pointer, copied key, refcount, and ID after the selected continuation.
_RECORDS = (
    (sym("StateRegistryRecordsAnchor37"), "c6405800488d7810", KIND_COLOR, sym("StateRegistryRecordResumesAnchor43"), "4889de", "448b4598", "4889c2448b685c", None),
    (sym("StateRegistryRecordsAnchor39"), "488b0d9213ca07", KIND_DEPTH, sym("StateRegistryRecordResumesAnchor44"), "4889de", "4589f0", "", 3),
    (sym("StateRegistryRecordsAnchor41"), "4c89e9488b154601ca07", KIND_RASTER, sym("StateRegistryRecordResumesAnchor45"), "4c89ee", "448b45d0", "4d89fe4c8b7dd0", 6),
)
_RECORD_RESUMES = ((sym("StateRegistryRecordResumesAnchor43"), "488b4d98488b7590"), (sym("StateRegistryRecordResumesAnchor44"), "4b8944f410"), (sym("StateRegistryRecordResumesAnchor45"), "4b8944fe10"))

# First console-payload reads of each family in FlushRetailPendingDrawState.
# 0012A643 only reads colour +5c (retained) so it still runs unaltered.
_FLUSH = (
    (sym("StateRegistryFlushAnchor46"), "488d0d7caa250e", KIND_RASTER, "89c2"),  # eax: raster ID
    (sym("StateRegistryFlushAnchor47"), "488d3535b2250e", KIND_DEPTH, ""),        # edx: selected depth ID
    (sym("ResolveRetailRectangleColorBlendRecipe"), "488d05a3d7250e", KIND_COLOR, "89ca"),   # ecx: colour ID
)


def _flush(t, kind, ident):
    t.emit(ident)
    t.emit(b"\xbe" + kind.to_bytes(4, "little"))
    t.image()
    t.call("state_is_native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay(disp_offset=3, rip_end=7)


def _record(t, kind, resume, key, ident, setup, rip):
    t.emit(key)  # rsi = engine key
    t.emit("4889c2b9" + kind.to_bytes(4, "little").hex())  # rdx = record, ecx = kind
    t.emit(ident)  # r8d = stock id
    t.image()
    t.call("record")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("83f802")
    t.rel("0f84", "reject")
    t.restore()
    t.replay(disp_offset=rip, rip_end=len(t.original))
    t.at("native")
    t.restore()
    t.emit(setup)
    t.resume(resume)


def install_sampler_observer(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Publish the CPU key; never take the native-return arm or claim the legacy bank."""
    elf, raw = _SAMPLER
    lo, hi, digest, _ = _BODIES[-1]
    if hashlib.sha256(read_bytes(_pe(lo), hi - lo)).hexdigest()[:16] != digest:
        raise ValueError(f"Unexpected sampler packer body at ELF {lo:#x}")
    # SamplerSpec reads the low-level reduction table while interpreting the key.
    table, expected = TABLES[3]
    expected = bytes.fromhex(expected)
    if read_bytes(_pe(table), len(expected)) != expected:
        raise ValueError(f"Unexpected sampler reduction table at ELF {table:#x}")
    addr = scene_code_rva + len(scene_code)
    t = _Thunk(addr, _pe(elf), raw, {"observe": export_iat_rva(SAMPLER_OBSERVER_EXPORTS[0])})
    t.emit("4889f24889fe")  # rdx = slot, rsi = engine key
    t.image()
    t.call("observe")
    t.restore()
    t.replay()
    thunk = t.finish()
    app_retarget(_pe(elf), raw, addr, b"\xe9")
    scene_code.extend(thunk)


def install_sampler_owner(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Sole owner of 0394D3F0 PackSamplerDescriptorForSlot (claiming arm).

    The native device stage claims the retired S# table [0E3BECD0]; then the
    thunk publishes ``slot -> SamplerSpec`` and returns through the caller's
    return address without running the stock body (the S# writes and the
    0E3BF340/0E3BF360/0E3BF370 border palette, which nothing else reads). A live
    table replays stock. A null table with no claim, an unrepresentable key or
    a slot >= 0x80 stops at the focused UD2. Replaces install_sampler_observer
    (same window); install exactly one of the two.
    """
    elf, raw = _SAMPLER
    if read_bytes(_pe(elf), len(raw) // 2) != bytes.fromhex(raw):
        raise ValueError(f"Unexpected sampler packer prologue at ELF {elf:#x}")
    anchor, expected = _ANCHORS[3]
    if read_bytes(_pe(anchor), len(expected) // 2) != bytes.fromhex(expected):
        raise ValueError(f"Unexpected sampler packer table load at ELF {anchor:#x}")
    lo, hi, digest, _ = _BODIES[-1]
    if hashlib.sha256(read_bytes(_pe(lo), hi - lo)).hexdigest()[:16] != digest:
        raise ValueError(f"Unexpected sampler packer body at ELF {lo:#x}")
    # SamplerSpec reads the low-level reduction table while interpreting the key.
    table, expected = TABLES[3]
    expected = bytes.fromhex(expected)
    if read_bytes(_pe(table), len(expected)) != expected:
        raise ValueError(f"Unexpected sampler reduction table at ELF {table:#x}")
    addr = scene_code_rva + len(scene_code)
    t = _Thunk(addr, _pe(elf), raw, {"pack": export_iat_rva(SAMPLER_OWNER_EXPORTS[0])})
    _pack(t)
    thunk = t.finish()
    app_retarget(_pe(elf), raw, addr, b"\xe9")
    scene_code.extend(thunk)


def install_state_registry(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append byte-checked thunks; no shared file is touched."""

    def check(elf, raw):
        expected = bytes.fromhex(raw) if isinstance(raw, str) else raw
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected state-registry bytes at ELF {elf:#x}")

    for elf, raw in ENTRY_WINDOWS:
        check(elf, raw)
    for elf, raw, *_ in _RECORDS + _FLUSH:
        check(elf, raw)
    for elf, raw in _ANCHORS + _RECORD_RESUMES:
        check(elf, raw)
    for elf, raw in TABLES:
        check(elf, raw)
    for lo, hi, digest, tls in _BODIES:
        body = bytearray(read_bytes(_pe(lo), hi - lo))
        for site in tls:
            at = site - lo
            window = bytes(body[at : at + 9])
            # Baseline PEs carry `jmp shim; nop*4` over the stock TLS read.
            if window != _TLS_READ and not (window[0] == 0xE9 and window[5:] == b"\x90" * 4):
                raise ValueError(f"Unexpected state-registry TLS window at ELF {site:#x}")
            body[at : at + 9] = _TLS_READ
        if hashlib.sha256(bytes(body)).hexdigest()[:16] != digest:
            raise ValueError(f"Unexpected state-registry body at ELF {lo:#x}")

    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    base, fragment, patches = scene_code_rva + len(scene_code), bytearray(), []
    builders = {
        _COLOR[0]: _args_intern(KIND_COLOR),
        _DEPTH[0]: _args_intern(KIND_DEPTH),
        _RASTER[0]: _args_intern(KIND_RASTER),
        _SAMPLER[0]: _pack,
    }
    for elf, raw in ENTRY_WINDOWS:
        addr = base + len(fragment)
        t = _Thunk(addr, _pe(elf), raw, iats)
        builders[elf](t)
        fragment.extend(t.finish())
        patches.append((_pe(elf), raw, addr, b"\xe9"))
    for elf, raw, *args in _RECORDS:
        addr = base + len(fragment)
        t = _Thunk(addr, _pe(elf), raw, iats)
        _record(t, *args)
        fragment.extend(t.finish())
        patches.append((_pe(elf), raw, addr, b"\xe9"))
    for elf, raw, kind, ident in _FLUSH:
        addr = base + len(fragment)
        t = _Thunk(addr, _pe(elf), raw, iats)
        _flush(t, kind, ident)
        fragment.extend(t.finish())
        patches.append((_pe(elf), raw, addr, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
