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

* ``0x0840F780`` frame poll, keyboard lane: ``sceImeKeyboardOpen(254, {arg 0E063434, handler
  0840FB40})`` while the open-requested byte ``0E063435`` is set, ``sceImeUpdate(handler)`` every
  frame, ``sceImeKeyboardClose`` after a keyboard loss; the input shutdown closes once more. The
  handler translates each key event (HID usage at ``event+8``, modifier byte in bits 8..15 of the
  status at ``event+12``) into the Windows-VK key array ``0E063308`` that the engine's
  keyboard-and-mouse device ``0E063540`` diffs into its own key events. sv-input replays SDL3 key
  transitions (SDL scancodes are HID usages) through that handler from the update call.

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


from installers.symbols import sym
import struct

_PE_SHIFT = 0x10000


def _pe(elf):
    return elf + _PE_SHIFT


def _call(site, stub_elf):
    """Exact stock bytes of ``call <import stub>`` at ``site``."""
    return (b"\xe8" + struct.pack("<i", stub_elf - site - 5)).hex()


# import stub (ELF VA) -> (export key, export symbol)
STUBS = {
    sym("InputSitesSite17"): ("pad_init", b"sv_input_pad_init"),
    sym("InputSitesSite19"): ("pad_open", b"sv_input_pad_open"),
    sym("InputSitesSite21"): ("pad_read_state", b"sv_input_pad_read_state"),
    sym("InputSitesSite25"): ("pad_get_info", b"sv_input_pad_get_controller_information"),
    sym("InputSitesSite29"): ("pad_is_remote", b"sv_input_pad_is_remote"),
    sym("InputSitesSite33"): ("pad_close", b"sv_input_pad_close"),
    sym("InputSitesSite41"): ("pad_trigger_effect", b"sv_input_pad_set_trigger_effect"),
    sym("InputSitesSite43"): ("pad_vibration", b"sv_input_pad_set_vibration"),
    sym("InputSitesSite47"): ("pad_light_bar", b"sv_input_pad_set_light_bar"),
    sym("InputSitesSite49"): ("pad_reset_light_bar", b"sv_input_pad_reset_light_bar"),
    sym("InputSitesSite51"): ("pad_trigger_state", b"sv_input_pad_get_trigger_effect_state"),
    sym("InputSitesSite55"): ("user_init", b"sv_input_user_initialize"),
    sym("InputSitesSite57"): ("user_initial", b"sv_input_user_get_initial_user"),
    sym("InputSitesSite69"): ("user_list", b"sv_input_user_get_login_user_id_list"),
    sym("InputSitesSite71"): ("user_event", b"sv_input_user_get_event"),
    sym("InputImeKeyboardOpenStub"): ("ime_keyboard_open", b"sv_input_ime_keyboard_open"),
    sym("InputImeKeyboardCloseStub"): ("ime_keyboard_close", b"sv_input_ime_keyboard_close"),
    sym("InputImeUpdateStub"): ("ime_update", b"sv_input_ime_update"),
}
EXPORTS = tuple(symbol for _, symbol in STUBS.values())

# (call site ELF VA, import stub ELF VA, owning engine function)
SITES = (
    (sym("InputSitesSite16"), sym("InputSitesSite17"), "06F525F0"),
    (sym("call_scePadOpen_6f527e9"), sym("InputSitesSite19"), "06F525F0"),
    (sym("InputSitesSite20"), sym("InputSitesSite21"), "06F525F0"),
    (sym("InputSitesSite22"), sym("InputSitesSite21"), "084123B0"),
    (sym("InputSitesSite24"), sym("InputSitesSite25"), "06F525F0"),
    (sym("InputSitesSite26"), sym("InputSitesSite25"), "084123B0"),
    (sym("InputSitesSite28"), sym("InputSitesSite29"), "06F525F0"),
    (sym("InputSitesSite30"), sym("InputSitesSite29"), "084123B0"),
    (sym("InputSitesSite32"), sym("InputSitesSite33"), "06F54410"),
    (sym("InputSitesSite34"), sym("InputSitesSite33"), "06F54410"),
    (sym("InputSitesSite36"), sym("InputSitesSite33"), "06F54410"),
    (sym("InputSitesSite38"), sym("InputSitesSite33"), "06F54410"),
    (sym("InputSitesSite40"), sym("InputSitesSite41"), "084123B0"),
    (sym("InputSitesSite42"), sym("InputSitesSite43"), "084123B0"),
    (sym("InputSitesSite44"), sym("InputSitesSite43"), "008B8330"),
    (sym("InputSitesSite46"), sym("InputSitesSite47"), "084123B0"),
    (sym("InputSitesSite48"), sym("InputSitesSite49"), "01685C30"),
    (sym("InputSitesSite50"), sym("InputSitesSite51"), "084123B0"),
    (sym("InputSitesSite52"), sym("InputSitesSite51"), "084123B0"),
    (sym("call_sceUserServiceInitialize_419892e"), sym("InputSitesSite55"), "041987F0"),
    (sym("InputSitesSite56"), sym("InputSitesSite57"), "0352B280"),
    (sym("InputSitesSite58"), sym("InputSitesSite57"), "03F71D00"),
    (sym("InputSitesSite60"), sym("InputSitesSite57"), "041987F0"),
    (sym("InputSitesSite62"), sym("InputSitesSite57"), "06574290"),
    (sym("InputSitesSite64"), sym("InputSitesSite57"), "06F65AA0"),
    (sym("InputSitesSite66"), sym("InputSitesSite57"), "085C5880"),
    (sym("InputSitesSite68"), sym("InputSitesSite69"), "041987F0"),
    (sym("InputSitesSite70"), sym("InputSitesSite71"), "085AEF50"),
    (sym("call_sceImeUpdate_840f7db"), sym("InputImeUpdateStub"), "0840F780"),
    (sym("call_sceImeKeyboardOpen_840f951"), sym("InputImeKeyboardOpenStub"), "0840F780"),
    (sym("call_sceImeKeyboardClose_840f9cf"), sym("InputImeKeyboardCloseStub"), "0840F780"),
    (sym("call_sceImeKeyboardClose_6f54f5c"), sym("InputImeKeyboardCloseStub"), "06F54410"),
)
PATCHES = tuple((site, _call(site, stub), stub) for site, stub, _ in SITES)

# Engine anchors: the state machine this installer relies on and must not touch.
ANCHORS = (
    (sym("InputAnchorsAnchor72"), "488b05"),       # mov rax,[0E064D38]: connect callback pointer (+8 of the member pair)
    (sym("InputAnchorsSite73"), "55"),           # pad device class update prologue
    (sym("InputAnchorsSite74"), "55"),           # per-frame pad update (calls 084123B0 for the four pad objects)
    # keyboard handler: mov eax,[rsi]; lea ecx,[rax-0x101]; cmp ecx,2 (key down 257 / up 258 gate),
    # then movzx ecx, word [rsi+8] (HID usage). The native lane emits exactly this event layout.
    (sym("InputImeKeyboardHandler"), "8b068d88fffeffff83f9020f83090100000fb74e08"),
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
