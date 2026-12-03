"""Byte-checked row 181 Cut A vertex uploads and their ownership edges.

SysV exports (statuses are u32):
  prepare(image, ordinal, shell, source, count, stride, [stack] byte_len):
      0 = replay stock, 1 = native published, 2 = native allocation failure
      (nothing published), other = refuse. Ordinals 0..8 are the generated
      meshes at ELF 02C19A2D with the real CPU shell; ordinal 9 is the authored
      20-vertex mesh at ELF 02C169A7 with shell 0. Source is borrowed only for
      this call. The seventh argument occupies the aligned outgoing stack slot.
  status(image, record, shell): 0 = stock; nonzero fences the legacy draw
      reader at ELF 0120E17A (only called for records 0B423800..0B4238F0).
  retire(image, ordinal, current_slot): 0 = stock, 1 = native handled,
      other = refuse. Either way the original load then runs, so the real CPU
      shell destructor (generated) or the null-slot skip (authored) is stock.
  reset(image): 0 = stock, 1 = native owners marked retired, other = refuse.
      The independent reset stores at 062EEEEC..062EEF96 then run unchanged.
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


from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _SAVE

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row181_vertices",
    "status": b"skylinevice_row181_vertices_status",
    "retire": b"skylinevice_retire_row181_vertices",
    "reset": b"skylinevice_reset_row181_vertices",
}
EXPORTS = tuple(_SYMBOLS.values())

FIRST_RECORD = 0x0B423800
RECORD_STRIDE = 0x18
AUTHORED = 9
# (original caller return into 02C17060, (n, d)); record = FIRST + 0x18*ordinal.
GENERATED = (
    (0x02C1719A, (4, 0)), (0x02C171B5, (10, 0)), (0x02C171D0, (20, 0)),
    (0x02C171EB, (4, 1)), (0x02C17206, (6, 1)), (0x02C17221, (15, 6)),
    (0x02C1723F, (4, 1)), (0x02C1725D, (6, 4)), (0x02C1727B, (6, 8)),
)
PARENT_RETURN = 0x02F34C07   # 02F34C02 -> 02C17060
AUTHORED_RETURN = 0x02F34C0C  # 02F34C07 -> 02C16840
ROW_RETURN = 0x0699BF1E       # 0699BF19 -> 02F34B00 (mode 2)
AUTHORED_SLOT = 0x0B4238E0

GENERATED_CALL = (0x02C19A2D, "e83e590000", 0x02C19A32)
AUTHORED_CALL = (0x02C169A7, "e8a4030000", 0x02C169AC)
CONSUMER = (0x0120E17A, "498b4e080fb7510c", 0x0120E182)
RESET = (0x062EEEEC, "44893d0d491305")
RETIRE_FIRST = 0x0699ED69
RETIRE_STEP = 0x1D


def record(ordinal):
    return FIRST_RECORD + RECORD_STRIDE * ordinal


def vertex_count(ordinal):
    """ELF 02C18D0A..23 and 02C19A70..7A."""
    if ordinal == AUTHORED:
        return 20
    n, d = GENERATED[ordinal][1]
    ring = n * (n + 5)
    return 4 * (ring + (ring if d == 0 else (2 * n + 4) * d))


def retire_sites():
    for ordinal in range(10):
        site = RETIRE_FIRST + RETIRE_STEP * ordinal
        disp = record(ordinal) + 8 - (site + 7)
        yield site, "488b3d" + disp.to_bytes(4, "little").hex(), ordinal


def install_row181_vertices(scene_code, scene_code_rva, export_iat_rva,
                            app_retarget, read_bytes):
    """Append thunks after validating all retail anchors (ELF VA + 0x10000)."""
    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 181 vertex bytes at ELF {site:#010x}")

    # Generated: shell alloc/init, publication of count/stride/source, the
    # push 0 stack argument, then AL test, real destructor and +8 store.
    check(0x02C199DD, "448b39e81b679bfd4989c64885c0741a488d057c187c07c5f857c0"
                      "c4c17c114620c4c17c11460849890649c74628000000004883ec08"
                      "4c8d83f00100004c89f74489fe4489e231c941b9010000006a00")
    check(0x02C19A32, "4883c41084c0750c498b064c89f7ff50084531f6488b4330"
                      "488b0d57057d074c897008")
    # Authored: descriptor and 240-byte stack payload, EDX=0, then the store.
    check(0x02C1693F, "488d4b1841b8010000004531c948891148894108c5f81141104c89611d"
                      "c5fc114a1cc5fc11723cc5f811525cc4e27d1a153cbae906c5f8136a6c"
                      "c7427400000000c5fc116278c5fc119298000000c5fc119ab8000000"
                      "c5f811aad8000000c5f813aae800000031d2")
    check(0x02C169AC, "4889052dcf8008")
    # Consumer: +0x10 layout update before, shell/stride update after the cut.
    check(0x0120E15F, "498b4e1048398bd0210100740e48898bd0210100808bb223010080")
    check(0x0120E182, "81e2ff0f000048398bb02201007509483993c8230100741548898bb0220100"
                      "488993c8230100808bb323010020c783c023010001000000")
    check(0x062EEEF3, "44893dde4913054c893d576db5054c893d800d100544893d490d4107"
                      "4c892dd2481305c5f81105ea48130544893df3481305c5f81105f3481305"
                      "44893dfc481305c5f81105fc48130544893d05491305c5f81105054913"
                      "0544893d0e491305c5f811050e49130544893d17491305c5f811051749"
                      "130544893d2049130544893d31491305c5f811051949130544893d3a49"
                      "1305c5f8110522491305c5f8110532491305c5f8110542491305")
    for site, _, ordinal in retire_sites():
        clear = record(ordinal) + 8 - (site + RETIRE_STEP)
        check(site + 7, "4885ff7411488b07ff500848c705" + clear.to_bytes(4, "little").hex()
              + "00000000")

    base = scene_code_rva + len(scene_code)
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def stack_argument_call(thunk):
        # RAX holds the seventh argument. _SAVE leaves RSP 32-byte aligned,
        # so a 16-byte outgoing area keeps the SysV call alignment.
        thunk.emit("4883ec1048890424")
        thunk.call("prepare")
        thunk.emit("4883c410")

    def stock_call(thunk):
        thunk.at("stock")
        thunk.restore()
        call = _StockCall(thunk.base + len(thunk.code))
        call.stock_call(thunk.site - 0x10000, thunk.original)
        thunk.emit(call.code)

    # --- Generated meshes: exact caller return selects record and ordinal.
    site, original, rejoin = GENERATED_CALL
    t = begin(site, original)
    for ordinal, (ret, _) in enumerate(GENERATED):
        t.rel("488d05", _pe(ret))
        t.emit("48394508")              # cmp [rbp+8], rax
        t.rel("0f85", f"next{ordinal}")
        t.rel("488d05", _pe(record(ordinal)))
        t.emit("48394330")              # cmp [rbx+0x30], rax
        t.rel("0f85", "reject")
        t.emit("be" + ordinal.to_bytes(4, "little").hex())
        t.rel("e9", "matched")
        t.at(f"next{ordinal}")
    t.rel("e9", "stock")                # Unrelated builder caller.
    t.at("matched")
    t.emit("4c8b5500")                  # r10 = 02C17060 frame
    t.rel("488d05", _pe(PARENT_RETURN))
    t.emit("49394208")
    t.rel("0f85", "reject")
    t.emit("4d8b12")                    # r10 = 02F34B00 frame
    t.rel("488d05", _pe(ROW_RETURN))
    t.emit("49394208")
    t.rel("0f85", "reject")
    for guard in ("83fa0c",                     # EDX stride 12 (09E8DC40[7])
                  "85c9",                       # ECX mode 0
                  "4183f901",                   # R9D flags 1
                  "4983bbd000000000",           # pushed stack word 0
                  "4d397320",                   # saved RDI == R14 shell
                  "488d83f00100004939c0",       # R8 == RBX+0x1F0
                  "4983781000", "4983781800"):  # descriptor +0x10/+0x18 zero
        t.emit(guard)
        t.rel("0f85", "reject")
    t.emit("4d89c2"                     # r10 = descriptor
           "4c89f2"                     # rdx = shell
           "498b0a"                     # rcx = source
           "458b4328"                   # r8d = count (saved ESI)
           "458b4b30"                   # r9d = stride (saved EDX)
           "498b4208")                  # rax = byte_len
    t.image()
    stack_argument_call(t)
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("83f802")
    t.rel("0f84", "failed")
    t.emit("85c0")
    t.rel("0f85", "reject")
    stock_call(t)
    t.at("native")
    t.restore()
    t.emit("b801000000")                # AL=1: stock publishes the real shell.
    t.resume(rejoin)
    t.at("failed")
    t.restore()
    t.emit("31c0")                      # AL=0: real destructor, null store.
    t.resume(rejoin)
    fragment.extend(t.finish())

    # --- Authored 20-vertex mesh: null guest shell on the native path.
    site, original, rejoin = AUTHORED_CALL
    t = begin(site, original)
    t.rel("488d05", _pe(AUTHORED_RETURN))
    t.emit("48394508")
    t.rel("0f85", "stock")
    t.emit("4c8b5500")
    t.rel("488d05", _pe(ROW_RETURN))
    t.emit("49394208")
    t.rel("0f85", "reject")
    t.rel("488b05", _pe(AUTHORED_SLOT))
    t.emit("4885c0")
    t.rel("0f85", "stock")              # Never take over a published stock shell.
    for guard in ("83ff14", "83fe0c", "85d2", "4183f801", "4585c9",
                  "488d43184839c1",             # RCX == RBX+0x18
                  "48817908f0000000",           # 240 source bytes
                  "4883791000", "4883791800"):
        t.emit(guard)
        t.rel("0f85", "reject")
    t.emit("4989ca"                     # r10 = descriptor
           "498b0a"                     # rcx = source
           "4189f8"                     # r8d = count
           "4189f1"                     # r9d = stride
           "be09000000"                 # esi = ordinal 9
           "31d2"                       # rdx = no guest shell
           "498b4208")
    t.image()
    stack_argument_call(t)
    t.emit("83f801")
    t.rel("0f82", "stock")
    t.emit("83f802")
    t.rel("0f87", "reject")
    t.restore()
    t.emit("b800000000")                # Same caller RAX=0 as authored indices.
    t.resume(rejoin)
    stock_call(t)
    fragment.extend(t.finish())

    # --- First consumer: refuse the legacy record+8 dereference for natives.
    site, original, rejoin = CONSUMER
    t = begin(site, original)
    t.code = bytearray()                # RCX/RDX/flags are dead at this cut.
    t.rel("488d0d", _pe(FIRST_RECORD))
    t.emit("4c89f24829ca4881faf0000000")
    t.rel("0f82", "guarded")
    t.emit(original)
    t.resume(rejoin)
    t.at("guarded")
    t.emit(_SAVE)
    t.image()
    t.emit("4c89f6498b5608")            # rsi = record, rdx = current shell
    t.call("status")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    fragment.extend(t.finish())

    # --- Retirement loads; the original load/destructor/clear always follows.
    for site, original, ordinal in retire_sites():
        t = begin(site, original)
        t.image()
        t.emit("be" + ordinal.to_bytes(4, "little").hex())
        t.rel("488b15", _pe(record(ordinal) + 8))
        t.call("retire")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(3, 7)
        fragment.extend(t.finish())

    # --- Independent reset stores: not GPU last use.
    t = begin(*RESET)
    t.image()
    t.call("reset")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.restore()
    t.replay(3, 7)
    fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
