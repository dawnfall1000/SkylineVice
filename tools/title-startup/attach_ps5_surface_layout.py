"""Optional scalar detour only. Keep the retail builder and all validation."""

from attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_surface_select_mode",)
ENTRY = (0x002198C1, "b909000000410fb7570b")
CONTINUE = 0x002198DE
ANCHORS = (
    (0x00219770, "554889e5415741564154534881ec9003"),
    (0x002198CB, "0fbae20c720d410fb64f0881f9ff0000007450"),
    (CONTINUE, "488dbd50fcffff4889de894b30c5f9efc0c5fe7f4714c5fe7f07e8c3c3d00885c07513488dbd88fcffff488db550fcffffe8cc551201498b0424"),
    (0x0021992E, "85c07449b91800000041f6c64075a14489f1be0b01000083e120c4e248f7d2c1e90509cab91b0000007585b90500000083f8030f8477ffffff31c04584f60f99c08d0c8501000000e963ffffff31c9e95cffffff"),
)


def install_surface_layout(scene_code, scene_code_rva, export_iat_rva,
                           app_retarget, read_instructions):
    for elf, stock in (ENTRY, *ANCHORS):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected surface description at ELF {elf:#010x}")
    elf, stock = ENTRY
    target = scene_code_rva + len(scene_code)
    t = _Thunk(target, _pe(elf), stock, {"select": export_iat_rva(EXPORTS[0])})
    t.emit("4c89ff410fb6f6")  # RDI=record (R15), ESI=zero-extended R14B
    t.call("select")
    t.emit("4c8b9c240002000049894338")  # restored RCX is continuation's mode
    t.restore()
    t.resume(CONTINUE)
    app_retarget(_pe(elf), stock, target, b"\xe9")
    scene_code.extend(t.finish())
