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


from installers.symbols import sym
import hashlib
import struct

from installers.prim.attach_ps5_txd_views import _SAVE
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
REFRESH_BACKING_EXPORT = b"skylinevice_prim_misc_refresh_backing"  # r199: append in the composed IAT
MODE7_PACK_EXPORT = b"skylinevice_prim_misc_mode7_pack"
_MODE7_PACK_CALL = (sym("Row180PostDepthMode7AnchorsAnchor41"), "e88b69e5ff")
_MODE7_MAP_CALLS = (
    (sym("Row180PostDepthMode7MapsAnchor7"), "e8d2d011fb"),
    (sym("Row180PostDepthMode7MapsAnchor9"), "e8431489fa"),
)
_MODE7_MAP_ANCHORS = (
    (0x06221518, "488b1da9da4108488d35aada41084889df"),
    (0x0622152E, "84c0746a488b030fb7480c81e1ff0f00000faf4808890d93da4108890d89da4108"),
    (0x06AAD1A7, "488b1d1a1eb907488d351b1eb9074889df"),
    (0x06AAD1BD, "84c0741d488b030fb7480c81e1ff0f00000faf4808890d041eb907890dfa1db907"),
)
_MODE7_PACK_ANCHORS = (
    (0x08B48B66, "4c89e7488db5f0feffff"),  # rdi = instance, rsi = request
    (0x08B48B75, "8a8500ffffff8885e0feffff84c0750941808c24c001000020"),
)
_SHELL_WRITES = ((sym("PrimMiscShellWritesAnchor7"), "e840055f07"), (sym("PrimMiscShellWritesAnchor8"), "e8a0035f07"))

# (ELF VA, stock bytes). The call/window start the detour replaces.
_STRUCTURED_CALL = (sym("CreateRetailStartupSlotChildConsoleView"), "e8b7060000")  # call 014CA270, rdi=aux rsi=obj rdx=range
_STRUCTURED_SIBLING_CALL = (sym("PrimMiscStructuredSiblingCallAnchor2"), "e82b030000")  # same ABI in the LUT path
_READ_VIEW = (sym("PrimMiscReadViewAnchor3"), "8b05ecf5790b")  # mov eax,[0E3BECA0]: pool head of the read view
_RANGE_CALL = (sym("PrimMiscRangeCallAnchor4"), "e802010000")  # call 01375960, rdi=aux rsi=obj rdx=range
_RETIRE = (sym("PrimMiscRetireAnchor5"), "49c7451800000000")  # mov qword [r13+18h],0 (r13 = aux)

_COUNT_STORE = (sym("PrimMiscCountStoreAnchor6"), "0fafd685d2")  # s686: multiply count*stride / test zero

# r199: engine startup slot table refresh 05C74AD0 (shell cell 0B10CAD8). Stock
# 0133E600 fills the map cell at [rbp-50h] (+0 = lane +0x18 CPU backing, +0x30 =
# lane), then copies the canonical source into the lane. The lane's native view
# root (014C9BB4 cut) is a separate buffer, so mirror the copy after it.
_SLOT_REFRESH_LOAD = sym("ReadRetailStartupSlotTableShellForRefresh")  # 05C74B06
_SLOT_REFRESH_COPY = (_SLOT_REFRESH_LOAD + 0x24, "e8112d2f03")  # 05C74B2A call memcpy
_SLOT_REFRESH_ANCHORS = (
    (_SLOT_REFRESH_LOAD - 0x26, "488d75b0"),  # 05C74AE0 lea rsi,[rbp-50h]: the map cell
    (_SLOT_REFRESH_LOAD - 0x04, "c6463c01"),  # 05C74B02 cell+3Ch = 1
    # 05C74B06..05C74B2A: shell load, call 0133E600, `test al,al; je 05C74B2F` (the
    # copy and this cut run only on a mapped lane), memcpy(cell[0], [0B10CAD0], count << 9)
    (_SLOT_REFRESH_LOAD, "488b3dcb7f4905e8ee9a6cfb84c074198b15ac7f4905488b7db0488b35a97f4905c1e209"),
    (_SLOT_REFRESH_LOAD + 0x29, "488b03483b45f0"),  # 05C74B2F continuation (both arms)
)


# w2-20: exact admission windows for the shared count/stride seed lane.
_COUNT_STORE_W2_20 = (
    (sym("PrimMiscCountStoreW220Anchor9"), "be03000000ba1000000031c941b9040000006a00e8b37a7501"),  # PED per-object constant
    (sym("PrimMiscCountStoreW220Anchor10"), "488d0d0991a4074889c7be03000000ba100000004989d841b904000000c5f857c0c5fc114008c5fc114020488905fe9c9e0944893c2448890831c9e890d02800"),  # PED fallback constant
    (sym("PrimMiscCountStoreW220Anchor11"), "be01000000ba1000000031c94d89f841b9040000004155e8f4bb3bff"),  # PED material constant
    (sym("PrimMiscCountStoreW220Anchor12"), "ba02000000b90100000041b90a000000c5f857c0c4c17c114620c4c17c114608498906c7042400000000e8fc09000084c0"),  # rope index layout and false-result test
    (sym("PrimMiscCountStoreW220Anchor13"), "4c8d45a84c89f7ba04000000b90100000041b909000000c7042400000000c1ee02e8eaf0ffff84c0"),  # rope vertex layout and false-result test
    (sym("PrimMiscCountStoreW220Anchor14"), "e878040000"),  # rope strip caller
    (sym("PrimMiscCountStoreW220Anchor15"), "e8ec030000"),  # rope triangle caller
    (sym("PrimMiscCountStoreW220Anchor16"), "e8885c0000"),  # rope vertex caller
)

# Resume points and stock failure anchors that must not move.
_ANCHORS = (
    (sym("PrimMiscAnchorsAnchor17"), "48894db0"),  # original source record saved in [rbp-50h]
    (sym("PrimMiscAnchorsAnchor18"), "4c8b69104d85ed0f84a3000000"),  # borrow if source[2] is nonzero
    (sym("PrimMiscAnchorsAnchor19"), "804b10044989c5488b45b04885c00f84e7feffff488b304885f60f84dbfeffff488b50084c89efe8cbdbA907"),  # owns bit, optional memcpy length
    (sym("PrimMiscAnchorsAnchor20"), "84c00f84080100"),  # test al,al; jz 014C9CC9
    (sym("PrimMiscAnchorsAnchor21"), "84c00f8464020000"),  # sibling LUT view: test al,al; jz 014CA1B1
    (sym("PrimMiscAnchorsAnchor22"), "cd41e9f1"),  # stock structured-view INT 41 (kept reachable)
    (sym("PublishColdRetailImReadView"), "4d897e28e92efcff"),  # mov [r14+28h],r15; jmp epilogue
    (sym("PrimMiscAnchorsAnchor24"), "0f8471010000"),  # pool-empty assert arm of the replaced window
    (sym("PrimMiscRangeCallAnchor4") + 5, "4c89f85b41"),
    (sym("RawviewPoolRetire"), "4c8b732841f64611"),
    (sym("RetireRetailTextureAuxiliaryViewFromDestructor"), "4d8b75184d85f6"),  # stock (a TXD jump may replace it; checked below)
)
# Whole stock bodies whose semantics the Rust owner ports or calls; ELF SHA-256
# prefixes from the checked retail image (identical in the baseline and staged PE).
_BODIES = (
    (sym("CreateRetailBufferViewDescriptor"), sym("PrimMiscBodiesSite28"), "0f797780e543af52"),  # sub_14CA270: view validation + pool pop
    (sym("RawviewPoolIndex"), sym("PrimMiscBodiesSite30"), "2c58ff28f91399d4"),  # sub_1375960: range view + pool pop
    (sym("MapRetailBufferViewFormat"), sym("PrimMiscBodiesSite32"), "c365ae7be7b7b873"),  # MapRetailBufferViewFormat (pure)
    (sym("PrimMiscBodiesSite33"), sym("PrimMiscBodiesSite34"), "2252d73fcba4f680"),  # descriptor format validator (pure)
    (sym("PrimMiscReadViewAnchor3"), sym("PrimMiscBodiesSite36"), "39647fd28cf46b05"),  # read-view pool pop + descriptor words
)
# Title tables read at runtime by the validation port (identity pinned by head bytes).
_TABLES = (
    (sym("ClearFormatNumericConversionTable"), "000000000000000001000000"),
    (sym("ClearAliasFormatTable"), "000000000000000000000001"),
    (sym("RetailEngineSelectorStrideBits"), "800000008000000080000000"),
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
    t.resume(sym("PrimMiscPrimMiscAnchor44"))  # Original backing pointer store, flag-8 dispatch and return.
    t.at("failed")
    t.restore()
    t.resume(sym("PrimMiscPrimMiscAnchor45"))  # Original false exit, caller destroys stock shell if applicable.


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
    t.resume(sym("PublishColdRetailImReadView"))  # stock `[r14+28h] = r15`


def _after_stock_call(t):
    # Execute stock with the original registers and stack, then save its results.
    t.restore()
    t.rel("e8", t.site + 5 + struct.unpack_from("<i", t.original, 1)[0])
    t.emit(_SAVE)


def _mode7_map(t):
    _after_stock_call(t)
    # _SAVE preserves AL. Only a successful map starts a new set of ranges.
    t.emit("84c0")
    t.rel("0f84", "resume")
    t.emit("31f631d2")  # (image, 0, 0)
    t.image()
    t.call("mode7_pack")
    t.at("resume")
    t.restore()
    t.resume()


def _mode7_pack(t):
    _after_stock_call(t)
    t.emit("4c89e6")  # rsi = r12 (instance)
    t.emit("488d95f0feffff")  # rdx = rbp - 110h (request)
    t.image()
    t.call("mode7_pack")
    t.restore()
    t.resume()  # Stock reads request+10h and handles both outcomes.


def _slot_refresh(t):
    _after_stock_call(t)
    t.emit("488b75e0")  # rsi = [rbp-20h] = map cell +0x30 (lane)
    t.emit("488b55b0")  # rdx = [rbp-50h] = map cell +0x00 (copy destination)
    t.image()
    t.call("slot_refresh")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.restore()
    t.resume()  # 05C74B2F


# 0131FD30 closes five CPU writes. Preserve the selected child check, its
# short null branch and the original range/diagnostic branches after it.
_POST_DEFAULT_CLOSES = (
    (sym("CheckFirstRootChildAfterFrameWrites"), 0x560),
    (sym("CheckSecondRootChildAfterFrameCopy"), 0x560),
    (sym("CheckThirdRootChildAfterFramePack"), 0x5A0),
    # 0132120B maps C02F0F8 for all 44 billboard bytes consumed by CS624 b8.
    (0x013212B1, 0x5A0),
    # 01320C65 maps the E836D48C lane, written through byte +F7.
    (0x0132110E, 0x5A0),
)
_POST_DEFAULT_CHECK = "4885d27413"


def _post_default_close(cell):
    def build(t):
        t.emit("4885d2")  # test rdx,rdx
        t.rel("0f84", "null")
        t.emit("4889d6")  # rsi = selected child
        # _SAVE puts original RSP - (128 red zone + 10 pushes) in R11.
        # Read the actual CPU destination; refresh checks child+18 against it.
        t.emit("498b93")
        t.emit(struct.pack("<I", cell + 0xd0))
        t.image()
        t.call("slot_refresh")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.emit("4885d2")
        t.resume()
        t.at("null")
        t.restore()
        t.emit("4885d2")
        t.rel("e9", t.site + 5 + 0x13)
    return build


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
        (*_SLOT_REFRESH_COPY, _slot_refresh),
        (*_MODE7_PACK_CALL, _mode7_pack),
        *((elf, raw, _mode7_map) for elf, raw in _MODE7_MAP_CALLS),
        *((elf, _POST_DEFAULT_CHECK, _post_default_close(cell)) for elf, cell in _POST_DEFAULT_CLOSES),
    )
    for elf, raw, _ in specs:
        check(elf, raw)
    for elf, raw in _ANCHORS:
        # 002F267E may already be a TXD jump; both forms are valid stock lineage.
        if elf == sym("RetireRetailTextureAuxiliaryViewFromDestructor") and read_bytes(_pe(elf), 1) == b"\xe9":
            continue
        check(elf, raw)
    for lo, hi, digest in _BODIES:
        if hashlib.sha256(read_bytes(_pe(lo), hi - lo)).hexdigest()[:16] != digest:
            raise ValueError(f"Unexpected misc buffer-view body at ELF {lo:#x}")
    # s686: pin the original return chains and both continuations.
    for elf, raw in (
        (sym("PrimMiscPrimMiscAnchor44"), "4989461841f6c108"), (sym("PrimMiscPrimMiscAnchor45"), "4531e4"),
        (sym("PrimMiscPrimMiscAnchor46"), "e8dd83000084c0"),
        (sym("PrimMiscPrimMiscAnchor47"), "e8260d0000"), (sym("PrimMiscPrimMiscAnchor48"), "e8df0c0000"),
        (sym("PrimMiscPrimMiscAnchor49"), "e8d447fbfe84c0"), (sym("PrimMiscPrimMiscAnchor50"), "e80647fbfe84c0"),
        (sym("PrimMiscPrimMiscAnchor51"), "e8acffcdff"),
        # w2-09: 02997A00 water record 0B3D3858 (return 02997A7C, count_store_shape).
        (sym("PrimMiscPrimMiscAnchor52"), "c7042400000000498900e8f4782800"),  # mov [rsp],0; mov [r8],rax; call
    ):
        check(elf, raw)
    for elf, raw in (_COUNT_STORE_W2_20 + _TABLES + _SLOT_REFRESH_ANCHORS
                     + _MODE7_PACK_ANCHORS + _MODE7_MAP_ANCHORS):
        check(elf, raw)

    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    iats["count_store"] = export_iat_rva(COUNT_STORE_EXPORT)
    iats["shell_write"] = export_iat_rva(ROW189_SHELL_WRITE_EXPORT)
    iats["slot_refresh"] = export_iat_rva(REFRESH_BACKING_EXPORT)
    iats["mode7_pack"] = export_iat_rva(MODE7_PACK_EXPORT)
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
