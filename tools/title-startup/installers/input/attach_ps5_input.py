"""Engine input boundary: the retail pad layer and its user-service feed on sv-input.

The stock title talks to the console through 15 imports (``scePad*`` and four
``sceUserService*`` calls). Every title call site is a plain ``E8 rel32`` call to the import stub
with SysV arguments in registers, issued by one of four engine functions:

* ``0x06F525F0`` RunRetailModeTwoStartupStreaming (mode 2): ``scePadInit``, per-slot ``scePadOpen``
  (user ids from the login table ``0x0AB211C0``; ``<= 0`` means "no pad"), first ``scePadReadState``,
  ``scePadGetControllerInformation``, ``scePadIsRemoteController``.
* ``0x084123B0`` pad device class update (once per frame per pad object, from ``0x0840F780``):
  ``scePadReadState``, controller information, remote flag, trigger effect state, light bar,
  trigger effect, vibration. It owns the engine's own connect/disconnect transition (the one-shot
  connect callback ``[0E064D30]`` fires when ``[pad+0x28]`` is clear and a read reports the connected
  byte; the disconnect callback fires from the failed or unconnected branch).
* ``0x06F54410`` pad shutdown (four ``scePadClose``), ``0x008B8330`` direct vibration,
  ``0x01685C30`` light bar reset.
* ``0x041987F0`` engine entry: ``sceUserServiceInitialize``, ``GetInitialUser``, ``GetLoginUserIdList``
  (stored into ``0x0AB211C0``), the user event pump ``0x085AEF50`` (``sceUserServiceGetEvent`` every
  30 ms, login type 0 and logout type 1 queued as engine events 3 and 4) and five more
  ``GetInitialUser`` callers.

Replacement boundary: only the console half. Each call is retargeted to a six-byte tail jump through
the arena export table; arguments and results keep the console layout (``ScePadData``,
``ScePadControllerInformation`` and so on), so the engine state machine, its connection
transition, edge detection, mapping tables, haptics scheduling and the user queue run unchanged.
Because the title tail-jumps into native code at the call instruction, no register save is needed
(the exports follow SysV like the import stubs they replace).

The exports implement ABI v2 of ``target/input-native-abi.md``.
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


import struct

_PE_SHIFT = 0x10000


def _pe(elf):
    return elf + _PE_SHIFT


def _call(site, stub_elf):
    """Exact stock bytes of ``call <import stub>`` at ``site``."""
    return (b"\xe8" + struct.pack("<i", stub_elf - site - 5)).hex()


# import stub (ELF VA) -> (export key, export symbol)
STUBS = {
    0x08F67370: ("pad_init", b"sv_input_pad_init"),
    0x08F67380: ("pad_open", b"sv_input_pad_open"),
    0x08F67390: ("pad_read_state", b"sv_input_pad_read_state"),
    0x08F673A0: ("pad_get_info", b"sv_input_pad_get_controller_information"),
    0x08F673B0: ("pad_is_remote", b"sv_input_pad_is_remote"),
    0x08F673C0: ("pad_close", b"sv_input_pad_close"),
    0x08F673D0: ("pad_trigger_effect", b"sv_input_pad_set_trigger_effect"),
    0x08F673E0: ("pad_vibration", b"sv_input_pad_set_vibration"),
    0x08F673F0: ("pad_light_bar", b"sv_input_pad_set_light_bar"),
    0x08F67400: ("pad_reset_light_bar", b"sv_input_pad_reset_light_bar"),
    0x08F67410: ("pad_trigger_state", b"sv_input_pad_get_trigger_effect_state"),
    0x08F67050: ("user_init", b"sv_input_user_initialize"),
    0x08F66A40: ("user_initial", b"sv_input_user_get_initial_user"),
    0x08F67060: ("user_list", b"sv_input_user_get_login_user_id_list"),
    0x08F68440: ("user_event", b"sv_input_user_get_event"),
}
EXPORTS = tuple(symbol for _, symbol in STUBS.values())

# (call site ELF VA, import stub ELF VA, owning engine function)
SITES = (
    (0x06F52773, 0x08F67370, "06F525F0"),
    (0x06F527E9, 0x08F67380, "06F525F0"),
    (0x06F52802, 0x08F67390, "06F525F0"),
    (0x084123FD, 0x08F67390, "084123B0"),
    (0x06F5285C, 0x08F673A0, "06F525F0"),
    (0x084125F5, 0x08F673A0, "084123B0"),
    (0x06F5286B, 0x08F673B0, "06F525F0"),
    (0x0841260B, 0x08F673B0, "084123B0"),
    (0x06F545D1, 0x08F673C0, "06F54410"),
    (0x06F545E8, 0x08F673C0, "06F54410"),
    (0x06F545FF, 0x08F673C0, "06F54410"),
    (0x06F54616, 0x08F673C0, "06F54410"),
    (0x08412F02, 0x08F673D0, "084123B0"),
    (0x08412FF8, 0x08F673E0, "084123B0"),
    (0x008B8356, 0x08F673E0, "008B8330"),
    (0x08412EE0, 0x08F673F0, "084123B0"),
    (0x01685FB1, 0x08F67400, "01685C30"),
    (0x08412885, 0x08F67410, "084123B0"),
    (0x08412893, 0x08F67410, "084123B0"),
    (0x0419892E, 0x08F67050, "041987F0"),
    (0x0352B2A2, 0x08F66A40, "0352B280"),
    (0x03F71DEA, 0x08F66A40, "03F71D00"),
    (0x0419893A, 0x08F66A40, "041987F0"),
    (0x065742CA, 0x08F66A40, "06574290"),
    (0x06F65B83, 0x08F66A40, "06F65AA0"),
    (0x085C5938, 0x08F66A40, "085C5880"),
    (0x0419894F, 0x08F67060, "041987F0"),
    (0x085AEFD2, 0x08F68440, "085AEF50"),
)
PATCHES = tuple((site, _call(site, stub), stub) for site, stub, _ in SITES)

# Engine anchors: the state machine this installer relies on and must not touch.
ANCHORS = (
    (0x08412415, "488b05"),       # mov rax,[0E064D38]: connect callback pointer (+8 of the member pair)
    (0x084123B0, "55"),           # pad device class update prologue
    (0x0840F780, "55"),           # per-frame pad update (calls 084123B0 for the four pad objects)
)

_JMP_IAT = bytes.fromhex("ff25")  # jmp qword ptr [rip+disp32]


def install_input(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append one tail-jump stub per import and retarget every checked call site."""
    for site, stock in ANCHORS:
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected input anchor bytes at ELF {site:#010x}")
    for site, stock, _ in PATCHES:
        if read_instructions(_pe(site), 5) != bytes.fromhex(stock):
            raise ValueError(f"Unexpected input call bytes at ELF {site:#010x}")

    fragment, entries = bytearray(), {}
    for stub, (key, symbol) in STUBS.items():
        entry = scene_code_rva + len(scene_code) + len(fragment)
        entries[stub] = entry
        iat = export_iat_rva(symbol)
        fragment.extend(_JMP_IAT)
        fragment.extend(struct.pack("<i", iat - (entry + 6)))
        fragment.extend(b"\xcc\xcc")  # keep every stub 8 bytes
    for site, stock, stub in PATCHES:
        app_retarget(_pe(site), stock, entries[stub], b"\xe8")
    scene_code.extend(fragment)
    return entries
