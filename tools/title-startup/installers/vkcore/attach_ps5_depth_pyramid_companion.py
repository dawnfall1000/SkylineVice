"""Checked depth-pyramid creation, retirement, and legacy binding guards."""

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

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_depth_pyramid_companion",
    "retire": b"skylinevice_retire_depth_pyramid_companion",
    "native": b"skylinevice_depth_pyramid_companion_native",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_depth_pyramid_companion(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}

    def install(site, original, emit):
        base = scene_code_rva + len(scene_code)
        thunk = _Thunk(base, _pe(site), original, iats)
        emit(thunk)
        code = thunk.finish()
        app_retarget(_pe(site), original, base, b"\xe9")
        scene_code.extend(code)

    def prepare(thunk):
        # Original RSI (name), RDX (old root) and RCX (description) stay live.
        # R8D = first original stack argument from the pre-hook RSP.
        thunk.emit("4c8b9c2400020000458b83d0000000")
        thunk.image()
        thunk.call("prepare")
        thunk.emit("83f801")
        thunk.rel("0f82", "stock")
        thunk.rel("0f87", "failed")
        thunk.restore()
        thunk.emit("4883c410")
        thunk.resume(0x01BC7BE3)
        thunk.at("failed")
        thunk.restore()
        thunk.emit("cd410f0b")
        thunk.at("stock")
        thunk.restore()
        thunk.emit("50")
        thunk.rel("488d05", _pe(0x01BC7B38))
        thunk.emit("48870424")
        thunk.rel("e9", _pe(0x01BC6540))

    def retire(thunk):
        thunk.image()
        thunk.call("retire")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.restore()
        thunk.replay(3, 7)

    def guard(thunk):
        thunk.test_mask("native", 1)
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, 7)

    def selected_whole_view(thunk):
        # RCX can still point to the other resource selected at 0131AAA5.
        thunk.rel("488d05", _pe(0x0B3EFCA0))
        thunk.emit("4839c1")
        thunk.rel("0f85", "stock")
        thunk.test_mask("native", 1)
        thunk.rel("0f85", "reject")
        thunk.at("stock")
        thunk.restore()
        thunk.replay()

    def fast_view(thunk):
        thunk.test_mask("native", 1)
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.emit("488b08")
        thunk.rel("488b05", _pe(0x0C14EF98))
        thunk.resume()

    def secondary_view(thunk):
        thunk.test_mask("native", 1)
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay()

    # Startup 029979DA and the matched settings callback 062FE5AC enter
    # the same producer. Both retain their original target extent getters.
    install(0x01BC7B33, "e808eaffff", prepare)
    install(0x064DE2A3, "488b3dee19f104", retire)
    install(0x0131AAB7, "488b094189c7", selected_whole_view)
    install(0x062D9A20, "488b08488b056e55e705", fast_view)
    install(0x062D9C12, "488b134981c5a8000000", secondary_view)

    for site, original in (
        (0x0021C5CA, "488b05cf361d0b"),
        (0x0021CC0A, "488b058f301d0b"),
        (0x01352691, "488b0500d6090a"),
        (0x01352F40, "488d0d69cd090a"),
        (0x013531E1, "488b05b8ca090a"),
        (0x0208158A, "488b0d0fe73609"),
        (0x024A0BA0, "488d05f9f0f408"),
        (0x024A30DD, "488d05bccbf408"),
        (0x02E35BDA, "488b05bfa05b08"),
        (0x036BB1D3, "488b05c64ad307"),
        (0x06448A2B, "488b0d6e72fa04"),
    ):
        install(site, original, guard)
