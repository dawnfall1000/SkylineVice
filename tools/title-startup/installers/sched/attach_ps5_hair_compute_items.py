"""bc-hair: native owners of the scheduled compute items of the hair key-bank transfer callback.

Stock builds every item in the renderer context ([fs:0]-0x28, null natively) before
RecordScheduledItemComputeDispatch 00920B80. Each entry below is replaced whole by an arena
export that fills the lane's native compute-item record (arena vkcore/startup_compute_item.rs)
and dispatches through the generic owner (startup_compute_items.rs):

  08542770  item select + dispatch (08542A00 flag declarations)   skylinevice_item_select_dispatch
  082043C0  VFX triangle clip item                                skylinevice_item_triangle_clip
  085425C0  item bind block                                       skylinevice_item_bind_targets
  001537B0 / 00855100  CN-C scalar args (null ctx only)           skylinevice_item_scalar_args
  02499A20 @0249A05D  per-mip context half of the hair mip item   skylinevice_hair_mip_item_region

Entries 08542770/082043C0/085425C0 never touch the context argument (there is none): light
thunks (image in a free argument register, aligned SysV call, UD2 on status 2) like bc-targets.
The scalar writers take ctx in rdi: a live context replays the stock body, null runs native.
The 02499A20 region cut keeps the stock CPU prologue of each mip iteration and replaces the
context half (0249A05D..0249A433, resume 0249A434); r15 (the loaded ctx) != 0 replays stock.
No window sits on a converter TLS shim (mov reg, fs:[0]).
"""
from pathlib import Path as _P
import sys as _sys
_START = next(p / "tools/title-startup" for p in _P(__file__).resolve().parents
              if (p / "tools/title-startup/installers").is_dir())
if str(_START) not in _sys.path:
    _sys.path.insert(0, str(_START))

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _Light

EXPORTS = (
    b"skylinevice_item_select_dispatch",
    b"skylinevice_item_triangle_clip",
    b"skylinevice_item_bind_targets",
    b"skylinevice_item_scalar_args",
    b"skylinevice_hair_mip_item_region",
)
ENTRY = "554889e54157"  # push rbp; mov rbp,rsp; push r15
# symbol, whole-instruction stock window, export, `lea <image reg>,[rip]` opcode.
LIGHT = (
    ("HairComputeItemSelectEntry", ENTRY, EXPORTS[0], "4c8d0d"),         # r9  (6th argument)
    ("HairComputeItemTriangleClipEntry", ENTRY, EXPORTS[1], "488d0d"),   # rcx (4th argument)
    ("HairComputeItemBindEntry", ENTRY, EXPORTS[2], "488d35"),           # rsi (2nd argument)
)
SCALAR = ("HairComputeScalarArgsEntry", "HairComputeAcbScalarArgsEntry")
REGION = "HairMipItemRegion"
REGION_ORIGINAL = "4b8b04f4488b5008"
REGION_END = "HairMipItemRegionEnd"
REGION_END_BYTES = "488b7b38448b4318"


def light_thunk(base, lea, iat):
    t = _Light(base)
    t.rel(lea, 0)
    t.raw("4883ec08")  # SysV entry rsp%16 == 8 -> aligned for the call
    t.rel("ff15", iat)
    t.raw("4883c40883f80275020f0bc3")  # restore rsp; cmp eax,2; jne ret; ud2; ret
    return t.code


def scalar_thunk(base, entry, iat):
    t = _Thunk(base, _pe(entry), ENTRY, {"scalar": iat})
    t.rel("4c8d05", 0)               # r8 = image (ctx rdi, values rsi, count edx, base ecx intact)
    t.call("scalar")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()                       # live context: stock body
    t.at("native")
    t.emit("4c8b9c2400020000")       # r11 = spill block
    t.emit("49c7434000000000")       # saved rax = 0 (unused by every caller)
    t.restore()
    t.emit("c3")
    return t.finish()


def region_thunk(base, iat):
    t = _Thunk(base, _pe(sym(REGION)), REGION_ORIGINAL, {"region": iat})
    t.emit("4d85ff")                 # test r15, r15 (ctx loaded at 0249A031)
    t.rel("0f85", "stock")
    t.emit("4889df")                 # rdi = rbx (the stock frame)
    t.emit("4c89f6")                 # rsi = r14 (mip index)
    t.rel("488d15", 0)               # rdx = image
    t.call("region")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.rel("e9", _pe(sym(REGION_END)))
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def install_hair_compute_items(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for symbol, original, _, _ in LIGHT:
        va = sym(symbol)
        if read_instructions(_pe(va), len(original) // 2) != bytes.fromhex(original):
            raise ValueError(f"Unexpected hair compute-item entry bytes at ELF {va:#010x}")
    for symbol in SCALAR:
        va = sym(symbol)
        if read_instructions(_pe(va), 6) != bytes.fromhex(ENTRY):
            raise ValueError(f"Unexpected scalar-args entry bytes at ELF {va:#010x}")
    for symbol, original in ((REGION, REGION_ORIGINAL), (REGION_END, REGION_END_BYTES)):
        va = sym(symbol)
        if read_instructions(_pe(va), len(original) // 2) != bytes.fromhex(original):
            raise ValueError(f"Unexpected hair mip-item bytes at ELF {va:#010x}")
    count = 0
    for symbol, original, export, lea in LIGHT:
        code = light_thunk(scene_code_rva + len(scene_code), lea, export_iat_rva(export))
        app_retarget(_pe(sym(symbol)), original, scene_code_rva + len(scene_code), b"\xe9")
        scene_code.extend(code)
        count += 1
    for symbol in SCALAR:
        base = scene_code_rva + len(scene_code)
        code = scalar_thunk(base, sym(symbol), export_iat_rva(EXPORTS[3]))
        app_retarget(_pe(sym(symbol)), ENTRY, base, b"\xe9")
        scene_code.extend(code)
        count += 1
    base = scene_code_rva + len(scene_code)
    code = region_thunk(base, export_iat_rva(EXPORTS[4]))
    app_retarget(_pe(sym(REGION)), REGION_ORIGINAL, base, b"\xe9")
    scene_code.extend(code)
    return count + 1
