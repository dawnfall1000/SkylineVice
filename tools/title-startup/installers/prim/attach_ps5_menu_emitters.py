"""Engine-side rectangle and direct-compute entry cuts (ELF VAs)."""

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

RECTANGLE = 0x00074A50
DISPATCH = 0x00920B80
DIRECT_AUTO = 0x0001F280
INSTANCED_INDEX = 0x00300190
ENTRIES = (RECTANGLE, DISPATCH, DIRECT_AUTO, INSTANCED_INDEX)
PROLOGUE = "554889e541574156"
WINDOWS = tuple((va, PROLOGUE) for va in ENTRIES)
ANCHORS = (
    (0x00074BB5, "e80646ef08"),           # instance count
    (0x00074BEE, "f7c1000000e0740f"),   # draw-enable gate
    (0x00074C00, "e82b45ef08"),           # non-indexed
    (0x00074DAB, "e85043ef08"),           # unresolved user-config write
    (0x00074DDB, "e86043ef08"),           # quad index path
    (0x00920C57, "458b8424a0e6010041f6c001750f"),  # compute-enable gate
    (0x00920C94, "e997826408"),           # stock dispatch tail jump
    (0x0001F394, "e817a81000"),           # direct auto state flush
    (0x0001F3E7, "e8449df408"),           # direct auto packet
    (0x0030027E, "e82d99e2ff"),           # indexed state flush
    (0x00300305, "e9368ec608"),           # indexed tail jump
)
EXPORTS = (b"skylinevice_menu_emit",)


def entry_thunk(base, entry, iat):
    t = _Thunk(base, _pe(entry), PROLOGUE, {"emit": iat})
    t.emit("4c8b9c2400020000")  # r11 = spill block
    t.emit("498b5320")          # rdx = ctx (rdi)
    t.emit("498b4b28")          # rcx = a (rsi)
    t.emit("4d8b4330")          # r8  = b (rdx)
    t.emit("4d8b4b38")          # r9  = c (rcx)
    t.emit(b"\xbe" + entry.to_bytes(4, "little"))
    t.image()
    t.emit("4883ec10")          # aligned stack argument area, separate from YMM spill
    t.emit("4d8b4318")          # r8 = guest r8 (temporary; reload b below)
    t.emit("4c890424")          # arg 7 = guest r8
    t.emit("4d8b4330")          # r8 = b
    t.call("emit")
    t.emit("4883c410")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("native")
    t.restore()
    t.emit("c3")                # void producer; return to untouched caller
    return t.finish()


def install_menu_emitters(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, raw in WINDOWS + ANCHORS:
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"unexpected menu emitter bytes at ELF {elf:#010x}")
    code, patches = bytearray(), []
    iat = export_iat_rva(EXPORTS[0])
    for entry in ENTRIES:
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(entry_thunk(address, entry, iat))
        patches.append((_pe(entry), PROLOGUE, address, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
