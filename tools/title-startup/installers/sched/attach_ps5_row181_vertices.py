"""Byte-checked row 181 Cut A vertex uploads and their ownership edges.

SysV exports (statuses are u32):
  prepare(image, ordinal, shell, source, count, stride, [stack] byte_len,
          [stack] element):
      0 = replay stock, 1 = native published, 2 = native allocation failure
      (nothing published), other = refuse. Ordinals 0..8 are the generated
      meshes at ELF 02C19A2D with the real CPU shell; ordinal 9 is the authored
      20-vertex mesh at ELF 02C169A7 with shell 0. Source is borrowed only for
      this call. The seventh and eighth arguments occupy the aligned outgoing
      stack slots. `element` is the engine's single vertex-declaration
      element dword (ELF 02C17FC0 layout: semantic bits 0..6, engine format
      code bits 7..12, offset bits 13..19, stream bits 20..23): generated
      meshes carry the inline declaration stored at 02C18D7F (0x500, format
      0x0A = R16G16B16A16 float, 8 bytes, see 02C1A71D vcvtps2ph), the
      authored mesh the 02C168B9 declaration (0x300, format 0x06 = R32G32B32
      float, 12 bytes). The stride is the declaration's stride word, read by
      the stock caller (02C199AA / 02C168D9); the host derives the format and
      checks the stride through vk_formats.
  refuse(image, cut, guard, value): typed refusal log for a failed bridge
      guard (cut 1 generated, 2 authored); the bridge then executes its UD2.
      Consumer, retire and reset refusals are logged by their own exports.
  status(image, record, shell): 0 = stock; 0x10000 | stride = native record
      0; all other statuses fence the legacy draw reader at ELF 0120E17A.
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


from installers.symbols import sym
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _SAVE

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row181_vertices",
    "status": b"skylinevice_row181_vertices_status",
    "retire": b"skylinevice_retire_row181_vertices",
    "reset": b"skylinevice_reset_row181_vertices",
    "refuse": b"skylinevice_refuse_row181_vertices",
}
EXPORTS = tuple(_SYMBOLS.values())

FIRST_RECORD = sym("Row181VerticesFirstRecord")
RECORD_STRIDE = 0x18
AUTHORED = 9
# (original caller return into 02C17060, (n, d)); record = FIRST + 0x18*ordinal.
GENERATED = (
    (sym("Row181VerticesGeneratedSite14"), (4, 0)), (sym("Row181VerticesGeneratedSite15"), (10, 0)), (sym("Row181VerticesGeneratedSite16"), (20, 0)),
    (sym("Row181VerticesGeneratedSite17"), (4, 1)), (sym("Row181VerticesGeneratedSite18"), (6, 1)), (sym("Row181VerticesGeneratedSite19"), (15, 6)),
    (sym("Row181VerticesGeneratedSite20"), (4, 1)), (sym("Row181VerticesGeneratedSite21"), (6, 4)), (sym("Row181VerticesGeneratedSite22"), (6, 8)),
)
PARENT_RETURN = sym("Row181VerticesParentReturn")   # 02F34C02 -> 02C17060
AUTHORED_RETURN = sym("Row181VerticesAuthoredReturn")  # 02F34C07 -> 02C16840
ROW_RETURN = sym("Row181VerticesRowReturn")       # 0699BF19 -> 02F34B00 (mode 2)
AUTHORED_SLOT = sym("Row181VerticesAuthoredSlot")

# Typed refusal ids shared with startup_row181_vertices.rs (REFUSALS).
CUT_GENERATED, CUT_AUTHORED = 1, 2
G_RECORD, G_PARENT, G_ROW, G_ELEMENTS, G_MODE, G_FLAGS, G_STACK, G_SHELL = 1, 2, 3, 4, 5, 6, 7, 8
G_DESCRIPTOR, G_DESC_10, G_DESC_18, G_HOST, G_COUNT, G_EDX, G_R8D, G_R9D = 9, 10, 11, 12, 13, 14, 15, 16

GENERATED_CALL = (sym("Row181VerticesGeneratedCallAnchor7"), "e83e590000", sym("Row181VerticesRow181VerticesAnchor24"))
AUTHORED_CALL = (sym("Row181VerticesAuthoredCallAnchor9"), "e8a4030000", sym("Row181VerticesRow181VerticesAnchor26"))
CONSUMER = (sym("ReadVertexRecordStream0DescriptorStride"), "498b4e080fb7510c", sym("Row181VerticesRow181VerticesAnchor28"))
RESET = (sym("Row181VerticesResetAnchor13"), "44893d0d491305")
RETIRE_FIRST = sym("Row181VerticesRetireFirst")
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
    check(sym("Row181VerticesRow181VerticesAnchor23"), "448b39e81b679bfd4989c64885c0741a488d057c187c07c5f857c0"
                      "c4c17c114620c4c17c11460849890649c74628000000004883ec08"
                      "4c8d83f00100004c89f74489fe4489e231c941b9010000006a00")
    check(sym("Row181VerticesRow181VerticesAnchor24"), "4883c41084c0750c498b064c89f7ff50084531f6488b4330"
                      "488b0d57057d074c897008")
    # Authored: descriptor and 240-byte stack payload, EDX=0, then the store.
    check(sym("Row181VerticesRow181VerticesAnchor25"), "488d4b1841b8010000004531c948891148894108c5f81141104c89611d"
                      "c5fc114a1cc5fc11723cc5f811525cc4e27d1a153cbae906c5f8136a6c"
                      "c7427400000000c5fc116278c5fc119298000000c5fc119ab8000000"
                      "c5f811aad8000000c5f813aae800000031d2")
    check(sym("Row181VerticesRow181VerticesAnchor26"), "4889052dcf8008")
    # Consumer: +0x10 layout update before, shell/stride update after the cut.
    check(sym("Row181VerticesRow181VerticesAnchor27"), "498b4e1048398bd0210100740e48898bd0210100808bb223010080")
    check(sym("Row181VerticesRow181VerticesAnchor28"), "81e2ff0f000048398bb02201007509483993c8230100741548898bb0220100"
                      "488993c8230100808bb323010020c783c023010001000000")
    check(sym("Row181VerticesRow181VerticesAnchor29"), "44893dde4913054c893d576db5054c893d800d100544893d490d4107"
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
        # RAX holds the seventh argument, R10D the eighth (declaration
        # element). _SAVE leaves RSP 32-byte aligned, so a 16-byte outgoing
        # area keeps the SysV call alignment.
        thunk.emit("4883ec10488904244c89542408")
        thunk.call("prepare")
        thunk.emit("4883c410")

    def stock_call(thunk):
        thunk.at("stock")
        thunk.restore()
        call = _StockCall(thunk.base + len(thunk.code))
        call.stock_call(thunk.site - 0x10000, thunk.original)
        thunk.emit(call.code)

    def refusal(thunk, cut_id, guards):
        """Per-guard labels load the observed value into RCX and log it."""
        for guard, value in guards:
            thunk.at(f"refuse{guard}")
            thunk.emit(value)
            thunk.emit("ba" + guard.to_bytes(4, "little").hex())
            thunk.rel("e9", "refuse")
        thunk.at("refuse")
        thunk.image()
        thunk.emit("be" + cut_id.to_bytes(4, "little").hex())
        thunk.call("refuse")
        thunk.rel("e9", "reject")

    # --- Generated meshes: exact caller return selects record and ordinal.
    site, original, rejoin = GENERATED_CALL
    t = begin(site, original)
    for ordinal, (ret, _) in enumerate(GENERATED):
        t.rel("488d05", _pe(ret))
        t.emit("48394508")              # cmp [rbp+8], rax
        t.rel("0f85", f"next{ordinal}")
        t.rel("488d05", _pe(record(ordinal)))
        t.emit("48394330")              # cmp [rbx+0x30], rax
        t.rel("0f85", f"refuse{G_RECORD}")
        t.emit("be" + ordinal.to_bytes(4, "little").hex())
        t.rel("e9", "matched")
        t.at(f"next{ordinal}")
    t.rel("e9", "stock")                # Unrelated builder caller.
    t.at("matched")
    t.emit("4c8b5500")                  # r10 = 02C17060 frame
    t.rel("488d05", _pe(PARENT_RETURN))
    t.emit("49394208")
    t.rel("0f85", f"refuse{G_PARENT}")
    t.emit("4d8b12")                    # r10 = 02F34B00 frame
    t.rel("488d05", _pe(ROW_RETURN))
    t.emit("49394208")
    t.rel("0f85", f"refuse{G_ROW}")
    # The stride (EDX = R12D) is the declaration's own stride word loaded at
    # 02C199AA; the element is checked by the host, not pinned here.
    for guard, test in ((G_ELEMENTS, "6683bb7805000001"),   # one decl element
                        (G_MODE, "85c9"),                   # ECX mode 0
                        (G_FLAGS, "4183f901"),              # R9D flags 1
                        (G_STACK, "4983bbd000000000"),      # pushed stack word 0
                        (G_SHELL, "4d397320"),              # saved RDI == R14 shell
                        (G_DESCRIPTOR, "488d83f00100004939c0"),  # R8 == RBX+0x1F0
                        (G_DESC_10, "4983781000"), (G_DESC_18, "4983781800")):
        t.emit(test)
        t.rel("0f85", f"refuse{guard}")
    t.emit("4d89c2"                     # r10 = descriptor
           "4c89f2"                     # rdx = shell
           "498b0a"                     # rcx = source
           "458b4328"                   # r8d = count (saved ESI)
           "458b4b30"                   # r9d = stride (saved EDX)
           "498b4208"                   # rax = byte_len
           "448b93f8040000")            # r10d = decl element [rbx+0x4f8]
    t.image()
    stack_argument_call(t)
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("83f802")
    t.rel("0f84", "failed")
    t.emit("85c0")
    t.rel("0f85", f"refuse{G_HOST}")
    stock_call(t)
    t.at("native")
    t.restore()
    t.emit("b801000000")                # AL=1: stock publishes the real shell.
    t.resume(rejoin)
    t.at("failed")
    t.restore()
    t.emit("31c0")                      # AL=0: real destructor, null store.
    t.resume(rejoin)
    refusal(t, CUT_GENERATED, (
        (G_RECORD, "488b4b30"), (G_PARENT, "498b4a08"), (G_ROW, "498b4a08"),
        (G_ELEMENTS, "0fb78b78050000"), (G_MODE, "89c9"), (G_FLAGS, "4c89c9"),
        (G_STACK, "498b8bd0000000"), (G_SHELL, "498b4b20"), (G_DESCRIPTOR, "4c89c1"),
        (G_DESC_10, "498b4810"), (G_DESC_18, "498b4818"), (G_HOST, "89c1")))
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
    t.rel("0f85", f"refuse{G_ROW}")
    t.rel("488b05", _pe(AUTHORED_SLOT))
    t.emit("4885c0")
    t.rel("0f85", "stock")              # Never take over a published stock shell.
    # ESI is the declaration stride word (02C168D9); the host checks it
    # against the declaration element.
    for guard, test in ((G_COUNT, "83ff14"), (G_EDX, "85d2"), (G_R8D, "4183f801"),
                        (G_R9D, "4585c9"),
                        (G_DESCRIPTOR, "488d43184839c1"),       # RCX == RBX+0x18
                        (G_ELEMENTS, "6683bbc000000001"),       # one decl element
                        (G_DESC_10, "4883791000"), (G_DESC_18, "4883791800")):
        t.emit(test)
        t.rel("0f85", f"refuse{guard}")
    t.emit("4989ca"                     # r10 = descriptor
           "498b0a"                     # rcx = source
           "4189f8"                     # r8d = count
           "4189f1"                     # r9d = stride
           "be09000000"                 # esi = ordinal 9
           "31d2"                       # rdx = no guest shell
           "498b4208"                   # rax = byte_len
           "448b5340")                  # r10d = decl element [rbx+0x40]
    t.image()
    stack_argument_call(t)
    t.emit("83f801")
    t.rel("0f82", "stock")
    t.emit("83f802")
    t.rel("0f87", f"refuse{G_HOST}")
    t.restore()
    t.emit("b800000000")                # Same caller RAX=0 as authored indices.
    t.resume(rejoin)
    stock_call(t)
    refusal(t, CUT_AUTHORED, (
        (G_ROW, "498b4a08"), (G_COUNT, "89f9"), (G_EDX, "89d1"), (G_R8D, "4c89c1"),
        (G_R9D, "4c89c9"), (G_DESCRIPTOR, "4889c9"), (G_ELEMENTS, "0fb78bc0000000"),
        (G_DESC_10, "488b4910"), (G_DESC_18, "488b4918"), (G_HOST, "89c1")))
    fragment.extend(t.finish())

    # --- First consumer: substitute native stride for the null console field.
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
    t.rel("0f84", "stock_consumer")
    t.emit("3d01000100")             # eax >= 0x10001
    t.rel("0f82", "reject")
    t.emit("3dff0f0100")             # eax <= 0x10fff
    t.rel("0f87", "reject")
    t.emit("4c8b9c2400020000"       # r11 = saved register frame
           "49894330")              # saved RDX = encoded stride
    t.restore()
    t.emit("498b4e08")              # RCX = CPU shell; AL (TLS cache flag) is untouched
    t.resume(rejoin)                 # stock AND EDX,0xfff; stores/cache/draw remain
    t.at("stock_consumer")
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
