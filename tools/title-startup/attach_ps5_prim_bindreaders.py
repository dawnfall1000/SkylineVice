"""Owner-qualified view retirement before the guest descriptor/free path."""

from attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_prim_bindreaders_retire",)
HAIR = 0x0647E4A7
NEAR = 0x062E1064
NEAR_CELL = 0x0BF68E80
WINDOWS = (
    (HAIR, "4c8b77084889fb"),  # first alias load, before any guest free
    (NEAR, "488b1d157ec805"),  # near-surface alias, before its guest free
)


def retire_thunk(base, elf, iat, original):
    th = _Thunk(base, _pe(elf), original, {"retire": iat})
    th.emit("4889fa")  # live RDI shell (ignored for the static near alias)
    th.image()
    th.emit(b"\xbe" + elf.to_bytes(4, "little"))
    th.call("retire")
    th.emit("85c0")
    th.rel("0f85", "reject")
    th.restore()
    # Reload the real publication after native retirement. Stock owns the
    # subsequent null tests, stores, other alias releases and root teardown.
    th.replay(3, 7) if elf == NEAR else th.replay()
    return th.finish()


def install_prim_bindreaders(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, original in WINDOWS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected primitive view-retirement window at ELF {elf:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    code, patches = bytearray(), []
    for elf, original in WINDOWS:
        base = scene_code_rva + len(scene_code) + len(code)
        code.extend(retire_thunk(base, elf, iat, original))
        patches.append((_pe(elf), original, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
