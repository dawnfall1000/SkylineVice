"""Context-free S1 access and projection entries; stock six-byte prologues."""

import struct

from installers.symbols import sym

PROLOGUE = "554889e54157"
CUTS = (
    ("RecordResourceAccessBookkeeping", b"skylinevice_declare_resource_access"),
    ("ProjectRendererResourceAccess", b"skylinevice_project_resource_access"),
    ("ProjectRendererResourceAccessVisitor", b"skylinevice_project_resource_visitor"),
    ("Row180HairGlobalBuffersStateCallbacks00220730", b"skylinevice_declare_resource_visitor"),
)
EXPORTS = tuple(export for _, export in CUTS)
PE_BIAS = 0x10000


def emit(base, iat):
    # RDI was the obsolete context/holder; use the actual image base. The other
    # arguments are already in their SysV places. Entry RSP is 8 mod 16 even on
    # a tail entry, so align before the SysV call. Leave the guest return intact.
    return (b"\x48\x8d\x3d" + struct.pack("<i", -base - 7)  # lea rdi,[rip+image]
            + bytes.fromhex("4883ec08ff15") + struct.pack("<i", iat - (base + 17))
            + bytes.fromhex("4883c40885c07501c30f0b"))  # return zero; native error -> UD2


def install_resource_access(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    entries = [(sym(symbol) + PE_BIAS, export_iat_rva(export)) for symbol, export in CUTS]
    for site, _ in entries:
        got = read_instructions(site, 6)
        if got != bytes.fromhex(PROLOGUE):
            raise ValueError(f"Unexpected resource-access entry bytes at RVA {site:#010x}: {got.hex()}")
    for site, iat in entries:
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit(base, iat))
        app_retarget(site, PROLOGUE, base, b"\xe9")
    return len(entries)
