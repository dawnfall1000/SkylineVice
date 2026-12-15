"""C0 release followed by a pending-word clear at a direct 0092E0D0 call."""

from installers.prim.attach_ps5_slot_ref_continuations import Asm, _SAVE, _RESTORE, _mov, _pe
from installers.symbols import sym


EXPORTS = (b"skylinevice_finalize_texture_slot",)
_CALLEE_SAVED = frozenset(("rbx", "rbp", "r12", "r13", "r14", "r15"))


def emit_finalize(base, site, ctx, slot, store_len, iat):
    """Enter by JMP at ELF site. Only a handled result skips the caller's store."""
    if ctx not in _CALLEE_SAVED or slot not in _CALLEE_SAVED or not 1 <= store_len <= 15:
        raise ValueError(f"invalid C0 pending store at {site:08X}: {ctx}/{slot}, length {store_len}")
    a = Asm(base)
    # _SAVE preserves the red zone, flags, volatile GPRs, MXCSR and YMMs.
    # Its scratch registers are R11 and RSP. Aligning down to 32 bytes and
    # reserving 0x220 bytes leaves RSP aligned for the SysV call.
    a.emit(_SAVE)
    # RDI, RSI and RDX still hold the leaf arguments. Pass the independently
    # decoded address operands so the owner can verify the pending-word alias.
    a.emit(_mov("rcx", ctx))
    a.emit(_mov("r8", slot))
    a.emit("c5f877")  # vzeroupper
    a.rel("ff15", iat)
    a.emit("83f801")  # cmp eax, 1
    a.rel("0f85", "stock")
    a.emit(_RESTORE)
    a.emit("b800000000")  # mov eax, 0 without changing restored flags
    a.rel("e9", _pe(site + 5 + store_len))
    a.at("stock")
    a.emit(_RESTORE)
    a.rel("e8", _pe(sym("ReplaceLegacyTextureSlotRefAndRelease")))
    a.rel("e9", _pe(site + 5))
    return a.finish()


def pending_registers(code):
    """Decode only MOV word [saved_base + saved_index*2 + 6200h],0."""
    if len(code) != 11 or code[:1] != b"\x66" or code[1] not in (0x41, 0x42, 0x43):
        return None
    if code[2:4] != b"\xc7\x84" or code[4] >> 6 != 1 or code[5:] != bytes.fromhex("006200000000"):
        return None
    regs = {3: "rbx", 12: "r12", 13: "r13", 14: "r14", 15: "r15"}
    base = regs.get((code[4] & 7) + ((code[1] & 1) << 3))
    index = regs.get(((code[4] >> 3) & 7) + ((code[1] & 2) << 2))
    return (base, index) if base and index and base != index else None


def install_texture_slot_finalize(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    import csv
    import struct
    from installers.prim.attach_ps5_slot_ref_continuations import _SV_ROOT, ENTRY_CUT_BODIES, _in_cut_body

    leaf = sym("ReplaceLegacyTextureSlotRefAndRelease")
    iat = export_iat_rva(EXPORTS[0])
    inventory = _SV_ROOT / "docs/engine/renderer-boundary/boundary_edges.tsv"
    installed = []
    with inventory.open(encoding="utf-8", newline="") as src:
        for edge in csv.DictReader(src, delimiter="\t"):
            if edge["kind"] != "call" or int(edge["callee"], 16) != leaf:
                continue
            # The argument hint narrows the search only. The runtime compares
            # both effective address operands and the actual old and new refs.
            if "rdx=xor edx, edx" not in edge["arg_setup_at_site"]:
                continue
            site = int(edge["call_site"], 16)
            if _in_cut_body(site, read_instructions, ENTRY_CUT_BODIES):
                continue
            original = b"\xe8" + struct.pack("<i", leaf - site - 5)
            window = read_instructions(_pe(site), 16)
            if window[:5] != original:
                continue  # another producer already owns the call
            regs = pending_registers(window[5:])
            if regs is None:
                continue
            base = scene_code_rva + len(scene_code)
            scene_code.extend(emit_finalize(base, site, *regs, 11, iat))
            # Leave the pending store intact for stock replay and branch entries.
            app_retarget(_pe(site), original.hex(), base, b"\xe9")
            installed.append(site)
    return installed
