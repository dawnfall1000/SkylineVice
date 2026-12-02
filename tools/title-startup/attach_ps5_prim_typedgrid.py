"""Checked entry detours for the typed grid root and sampled-view companion.

No retail owners are admitted by the Rust module yet. The raw entry has more
families: only its shared dispatcher may opt in to this policy.
"""

from attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_prim_typedgrid_entry",)
ROOT = 0x025D58D0
RAW = 0x0135DB40
SAMPLED = 0x014CCAA0
PROLOGUE = "554889e541574156"
ENTRY_WINDOWS = ((ROOT, PROLOGUE), (SAMPLED, PROLOGUE))


def entry_thunk(base, site, resume, iat, original=PROLOGUE):
    """SysV (image, ELF entry, spill*); 0 stock, 1 owned, else focused stop."""
    t = _Thunk(base, resume - len(bytes.fromhex(original)), original, {"entry": iat})
    t.emit("488b942400020000")  # RDX = _SAVE spill pointer
    t.image()
    t.emit(b"\xbe" + site.to_bytes(4, "little"))
    t.call("entry")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")
    t.restore()
    t.emit("31c0c3")  # Native identity is in the host registry, no guest object.
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def install_prim_typedgrid(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    iat = export_iat_rva(EXPORTS[0])
    for elf, original in ENTRY_WINDOWS:
        if read_bytes(_pe(elf), len(bytes.fromhex(original))) != bytes.fromhex(original):
            raise ValueError(f"Unexpected typed-grid entry instructions at ELF {elf:#010x}")
    code, patches = bytearray(), []
    for elf, original in ENTRY_WINDOWS:
        address = scene_code_rva + len(scene_code) + len(code)
        rva = _pe(elf)
        code.extend(entry_thunk(address, elf, rva + len(bytes.fromhex(original)), iat, original))
        patches.append((rva, original, address, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
