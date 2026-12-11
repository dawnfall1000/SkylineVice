"""Entry cut of PublishTransientShaderConstantRecord 00090520 (ELF VA; PE RVA = VA + 0x10000).

Stock `00090520(ctx, u16 id, src, bytes)` copies `bytes` of title-built constants into the console
DCB command segment (segment rollover through sceAgcDcbJump/CondExec/NopGetSize, segment refcount)
and publishes the copy through the class-3 table: `ctx+0x5540+8*slot := ctx+0x73C0+0x40*slot`,
record `+0x18` = copy, `+0x08` = bytes >> 4, `+0x0C` = old & 0xF000 | 0x10, `ctx+0x20 |= 0x1000 <<
lane`; it returns the copy, which every caller only hands to ReplaceLegacyConstantSlotRefAndRelease
009308D0 (stored at `ctx+0xDAC0+8*slot`, released by segment refcount). `bytes == 0` is a CPU-only
unpublish (no console state).

The native owner (`skylinevice_publish_transient_constant`, arena prim/startup_transient_constants.rs)
returns 1 after copying the payload into an owned host copy and replaying the title-visible stores
with `+0x18` = that copy; the thunk then returns 0 to the caller (no legacy segment is referenced, so
009308D0 releases nothing). 0 replays the stock body (`bytes == 0`, or an input the owner leaves to
stock); 2 is a focused UD2.
"""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

ENTRY = sym("PublishTransientShaderConstantRecord")
PROLOGUE = "554889e541574156"  # push rbp; mov rbp,rsp; push r15; push r14
# Rest of the stock prologue (ELF 00090528..0009052F) and the bytes==0 test it reaches.
ANCHOR = "41554154534883ec"
EXPORTS = (b"skylinevice_publish_transient_constant",)


def entry_thunk(base, iat):
    t = _Thunk(base, _pe(ENTRY), PROLOGUE, {"publish": iat})
    t.emit("4c8b9c2400020000")  # r11 = spill block
    t.emit("498b7320")          # rsi = ctx   (guest rdi)
    t.emit("498b5328")          # rdx = id    (guest rsi)
    t.emit("498b4b30")          # rcx = src   (guest rdx)
    t.emit("4d8b4338")          # r8  = bytes (guest rcx)
    t.image()                   # rdi = image
    t.call("publish")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("native")
    t.emit("4c8b9c2400020000")  # r11 = spill block (clobbered by the call)
    t.emit("49c7434000000000")  # saved rax = 0: no legacy segment token
    t.restore()
    t.emit("c3")
    return t.finish()


def install_transient_constants(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, raw in ((ENTRY, PROLOGUE + ANCHOR),):
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"unexpected transient-constant entry bytes at ELF {elf:#010x}")
    address = scene_code_rva + len(scene_code)
    code = entry_thunk(address, export_iat_rva(EXPORTS[0]))
    app_retarget(_pe(ENTRY), PROLOGUE, address, b"\xe9")
    scene_code.extend(code)
    return 1
