"""Native effect for the drawable shader-instance placement ``0854A590`` (ELF VAs).

``PlaceRetailDrawableBase 00AA7C90`` calls ``0854A590(instance, resource_map)`` once per shader of
the drawable's shader group (``00AA94E0``, return ``00AA94E5``). The placement looks the
instance's effect key ``[instance+0]`` up in the published-effect set ``E3F2000``; zero key, empty
set and miss all reach::

    0854A69A  48 8b 0d 27 ac ea 05   mov rcx, [g_StandardRdpBaseEffect 0E3F52C8]
    0854A6A1  49 89 4d 00            mov [r13+0], rcx
    0854A6A5  48 85 c9               test rcx, rcx
    0854A6A8  75 06                  jnz 0854A6B0
    0854A6AA  cd 41                  int 41h

The native full FXDB never fills ``E3F2000`` and skips the only ``0E3F52C8`` writer (``0654DBAD``),
so every placement lands here with a null default. The former ArenaSite116 guard trapped
unconditionally there once ``skylinevice_full_fxdb_standard_rdp_native`` was set (r77v stop: sky dome
drawable, key ``0xBD37F63E`` = ``sky_system``).

This installer owns that instruction (the ArenaSite116 block in attach_ps5_arena.py is removed):

* native byte clear: replay the original load (stock).
* native byte set: ``skylinevice_shader_instance_effect(image, r13, [rbp+8])`` returns the CPU effect
  object the effect registry serves for the key (``standard_rdp_base`` for key 0). RCX = object,
  RAX (the ``'meta'`` tag compared at ``0854A6BB``), R11 (resource map) and flags are restored, and
  the stock store at ``0854A6A1`` publishes it. Zero (unknown key, refused tables, unknown caller)
  takes the focused ``UD2`` after the owner logged the key and caller.

Second cut, the reinterpreted texture view inside ``01404490`` (called only from the three
parameter loops of ``0854A590``)::

    0140455B  e8 30 5f 7c 00   call CreateSampledTextureView (01BCA490); returns to 01404560

``skylinevice_shader_instance_view_guard(image, r12, rsi, [rbp+8])`` answers 0 for a texfamily backing
(its return-admitted ``01BCA490`` arm) or a stock texture, and nonzero for a texture whose default
view carries a native TXD token (no native owner for a second view of a TXD image): focused ``UD2``.
On 0 the thunk enters ``01BCA490`` with the original return word ``01404560`` on the stack so the
return-gated texfamily admission still sees the stock caller.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EFFECT_EXPORT = b"skylinevice_shader_instance_effect"
VIEW_EXPORT = b"skylinevice_shader_instance_view_guard"
EXPORTS = (EFFECT_EXPORT, VIEW_EXPORT)
# Exported data byte set by the full-FXDB default-effect owner (already in the import table).
NATIVE_BYTE = b"skylinevice_full_fxdb_standard_rdp_native"

FALLBACK = sym("ShaderInstanceDefaultEffectFallback")      # 0854A69A
FALLBACK_STOCK = "488b0d27acea05"                           # mov rcx, [0E3F52C8]
VIEW_CALL = sym("ShaderInstanceSampledViewCall")            # 0140455B
VIEW_CALL_STOCK = "e8305f7c00"                              # call 01BCA490
VIEW_TARGET = sym("PrimTexfamilyEntriesSite3")              # 01BCA490 CreateSampledTextureView

# Whole-instruction context the thunks rely on (registers live at each cut).
ANCHORS = (
    (sym("PlaceRetailDrawableShaderInstance"), "554889e54157415641554154534883e4"),  # rbp frame
    (sym("PlaceRetailDrawableShaderInstance") + 0x22, "4989f3"),        # 0854A5B2 mov r11, rsi
    (sym("PlaceRetailDrawableShaderInstance") + 0x25, "4989fd"),        # 0854A5B5 mov r13, rdi
    (sym("PlaceRetailDrawableShaderInstance") + 0x35, "8b4704"),        # 0854A5C5 mov eax, [rdi+4]
    (FALLBACK + 7, "49894d004885c97506cd41498b4d00"),                   # store, test, INT 41
    (FALLBACK + 0x16, "488b09"),                                        # 0854A6B0 mov rcx, [rcx]
    (FALLBACK + 0x21, "3d6174656d"),                                    # 0854A6BB cmp eax, 'meta'
    (sym("ShaderInstancePlacementReturn") - 5, "e8ab10aa07"),           # 00AA94E0 call 0854A590
    (sym("ResolveShaderInstanceTextureParameterView"), "554889e54157"),  # rbp frame
    (VIEW_CALL - 0x1B, "4c89e7"),                                       # 01404540 mov rdi, r12
    (VIEW_CALL - 0x1F, "488d75b0"),                                     # 0140453C lea rsi, [rbp-50h]
    (sym("ShaderInstanceViewReturnA") - 5, "e82494ebf8"),               # 0854B067 call 01404490
    (sym("ShaderInstanceViewReturnB") - 5, "e8d793ebf8"),               # 0854B0B4 call 01404490
    (sym("ShaderInstanceViewReturnC") - 5, "e8e38cebf8"),               # 0854B7A8 call 01404490
)
WINDOWS = ((FALLBACK, FALLBACK_STOCK), (VIEW_CALL, VIEW_CALL_STOCK)) + ANCHORS


def install_shader_instance(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Two checked detours; the Rust owner decides, refusals take the thunk's focused UD2."""
    for elf, stock in WINDOWS:
        raw = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected shader instance bytes at ELF {elf:#010x}")
    assert VIEW_CALL + 5 + int.from_bytes(bytes.fromhex(VIEW_CALL_STOCK)[1:], "little", signed=True) == VIEW_TARGET

    # 0854A69A: effect selection.
    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(FALLBACK), FALLBACK_STOCK,
               {"effect": export_iat_rva(EFFECT_EXPORT), "native": export_iat_rva(NATIVE_BYTE)})
    t.rel("488b05", t.iats["native"])   # rax = &skylinevice_full_fxdb_standard_rdp_native
    t.emit("803800")                    # cmp byte [rax], 0
    t.rel("0f84", "stock")
    t.image()                           # rdi = image
    t.emit("4c89ee")                    # rsi = r13 (instance)
    t.emit("488b5508")                  # rdx = [rbp+8] (placement return word)
    t.call("effect")
    t.emit("4885c0")
    t.rel("0f84", "reject")             # 0: refused (logged) -> focused UD2
    t.emit("4c8b9c2400020000")          # r11 = spill pointer
    t.emit("49894338")                  # saved RCX = CPU effect object
    t.restore()                         # RAX ('meta' tag), R11 (resource map), flags intact
    t.resume()                          # 0854A6A1 mov [r13+0], rcx
    t.at("stock")
    t.restore()
    t.replay(3, 7)                      # original rip-relative load, then 0854A6A1
    scene_code.extend(t.finish())
    app_retarget(_pe(FALLBACK), FALLBACK_STOCK, base, b"\xe9")

    # 0140455B: reinterpreted view of the parameter texture.
    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(VIEW_CALL), VIEW_CALL_STOCK, {"view": export_iat_rva(VIEW_EXPORT)})
    t.image()                           # rdi = image
    t.emit("4c89e6")                    # rsi = r12 (texture)
    t.emit("4c8b9c2400020000")          # r11 = spill pointer
    t.emit("498b5328")                  # rdx = saved RSI (request)
    t.emit("488b4d08")                  # rcx = [rbp+8] (01404490 return word)
    t.call("view")
    t.emit("85c0")
    t.rel("0f85", "reject")             # nonzero: refused (logged) -> focused UD2
    t.restore()
    t.emit("488d6424f8")                # lea rsp, [rsp-8]
    t.emit("50")                        # push rax
    t.rel("488d05", _pe(VIEW_CALL) + 5)  # rax = original return word 01404560
    t.emit("4889442408")                # [rsp+8] = return word
    t.emit("58")                        # pop rax
    t.rel("e9", _pe(VIEW_TARGET))       # enter 01BCA490 as the original call did
    scene_code.extend(t.finish())
    app_retarget(_pe(VIEW_CALL), VIEW_CALL_STOCK, base, b"\xe9")
