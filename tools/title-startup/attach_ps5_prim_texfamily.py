"""Entry hooks for the texfamily image-resource primitive owner.

One native owner (arena-host/src/startup_prim_texfamily.rs) serves every caller of the seven
engine entries below. Six prologues start `push rbp; mov rbp,rsp; push r15` (554889e54157,
six position-independent bytes), so the hook is a 5-byte JMP plus one NOP; the stock replay
re-executes the window and rejoins after it with the original live-ins.

Native status (EAX): 0 STOCK (replay original), 1 DONE (RAX already in the saved frame -> `ret`),
anything else REJECT (focused UD2).
"""

from attach_ps5_row188_189 import _Thunk, _pe

EXPORT = b"skylinevice_prim_texfamily"
EXPORTS = (EXPORT,)

_HEAD = "554889e54157"

# (patch site ELF VA, `which` selector in startup_prim_texfamily.rs, stock window, unwind for
# `ret`, role). 01BCBCD0 is hooked at entry+8 (push r13/r12/rbx): the first eight bytes
# stay stock because attach_ps5_row180_ph_g5.py anchors them. There the frame holds the three
# pushes `push rbp; push r15; push r14`, which DONE pops before returning.
ENTRIES = (
    (0x01BC6540, 0, _HEAD, "", "render-target root (key==0 immediate arm)"),
    (0x01BCA490, 1, _HEAD, "", "sampled texture view of a backing"),
    (0x01BCA250, 2, _HEAD, "", "depth view of a backing"),
    (0x01BCB3A0, 3, _HEAD, "", "per-backing resource-state block"),
    (0x01BC71C0, 4, _HEAD, "", "auxiliary colour-target view"),
    (0x01BCBCD8, 5, "4155415453", "415e415f5d", "texture backing constructor (entry+8)"),
    (0x01BC7E10, 6, _HEAD, "", "colour-target backing constructor"),
)


def install_prim_texfamily(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append thunks after verifying each entry window against the stock bytes."""
    for elf, _, window, _, _ in ENTRIES:
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected texfamily entry bytes at ELF {elf:#010x}")
    iats = {"native": export_iat_rva(EXPORT)}
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []
    for elf, which, window, unwind, _ in ENTRIES:
        site, entry = _pe(elf), base + len(fragment)
        thunk = _Thunk(entry, site, window, iats)
        patches.append((site, window, entry, b"\xe9"))
        thunk.image()                        # RDI = image base
        thunk.emit("488bb42400020000")       # RSI = saved-register frame (_SAVE spill pointer)
        thunk.emit(b"\xba" + which.to_bytes(4, "little"))  # EDX = selector
        thunk.call("native")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")           # 0 = STOCK
        thunk.emit("83f801")
        thunk.rel("0f85", "reject")          # 1 = DONE, anything else rejects
        thunk.restore()
        thunk.emit(unwind + "c3")            # DONE: RAX from the frame, stock return contract
        thunk.at("stock")
        thunk.restore()
        thunk.replay()                       # original six bytes, resume at entry+6
        fragment.extend(thunk.finish())
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
