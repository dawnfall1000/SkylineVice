"""CRenderer init (modes 0x8/0x20) key-buffer transfer and its retirement.

The CRenderer skeleton init (064D2A90, modes 0x8 and 0x20) produces GPU state
only through 014C9990 structured children, which the integrated prim_misc
owner already serves (cut 014C9BB4). This installer lowers the engine
consumer that writes the mode-8 child published in 0BF0FEE8:

* TRANSFER `06F6C49B call 0026A900` in RunHairKeyBankTransferCallback: the
  stock CPU->GPU copy of 0BF0FEF0 (0x2400 bytes) into that buffer. Native:
  ordered Vulkan transfer into the prim_misc root; stock replays for every
  other destination; deviations on a native buffer are a focused UD2.
* RETIRE `064DB8C8 mov rdi,[0BF0FEE8]` in the CRenderer shutdown 064DAA70,
  before 00C95770 destroys the object: waits for the last native transfer so
  its prim_misc lease drops before the prim_misc retire cut (002F272C).

ELF VAs; PE RVA = VA + 0x10000.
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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _move

_SYMBOLS = {
    "transfer": b"skylinevice_crenderer_key_transfer",
    "retire": b"skylinevice_crenderer_key_retire",
}
EXPORTS = tuple(_SYMBOLS.values())

TRANSFER = (0x06F6C49B, "e860e42ff9")  # call 0026A900 (copy builder)
TRANSFER_TARGET = 0x0026A900
RETIRE = (0x064DB8C8, "488b3d1946a305")  # mov rdi, [rip -> 0BF0FEE8]

# Stock state outside the windows that the native contract depends on.
ANCHORS = (
    (0x06F6C433, "488db42480020000"),  # lea rsi, dst record
    (0x06F6C43B, "488d9424b0010000"),  # lea rdx, src record
    (0x06F6C443, "488d0da63afa04"),  # lea rcx, 0BF0FEF0
    (0x06F6C44E, "488bb8d8ffffff"),  # rdi = renderer TLS context
    (0x06F6C455, "488b058c3afa04"),  # rax = [0BF0FEE8]
    (0x06F6C463, "c70600000000"),  # dst kind 0
    (0x06F6C469, "48894608"),  # dst obj
    (0x06F6C47D, "c70201000000"),  # src kind 1
    (0x06F6C487, "48c7421000240000"),  # src size 0x2400
    (0x06F6C48F, "48c74618ffffffff"),  # dst size -1
    (0x06F6C4A0, "c6057974fa0400"),  # resume: byte_BF13920 = 0
    (0x064DB8CF, "4885ff7410"),  # null test of the object
    (0x064DB8D4, "e8979e7bfa"),  # call 00C95770 (object destroy)
    (0x064DB8D9, "48c7050446a30500000000"),  # [0BF0FEE8] = 0
    (0x033126E8, "e8a3721bfe"),  # producer: call 014C9990 (prim_misc)
    (0x033126F8, "488905e9d7bf08"),  # producer publication to 0BF0FEE8
)


def _stock_call(t, target):
    # Entered by JMP: recreate the stock return address, then enter the callee.
    t.emit("50")
    t.rel("488d05", t.site + 5)
    t.emit("48870424")
    t.rel("e9", _pe(target))


def build_transfer(base, iats):
    site, window = TRANSFER
    t = _Thunk(base, _pe(site), window, iats)
    # Bridge (image, ctx, dst, src) from the stock (rdi, rsi, rdx).
    t.emit(_move("rcx", "rdx"))
    t.emit(_move("rdx", "rsi"))
    t.emit(_move("rsi", "rdi"))
    t.image()
    t.call("transfer")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume()  # native: the copy is recorded natively, rejoin 06F6C4A0
    t.at("stock")
    t.restore()
    _stock_call(t, TRANSFER_TARGET)
    return t.finish()


def build_retire(base, iats):
    site, window = RETIRE
    t = _Thunk(base, _pe(site), window, iats)
    t.image()
    t.call("retire")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay(3, 7)
    return t.finish()


def windows():
    return (TRANSFER, RETIRE) + ANCHORS


def install_crenderer_init(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for elf, raw in windows():
        expected = bytes.fromhex(raw)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected CRenderer init bytes at ELF {elf:#010x}")
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    for (site, window), build in ((TRANSFER, build_transfer), (RETIRE, build_retire)):
        base = scene_code_rva + len(scene_code)
        code = build(base, iats)
        app_retarget(_pe(site), window, base, b"\xe9")
        scene_code.extend(code)
    return 2
