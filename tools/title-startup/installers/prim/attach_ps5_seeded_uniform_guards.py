"""Focused guards on every stock F-table reader that could consume the native stage-3 uniform.

The F table at ctx+0x5540 (8-byte buffer-address slots) is read by 26 clones
of the same descriptor-flush loop (found by scanning the ELF for
``[reg+idx*8+0x5540]`` loads followed by ``+0x18``; see
``target/handoff-r22-p2.md``). 0008EB34 is guarded by
``attach_ps5_seeded_uniform``; this module guards the other 25 with the same
export and op 2: a null or non-owner record replays stock, the native shell
stops (UD2) instead of a silent stock read of its null ``+0x18``.

0008EB20 (draw-indexed) and 0006F410 (draw-auto) are lowered natively by
``reader_draws`` (the stock body only runs for a non-native replay); the rest
are other flush emitters (state flush / compute / indirect variants) that
still read the F slot through stock code.
"""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

from installers.prim.attach_ps5_seeded_uniform import EXPORTS

# (ELF site, original 7 bytes, register holding the F slot's shell record)
SITES = (
    (sym("f_table_slot_descriptor_read_00012114"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_00015164"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_00020104"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_00052D38"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_0006C364"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_0006F424"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_00072504"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_00075674"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_0009E134"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_000A0E98"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_000A2F98"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_000B0968"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_000B68C8"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_000F5018"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_000F9E58"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_00124A98"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_00128504"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_00134EA8"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_001517C8"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_002E6FA8"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_003042A8"), "488d72184885d2", "rdx"),
    (sym("f_table_slot_descriptor_read_00B77651"), "4883c2184889d6", "rdx"),
    (sym("f_table_slot_descriptor_read_01208A4E"), "488d48184885c0", "rax"),
    (sym("f_table_slot_descriptor_read_01208D26"), "488d48184885c0", "rax"),
    (sym("f_table_slot_descriptor_read_01209658"), "488d48184885c0", "rax"),
)
GUARD_OP = "02000000"
# mov rsi, <reg> (SysV argument 2 of skylinevice_stage3_seeded_uniform).
_MOV_RSI = {"rdx": "4889d6", "rax": "4889c6"}


def guard_thunk(base, site, raw, register, iat):
    t = _Thunk(base, _pe(site), raw, {"seeded_uniform": iat})
    t.emit(_MOV_RSI[register])
    t.emit("ba" + GUARD_OP)
    t.emit("488b8c24000200004989e8")  # RCX = _SAVE pointer, R8 = guest RBP
    t.image()
    t.call("seeded_uniform")
    t.emit("85c0")
    t.rel("0f85", "reject")  # 0 = stock; anything else is a focused stop
    t.restore()
    t.replay()
    return t.finish()


def install_seeded_uniform_guards(scene_code, scene_rva, export_iat_rva, app_retarget, read_bytes):
    """Byte-check every window first, then append the thunks and retarget."""
    for site, raw, _ in SITES:
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected stage3 uniform F-reader bytes at ELF {site:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    code, patches = bytearray(), []
    for site, raw, register in SITES:
        base = scene_rva + len(scene_code) + len(code)
        code.extend(guard_thunk(base, site, raw, register, iat))
        patches.append((_pe(site), raw, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
