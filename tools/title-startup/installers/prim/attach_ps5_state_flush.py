"""Native owner entries of the renderer state flush (startup_state_flush.rs, target/handoff-r21-p7.md).

ELF VAs; PE RVA = VA + 0x10000. Two 8-byte prologue windows, one export:

  00129BB0  FlushRetailPendingDrawState(ctx=rdi, dirty=rsi)   push rbp; mov rbp,rsp; push r15; push r14
  002EC680  shader-resource (SH user data) bind builder(ctx=rdi, dirty=rsi)   same prologue

Both return nothing the 25 + 14 callers read (checked at every call site: the next instruction
never uses RAX). The bridge returns 0 stock (replay the prologue, run the stock body), 1 native
(restore registers and `ret`: the console register packaging is skipped because a natively
lowered emitter owns the draw), anything else -> focused UD2 with registers restored.

Entry owner: install it after every installer that byte-checks these prologues (none does today;
the RT-COLOR / RT-DEPTH windows of install_reader_chokes sit at 0012A4D5 / 0012A541, inside the
stock body this thunk replays).
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

SITE_FLUSH = sym("StateFlushSiteFlush")
SITE_SH_BIND = sym("StateFlushSiteShBind")
PROLOGUE = "554889e541574156"
# (ELF VA, original bytes): the two entry windows.
WINDOWS = ((SITE_FLUSH, PROLOGUE), (SITE_SH_BIND, PROLOGUE))
# Check-only anchors: the stock edges the contract relies on.
ANCHORS = (
    (sym("StateFlushAnchorsAnchor3"), "458ba190e60100"),              # r12d = ctx+1E690 deferred operation count
    (sym("StateFlushAnchorsAnchor4"), "498d8110260100"),              # rax = ctx+12610 console DCB writer
    (sym("StateFlushAnchorsAnchor5"), "e9fe151c00"),                  # flush tail-jumps into 002EC680
    (sym("StateFlushAnchorsAnchor6"), "4c8ba7d8210100"),              # r12 = [ctx+121D8]
)
SYMBOLS = {"choke": b"skylinevice_state_flush_choke"}
EXPORTS = tuple(SYMBOLS.values())

SPILL_R11 = "4c8b9c2400020000"  # mov r11, [rsp+0x200]: saved-register block


def _mov_esi(value):
    return b"\xbe" + value.to_bytes(4, "little")


def entry_thunk(base, site, iats):
    t = _Thunk(base, _pe(site), PROLOGUE, iats)
    t.emit(SPILL_R11)
    t.emit("498b5320")  # rdx = ctx (saved rdi)
    t.emit("498b4b28")  # rcx = dirty mask (saved rsi)
    t.emit(_mov_esi(site))
    t.image()
    t.call("choke")
    t.emit("83f801")    # cmp eax, 1
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    t.at("native")
    t.restore()
    t.emit("c3")        # ret to the emitter
    return t.finish()


def install_state_flush(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """All byte checks precede any retarget. Returns the number of entries cut."""
    for elf, original in WINDOWS + ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected state-flush bytes at ELF {elf:#010x}")
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    code, patches = bytearray(), []
    for site, original in WINDOWS:
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(entry_thunk(address, site, iats))
        patches.append((_pe(site), original, address, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
