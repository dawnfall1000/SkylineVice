"""Byte-checked stock/native context interface entry cuts (retail ELF VAs)."""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_ctx_interface_entry",)
WINDOWS = (
    (sym("SetRendererComputeStageAndUpdateDirtyGroups"), "488b4708488b4810"),
    (sym("CtxInterfaceWindowsAnchor2"), "554889e541574156"),
    (sym("CtxInterfaceWindowsAnchor3"), "554889e541574156"),
    (sym("RetailGfxContextDispatch"), "554889e541574156"),
    (sym("CtxInterfaceWindowsAnchor5"), "554889e541574156"),
)


def entry_thunk(base, entry, original, iat):
    t = _Thunk(base, _pe(entry), original, {"interface": iat})
    t.emit("4c8b9c2400020000")  # r11 = pre-alignment spill base
    t.emit("498b5320498b4b284d8b43304d8b4b38")  # RDX,RCX,R8,R9 = wrapper, RSI,RDX,RCX
    t.emit(b"\xbe" + entry.to_bytes(4, "little"))
    t.image()
    t.emit("4883ec10")          # two aligned outgoing SysV stack arguments, separate from spill
    t.emit("498b431848890424")  # [rsp] = saved original R8 (fourth user-data word)
    t.emit("498b83d00000004889442408")  # [rsp+8] = original return (0x80 red zone + 10 pushes)
    t.call("interface")
    t.emit("4883c410")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("native")
    t.restore()
    t.emit("c3")  # stock void methods, no synthetic RAX result
    return t.finish()


def install_ctx_interface(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Check all shared entry windows before writing any patch or generated code."""
    for elf, original in WINDOWS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"unexpected renderer ctx-interface bytes at ELF {elf:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    generated = bytearray()
    pending = []
    for elf, original in WINDOWS:
        base = scene_code_rva + len(scene_code) + len(generated)
        generated.extend(entry_thunk(base, elf, original, iat))
        pending.append((_pe(elf), original, base, b"\xe9"))
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(generated)
    return len(pending)
