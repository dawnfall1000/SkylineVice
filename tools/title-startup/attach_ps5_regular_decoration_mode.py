"""Install the two regular decoration renderer-mode bridges."""

from attach_ps5_row181_mirror import _Thunk
from attach_ps5_txd_views import _RESTORE, _SAVE, _move


EXPORT = b"skylinevice_select_regular_decoration_mode"
EXPORTS = (EXPORT,)
_PE = 0x10000
_REGULAR_RETURN = 0x0113C969
_CALLS = ((0x02BB3CD4, "e8471464fe"), (0x02BB791B, "e800d863fe"))


def install_regular_decoration_mode(
    scene_code, scene_code_rva, export_iat_rva, app_retarget
):
    """Append byte-checked thunks alongside the independent dispatcher guards."""
    iat = export_iat_rva(EXPORT)
    for site, opcode in _CALLS:
        thunk = _Thunk(scene_code_rva + len(scene_code))
        thunk.code.extend(_SAVE)
        thunk.rel("488d05", _REGULAR_RETURN + _PE)
        thunk.raw("48394508")  # cmp [rbp+8],rax
        stock = [thunk.branch("0f85")]

        thunk.code.extend(_move("rdx", "rsi"))
        thunk.code.extend(_move("rsi", "rdi"))
        thunk.code.extend(_move("rcx", "r12"))
        thunk.rel("488d3d", 0)  # Mapped PE base.
        thunk.rel("ff15", iat)
        thunk.raw("85c0")
        stock.append(thunk.branch("0f84"))
        thunk.raw("83f801")
        success = thunk.branch("0f84")
        thunk.raw("0f0b")

        thunk.bind([success])
        thunk.code.extend(_RESTORE)
        thunk.rel("e9", site + _PE + 5)
        thunk.bind(stock)
        thunk.code.extend(_RESTORE)
        thunk.stock_call(site, bytes.fromhex(opcode))

        app_retarget(site + _PE, opcode, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)
