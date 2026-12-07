"""Native owner of the engine buffer-view family (ELF 014C9990, 02C1F370, 02C16D50).

Four byte-checked cuts, none per caller:

* ``014C9BB4`` the ``call 014CA270`` inside 014C9990 (structured child view);
* ``02C1F6AE`` inside 02C1F370: the stock pool pop + descriptor writer of the
  flag-0 read view (the auxiliary object is already stock-allocated);
* ``01375859`` the ``call 01375960`` inside 01375740: the flag-2 range view of
  02C1F370 and 02F3F2A0;
* ``002F272C`` the join point of the shared destructor 02F2630 that clears
  ``aux+0x18``: retire the native alias (then its root) before stock frees it.

02C16D50 allocates the shell and calls 02C1F370, so it is covered by the second
and third cut. Every cut replays the original stock instruction on status 0 and
traps on status 2. Existing per-callsite arms intercept before these cuts and
are untouched.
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


import hashlib
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "view": b"skylinevice_prim_misc_bind_view",
    "factory_view": b"skylinevice_prim_misc_bind_structured_factory",
    "read": b"skylinevice_prim_misc_bind_read_view",
    "range": b"skylinevice_prim_misc_bind_range_view",
    "retire": b"skylinevice_prim_misc_retire",
    "is_native": b"skylinevice_prim_misc_is_native",
}
EXPORTS = tuple(_SYMBOLS.values())
COUNT_STORE_EXPORT = b"skylinevice_prim_misc_count_store"  # s686: append in the composed IAT
ROW189_SHELL_WRITE_EXPORT = b"skylinevice_prim_misc_row189_shell_write"
_SHELL_WRITES = ((0x019772FB, "e840055f07"), (0x0197749B, "e8a0035f07"))

# (ELF VA, stock bytes). The call/window start the detour replaces.
_STRUCTURED_CALL = (0x014C9BB4, "e8b7060000")  # call 014CA270, rdi=aux rsi=obj rdx=range
_STRUCTURED_SIBLING_CALL = (0x014C9F40, "e82b030000")  # same ABI in the LUT path
_READ_VIEW = (0x02C1F6AE, "8b05ecf5790b")  # mov eax,[0E3BECA0]: pool head of the read view
_RANGE_CALL = (0x01375859, "e802010000")  # call 01375960, rdi=aux rsi=obj rdx=range
_RETIRE = (0x002F272C, "49c7451800000000")  # mov qword [r13+18h],0 (r13 = aux)

_COUNT_STORE = (0x02C1F56E, "0fafd685d2")  # s686: multiply count*stride / test zero


# w2-20: exact admission windows for the shared count/stride seed lane.
_COUNT_STORE_W2_20 = (
    (0x014C78A4, "be03000000ba1000000031c941b9040000006a00e8b37a7501"),  # PED per-object constant
    (0x029922A0, "488d0d0991a4074889c7be03000000ba100000004989d841b904000000c5f857c0c5fc114008c5fc114020488905fe9c9e0944893c2448890831c9e890d02800"),  # PED fallback constant
    (0x03863760, "be01000000ba1000000031c94d89f841b9040000004155e8f4bb3bff"),  # PED material constant
    (0x02C1E945, "ba02000000b90100000041b90a000000c5f857c0c4c17c114620c4c17c114608498906c7042400000000e8fc09000084c0"),  # rope index layout and false-result test
    (0x02C20260, "4c8d45a84c89f7ba04000000b90100000041b909000000c7042400000000c1ee02e8eaf0ffff84c0"),  # rope vertex layout and false-result test
    (0x02C1E433, "e878040000"),  # rope strip caller
    (0x02C1E4BF, "e8ec030000"),  # rope triangle caller
    (0x02C1A4F3, "e8885c0000"),  # rope vertex caller
)

# Resume points and stock failure anchors that must not move.
_ANCHORS = (
    (0x014C99A8, "48894db0"),  # original source record saved in [rbp-50h]
    (0x014C9B37, "4c8b69104d85ed0f84a3000000"),  # borrow if source[2] is nonzero
    (0x014C9C49, "804b10044989c5488b45b04885c00f84e7feffff488b304885f60f84dbfeffff488b50084c89efe8cbdbA907"),  # owns bit, optional memcpy length
    (0x014C9BB9, "84c00f84080100"),  # test al,al; jz 014C9CC9
    (0x014C9F45, "84c00f8464020000"),  # sibling LUT view: test al,al; jz 014CA1B1
    (0x014C9CC9, "cd41e9f1"),  # stock structured-view INT 41 (kept reachable)
    (0x02C1F761, "4d897e28e92efcff"),  # mov [r14+28h],r15; jmp epilogue
    (0x02C1F6BA, "0f8471010000"),  # pool-empty assert arm of the replaced window
    (0x01375859 + 5, "4c89f85b41"),
    (0x002F2734, "4c8b732841f64611"),
    (0x002F267E, "4d8b75184d85f6"),  # stock (a TXD jump may replace it; checked below)
)
# Whole stock bodies whose semantics the Rust owner ports or calls; ELF SHA-256
# prefixes from the checked retail image (identical in the baseline and staged PE).
_BODIES = (
    (0x014CA270, 0x014CA635, "0f797780e543af52"),  # sub_14CA270: view validation + pool pop
    (0x01375960, 0x01375ADD, "2c58ff28f91399d4"),  # sub_1375960: range view + pool pop
    (0x01342F90, 0x01343389, "c365ae7be7b7b873"),  # MapRetailBufferViewFormat (pure)
    (0x01364420, 0x01364568, "2252d73fcba4f680"),  # descriptor format validator (pure)
    (0x02C1F6AE, 0x02C1F76A, "39647fd28cf46b05"),  # read-view pool pop + descriptor words
)
# Title tables read at runtime by the validation port (identity pinned by head bytes).
_TABLES = (
    (0x09EC51A0, "000000000000000001000000"),
    (0x09EC5760, "000000000000000000000001"),
    (0x09E8DC40, "800000008000000080000000"),
)


def _args(t):
    # RDI=aux, RSI=object, RDX=range  ->  RDI=image, RSI=aux, RDX=object, RCX=range
    t.emit("4889d1")  # mov rcx,rdx
    t.emit("4889f2")  # mov rdx,rsi
    t.emit("4889fe")  # mov rsi,rdi
    t.image()


def _call_cut(key, call_size=5):
    def build(t):
        _args(t)
        if key == "factory_view":
            t.emit("4c8b45b04989e9")  # R8 = original source record; R9 = live factory RBP
        t.call(key)
        t.emit("83f801")  # cmp eax,1
        t.rel("0f84", "native")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        if key == "factory_view":
            resume = t.site + call_size
            # Exact stock call frame: preserve RAX while pushing the old resume PC.
            t.emit("50")
            t.rel("488d05", resume)
            t.emit("48870424")
            t.rel("e9", resume + struct.unpack_from("<i", t.original, 1)[0])
        else:
            t.replay(1, call_size)  # stock call, relocated
        t.at("native")
        if key in ("view", "factory_view"):
            t.keep_result(low_byte=True)  # AL = 1 for the stock `test al,al`
        t.restore()
        t.resume()

    return build


def _shell_write(t):
    # SysV (image, R12 lock, old RDI dst, old RSI src, old RDX length).
    t.emit("4989d04889f14889fa4c89e6")
    t.image()
    t.call("shell_write")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.rel("0f87", "reject")
    t.restore()
    t.replay(1, 5)
    t.at("native")
    t.restore()
    t.emit("4889f8")  # memcpy returns its original destination
    t.resume()


def _count_store(t):
    # RDI=image, RSI=stock RBP, RDX=frozen _SAVE spill. The native success
    # writes saved RAX, so restore loads the native coherent CPU mapping.
    t.emit("4889ee488b9424000200004c89f1")  # RCX=stock R14 (not in _SAVE)
    t.image()
    t.call("count_store")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("83f803")
    t.rel("0f84", "failed")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("native")
    t.restore()
    t.resume(0x02C1F4B5)  # Original backing pointer store, flag-8 dispatch and return.
    t.at("failed")
    t.restore()
    t.resume(0x02C1F63A)  # Original false exit, caller destroys stock shell if applicable.


def _read_view(t):
    t.emit("4c89fe")  # mov rsi,r15 (aux)
    t.emit("4c89f2")  # mov rdx,r14 (object)
    t.image()
    t.call("read")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay(2, 6)  # mov eax,[rip+pool head]: stock (empty pool -> INT 41 below)
    t.at("native")
    t.restore()
    t.emit("41b401")  # mov r12b,1 as the stock descriptor writer does
    t.resume(0x02C1F761)  # stock `[r14+28h] = r15`


def _retire(t):
    t.emit("4c89ee")  # mov rsi,r13 (aux)
    t.image()
    t.call("retire")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()


def install_prim_misc(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append byte-checked thunks; no shared file is touched."""

    def check(elf, raw):
        expected = bytes.fromhex(raw) if isinstance(raw, str) else raw
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected misc buffer-view bytes at ELF {elf:#x}")

    specs = (
        (*_STRUCTURED_CALL, _call_cut("factory_view")),
        (*_STRUCTURED_SIBLING_CALL, _call_cut("view")),
        (*_READ_VIEW, _read_view),
        (*_COUNT_STORE, _count_store),  # s686
        (*_RANGE_CALL, _call_cut("range")),
        (*_RETIRE, _retire),
        *((elf, raw, _shell_write) for elf, raw in _SHELL_WRITES),
    )
    for elf, raw, _ in specs:
        check(elf, raw)
    for elf, raw in _ANCHORS:
        # 002F267E may already be a TXD jump; both forms are valid stock lineage.
        if elf == 0x002F267E and read_bytes(_pe(elf), 1) == b"\xe9":
            continue
        check(elf, raw)
    for lo, hi, digest in _BODIES:
        if hashlib.sha256(read_bytes(_pe(lo), hi - lo)).hexdigest()[:16] != digest:
            raise ValueError(f"Unexpected misc buffer-view body at ELF {lo:#x}")
    # s686: pin the original return chains and both continuations.
    for elf, raw in (
        (0x02C1F4B5, "4989461841f6c108"), (0x02C1F63A, "4531e4"),
        (0x02C16F8E, "e8dd83000084c0"),
        (0x02C16025, "e8260d0000"), (0x02C1606C, "e8df0c0000"),
        (0x03C6AB97, "e8d447fbfe84c0"), (0x03C6AC65, "e80647fbfe84c0"),
        (0x02F3F3BF, "e8acffcdff"),
        # w2-09: 02997A00 water record 0B3D3858 (return 02997A7C, count_store_shape).
        (0x02997A6D, "c7042400000000498900e8f4782800"),  # mov [rsp],0; mov [r8],rax; call
    ):
        check(elf, raw)
    for elf, raw in _COUNT_STORE_W2_20 + _TABLES:
        check(elf, raw)

    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    iats["count_store"] = export_iat_rva(COUNT_STORE_EXPORT)
    iats["shell_write"] = export_iat_rva(ROW189_SHELL_WRITE_EXPORT)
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
