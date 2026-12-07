"""Row-180 C08 builder: the scene-depth extent read at ELF 063288E0 (survey stop r8-1a), ELF VAs.

Evidence: target/handoff-survey-stop-r8-1a.md, re-derived by test_ps5_row180_c08_lanes.py.

`0BF1A428` is the scene depth publication. Since the native scene attachment owner (`0424_85FF` cut) the cell holds
the address of a `vk::ImageView` inside the native attachment, not an engine view object, so the stock sizing of the
key-8B006F fmt-0x29 transient,

    063288E0  mov rcx,[rax+8]; movzx eax,byte [rax+12h]; vmovd xmm0,[rcx+38h]     (13 bytes)
    063288ED  bextr eax,eax,esi(=401h); vpsrlw xmm0,xmm0,xmm1; vpmaxuw xmm0,xmm0,[rbx+80h]; [rbx+0B0h] = xmm0

dereferences a Rust field as a backing pointer (observed: [G+8] = 2, fault address 3Ah).

The thunk asks `skylinevice_row180_c08_depth_extent(rdi = G)`:
  0         not the live native scene depth owner -> the original 13 bytes are replayed (stock failure path kept)
  -1        bridge refusal                        -> focused ud2, every register restored
  otherwise `1<<40 | mip<<32 | height<<16 | width`  -> rcx = width|height<<16 (the dword stock loads), eax = mip<<1
            (the byte whose bits 1..4 `bextr` extracts), xmm0 = vmovd ecx, then resume at 063288ED.
RCX and RAX are dead after the window (RCX is reloaded at 063288F4, `bextr` overwrites EAX) and the window has no
rip-relative operand and no branch target inside it; every other register, the flags and all YMMs are restored.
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

SITE = sym("Row180C08LanesSite")
WINDOW = "488b48080fb64012c5f96e4138"  # mov rcx,[rax+8]; movzx eax,[rax+12h]; vmovd xmm0,[rcx+38h]
SYMBOLS = {"extent": b"skylinevice_row180_c08_depth_extent"}
EXPORTS = tuple(SYMBOLS.values())
SPILL_R11 = "4c8b9c2400020000"  # mov r11,[rsp+200h]  (saved register block, see attach_ps5_txd_views._SAVE)

# Check-only anchors: the load of the publication, the consumers of the window, and the keyed call it sizes.
ANCHORS = (
    (sym("Row180C08LanesAnchorsAnchor2"), "488b05631bbf05"),        # mov rax,[0BF1A428]
    (sym("Row180C08LanesAnchorsAnchor3"), "be01040000"),            # mov esi,401h
    (sym("Row180C08LanesAnchorsAnchor4"), "bf6f008b00"),            # mov edi,8B006Fh
    (sym("Row180C08LanesAnchorsAnchor5"), "c4e248f7c0"),            # bextr eax,eax,esi
    (sym("Row180C08LanesAnchorsAnchor6"), "31f6"),                  # xor esi,esi
    (sym("Row180C08LanesAnchorsAnchor7"), "c5f96ec8c5f9d1c1"),      # vmovd xmm1,eax; vpsrlw xmm0,xmm0,xmm1
    (sym("Row180C08LanesAnchorsAnchor8"), "c4e2793e8380000000"),    # vpmaxuw xmm0,xmm0,[rbx+80h]
    (sym("Row180C08LanesAnchorsAnchor9"), "c5f97e83b0000000"),      # vmovd [rbx+0B0h],xmm0
    (sym("Row180C08LanesAnchorsAnchor10"), "e8eedb89fb"),            # call 01BC6540 (key 8B006F)
    (sym("publish_scene_depth_view"), "4c893db71dce07"),        # mov [0BF1A428],r15  (stock publication of the scene depth view)
)


def depth_extent_thunk(base, iats):
    t = _Thunk(base, _pe(SITE), WINDOW, iats)
    t.emit(SPILL_R11)
    t.emit("498b7b40")      # rdi = saved RAX = [0BF1A428]
    t.call("extent")
    t.emit("4883f8ff")      # cmp rax,-1
    t.rel("0f84", "reject")
    t.emit("4885c0")        # test rax,rax
    t.rel("0f84", "stock")
    t.emit(SPILL_R11)
    t.emit("4889c1")        # mov rcx,rax
    t.emit("48c1e920")      # shr rcx,32
    t.emit("83e10f")        # and ecx,0Fh
    t.emit("01c9")          # add ecx,ecx             (bextr start bit 1: mip << 1)
    t.emit("49894b40")      # mov [r11+40h],rcx       (saved RAX)
    t.emit("89c0")          # mov eax,eax             (width | height << 16)
    t.emit("49894338")      # mov [r11+38h],rax       (saved RCX)
    t.restore()
    t.emit("c5f96ec1")      # vmovd xmm0,ecx
    t.resume()              # 063288ED
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def install_row180_c08_lanes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """All byte checks precede any emit. Returns the number of cuts."""
    for elf, raw in ((SITE, WINDOW),) + ANCHORS:
        expected = bytes.fromhex(raw)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected C08 lane bytes at ELF {elf:#010x}")
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    base = scene_code_rva + len(scene_code)
    code = depth_extent_thunk(base, iats)
    app_retarget(_pe(SITE), WINDOW, base, b"\xe9")
    scene_code.extend(code)
    return 1
