"""Render-job consumer cut (spec S5 D1/D4, wave 1 part C, r362).

ELF VAs; PE RVA = VA + 0x10000. Static evidence: original ELF bytes.

`FrameMarkerWorkerThreadEntry` 08BD10E0 pops the title ring (`RenderJobQueue`
0E6B70A0, pop at 08BD1B58), resets its worker context, and calls the job body
at 08BD23B0:

    08BD23B0  mov rdi,[r12+10h]   ; record arg
    08BD23B5  mov esi,[r12+18h]   ; record flags
    08BD23BA  call [r12+8]        ; record fn
    08BD23BF  ...                 ; stock completion tail (ctx+0xC span close,
                                  ; ctx+0x49065/66, freelist return 08BD24F3..)

Per-type cells != INT_MIN go to the Subrender fan-out instead
(08BD1BD3 `cmp edx(=0),[rcx+rax*4]; jno 08BD1CCD`).

Two thunks, both gated on the exported byte `skylinevice_native_jobs_enabled`
(set from SKYLINEVICE_NATIVE_JOBS=1 at DLL load; default 0 = everything stock):

* DISPATCH (08BD23B0, 15 bytes): armed -> `skylinevice_dispatch_render_job(image, r12)`;
  status 0 replays the stock three instructions, 1 resumes at 08BD23BF (the
  stock tail completes the record, the ring/freelist/serial/semaphore protocol,
  the buffer-index flip at 08BD1751 and the hand-off are unchanged), else UD2
  after the named log line.
* FANOUT (08BD1BD3, 9 bytes): armed -> resume at 08BD1BDC (inline path, D4:
  single recording thread); disarmed -> replay `cmp` + `jno 08BD1CCD`.

* PROLOGUE (08BD1FE9, 7 bytes `mov r14,[rax-28h]`; r403): the per-job context prologue
  08BD1FD1..08BD23B0 loads the renderer context r14 = [fs:0]-0x28 (null
  natively) and resets it. Armed (bit 0) -> `skylinevice_render_job_prologue(image)`
  replays the game-visible stores (busy byte 0E63A7E0, slot table 0E3D1BE0,
  companion +0x20 bit 40, TLS -0x410/-0x40C/-0x408/-0x20) in stock order; status 1
  sets rax = fs base, r14 = [fs:0]-0x28, rbx = 0E3D1BE0 as stock leaves them and
  enters DISPATCH at 08BD23B0; 0 (disarmed, observe, or a live weak hook cell)
  runs the stock prologue; else UD2. The cut sits after the converter TLS shim
  (08BD1FD1 holds its jmp in the staged PE; the stage audit wants stock ELF bytes
  at every retarget): at 08BD1FE9 rax = fs base, rbx = 0E3D1BE0 and the flags of
  the 08BD1FDA weak-hook compare are live. The stock arm restores them (flags
  included) and replays `mov r14,[rax-28h]`, resuming at the je 08BD1FF0. The
  native arm replicates that weak hook (08BD1FDA/1FF0/1FF2) before entering 08BD23B0.

* TAIL (r403 follow-up, inside DISPATCH): status 1 no longer resumes at
  08BD23BF. The thunk replays the profiler weak hook 08BD23BF..08BD23C9
  (`cmp [0A3E9D68],0; je; call <weak>`, same target bytes as the image), the
  register copy `mov r15,r13` (08BD24D7; 08BD2554 restores r13 from r15) and
  resumes at 08BD24E9. Skipped: post-job renderer callbacks [0E758030]/[0E758038]
  -> 06548E70 (context / companion) and the context span close 08BD2402..08BD24E2.
* RESTART (08BD1F48, 6 bytes) and DRAIN (08BD270F, 6 bytes): `test byte
  [rbp-60h],1; je` in front of the context restart through [rbp-58h]
  (ctx+0x49065/66, 0219AC80, 0256D650). Armed (bit 0) -> straight to the je
  target 08BD1F89 / 08BD274C; otherwise the test and a rel32 je are replayed.

* SCOPE (t_44dcb2dd, inside DISPATCH `stock_body`): an armed stock-replayed body is bracketed by
  `skylinevice_stock_job_scope_enter(image, r12)` before `call [r12+8]` and
  `skylinevice_stock_job_scope_exit(image)` right after it returns, each between a full
  register/flag/vector save and restore, so the body sees the stock entry state and the tail
  sees the body's state (its return value is not read by the tail). The scope is the job's
  native recording scope (contract null-ctx-constants-and-release.md section 1); the disarmed
  `stock` arm and the observe mode are not bracketed.
  Token protocol (t_9035cb1c): `_enter` returns the scope token in rax (0 = not entered). The
  thunk keeps it (saved rax, then pushed twice so rsp stays 16-aligned for the body call), and
  after the body reloads it from that slot and calls `_exit(token)` only when it is nonzero;
  `_exit` pops exactly that token. A body that leaves without returning (fatal / longjmp-like)
  leaves its token recorded on the worker; the next facade entry pops it.

No other byte of the consumer changes. Windows are disjoint from every other
installer (no existing symbol in 08BD1BD3..08BD1BDC, 08BD1FD1..08BD1FDA or
08BD23B0..08BD23BF).
"""

from pathlib import Path as _SV_Path
import struct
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

from installers.symbols import ANYPS5_TLS_INDEX_RVA, sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _SAVE

_NAMES = {
    "enabled": b"skylinevice_native_jobs_enabled",
    "dispatch": b"skylinevice_dispatch_render_job",
    "prologue": b"skylinevice_render_job_prologue",
}
EXPORTS = tuple(_NAMES.values())
# t_44dcb2dd: stock-replay recording-scope bracket. Separate tuple so the arena export list keeps
# its order (appended at its end).
_SCOPE_NAMES = {
    "scope_enter": b"skylinevice_stock_job_scope_enter",
    "scope_exit": b"skylinevice_stock_job_scope_exit",
}
SCOPE_EXPORTS = tuple(_SCOPE_NAMES.values())
# r11 = pre-alignment rsp of _SAVE (spill pointer at [rsp+0x200]); the token pushed before the body
# sits 0xD0 above it (0x80 red zone + flags + nine registers).
SCOPE_TOKEN_RELOAD = "4c8b9c2400020000" + "498bbbd0000000"  # mov r11,[rsp+200h]; mov rdi,[r11+0D0h]
SCOPE_DROP_SLOT = "488d642410"

# mov rdi,[r12+10h] ; mov esi,[r12+18h] ; call [r12+8]   (no RIP-relative bytes)
DISPATCH = (sym("RenderJobWorkerCallJobBody"), "498b7c2410418b74241841ff542408")
DISPATCH_RESUME = sym("RenderJobWorkerJobBodyReturn")
# cmp edx,[rcx+rax*4] ; jno rel32 -> 08BD1CCD
FANOUT = (sym("RenderJobWorkerSubrenderTypeTest"), "3b14810f81f1000000")
FANOUT_INLINE = sym("RenderJobWorkerInlineJobPath")
FANOUT_TARGET = sym("RenderJobWorkerSubrenderFanoutPath")
WINDOWS = (FANOUT, DISPATCH)
# The stage audit requires every retarget to start on stock ELF bytes; 08BD1FD1 holds the converter TLS
# shim jump in the staged PE, so the cut sits on the first non-RIP-relative stock instruction after it:
# 08BD1FE9 `mov r14,[rax-28h]` (RAX = guest fs base from the shim, RBX = 0E3D1BE0 from 08BD1FE2,
# flags from the 08BD1FDA weak-hook compare, consumed by the je at 08BD1FF0).
PROLOGUE = (sym("RenderJobWorkerContextPrologue") + 0x18, "4c8bb0d8ffffff")
# Profiler weak hook skipped by the native arm: 08BD1FDA cmp [0A3E9D68],0 ... 08BD1FF0 je; 08BD1FF2 call <weak>.
PROLOGUE_HOOK_CMP = (sym("RenderJobWorkerContextPrologue") + 9, "48833d867d810100")
PROLOGUE_HOOK_CALL = (sym("RenderJobWorkerContextPrologue") + 0x1F, "7409e8")
PROLOGUE_STOCK_RESUME = PROLOGUE[0] + 7  # 08BD1FF0 je (flags of the 08BD1FDA compare)
SLOT_TABLE = sym("RenderJobWorkerContextSlotTable")  # rbx at 08BD23B0 (lea 08BD1FE2)
# Completion tail (r403 follow-up).
TAIL_HOOK = (DISPATCH_RESUME, "48833da1798101007405e8")  # cmp [0A3E9D68],0; je +5; call <weak>
TAIL_R15 = (sym("RenderJobWorkerTailR15Copy"), "4d89ef41c6866590040001")  # mov r15,r13; ctx+49065h=1
TAIL_RESUME = (sym("RenderJobWorkerTailResume"), "4d85ed7405e8")  # test r13,r13; je; call <r13 hook>
# Next-iteration and drain-path context restart: test byte [rbp-60h],1 ; je rel8.
RESTART = (sym("RenderJobWorkerContextRestart"), "f645a001743b", sym("RenderJobWorkerContextRestartSkip"))
DRAIN = (sym("RenderJobWorkerDrainContextRestart"), "f645a0017437", sym("RenderJobWorkerDrainContextSkip"))
SKIPS = (RESTART, DRAIN)


def raw_i8(raw, at):
    return struct.unpack_from("<b", bytes.fromhex(raw), at)[0]


def tail_hook(read_instructions):
    """(weak cell RVA, weak call target RVA) of 08BD23BF..08BD23CE, byte-checked."""
    elf, raw = TAIL_HOOK
    site = _pe(elf)
    got = read_instructions(site, 15)
    if got[:11] != bytes.fromhex(raw):
        raise ValueError(f"Unexpected render-job tail hook bytes at ELF {elf:#010x}: {got.hex()}")
    cell = site + 8 + struct.unpack_from("<i", got, 3)[0]
    target = site + 15 + struct.unpack_from("<i", got, 11)[0]
    return cell, target


def prologue_hook(read_instructions):
    """(weak cell RVA, weak call target RVA) of 08BD1FDA / 08BD1FF2, byte-checked."""
    cmp_elf, cmp_raw = PROLOGUE_HOOK_CMP
    call_elf, call_raw = PROLOGUE_HOOK_CALL
    got = read_instructions(_pe(cmp_elf), 8)
    if got != bytes.fromhex(cmp_raw):
        raise ValueError(f"Unexpected prologue weak-hook compare at ELF {cmp_elf:#010x}: {got.hex()}")
    call = read_instructions(_pe(call_elf), 7)
    if call[:3] != bytes.fromhex(call_raw):
        raise ValueError(f"Unexpected prologue weak-hook call at ELF {call_elf:#010x}: {call.hex()}")
    cell = _pe(cmp_elf) + 8 + struct.unpack_from("<i", got, 3)[0]
    target = _pe(call_elf) + 7 + struct.unpack_from("<i", call, 3)[0]
    return cell, target


def check_tail(read_instructions):
    for elf, raw in (TAIL_R15, TAIL_RESUME):
        if read_instructions(_pe(elf), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected render-job completion tail bytes at ELF {elf:#010x}")
    return tail_hook(read_instructions)


def check_static():
    """Receipts that tie the windows to each other (no image needed)."""
    if not PROLOGUE[0] < DISPATCH[0] or DISPATCH[0] - PROLOGUE[0] != 0x3DF - 0x18:
        raise ValueError("prologue window does not open the 08BD1FD1..08BD23B0 span")
    for elf, raw, join in SKIPS:
        if elf + 6 + raw_i8(raw, 5) != join:
            raise ValueError(f"context restart at {elf:#010x} does not branch to {join:#010x}")
    if TAIL_R15[0] + 0x12 != TAIL_RESUME[0]:
        raise ValueError("tail resume is not right after the ctx+0x49065/66 stores")
    elf, raw = DISPATCH
    if elf + len(raw) // 2 != DISPATCH_RESUME:
        raise ValueError("dispatch window does not end at the job-call return")
    elf, raw = FANOUT
    b = bytes.fromhex(raw)
    if b[3:5] != b"\x0f\x81" or elf + 9 + struct.unpack_from("<i", b, 5)[0] != FANOUT_TARGET:
        raise ValueError("Subrender type test does not branch to the fan-out path")
    if elf + 9 != FANOUT_INLINE:
        raise ValueError("Subrender type test does not fall through to the inline path")


def emit_dispatch(base, iats, hook):
    cell, weak = hook
    elf, original = DISPATCH
    t = _Thunk(base, _pe(elf), original, iats)
    t.test_mask("enabled", 0x03)
    t.rel("0f84", "stock")
    t.emit("4c89e6")            # rsi = r12 (popped record)
    t.image()                   # rdi = image base
    t.call("dispatch")
    t.emit("83f801")
    t.rel("0f87", "reject")     # 2: named stop
    t.rel("0f82", "stock_body")  # 0: stock body, native tail
    t.restore()                 # 1: handled (armed); context tail skipped
    t.rel("e9", "tail")
    # Status 0 while armed: the job body runs stock, but the stock completion tail
    # 08BD23CE..08BD24E2 closes the span on r14 = [fs:0]-0x28 (null natively: the r426b
    # fault at 08BD2402 `mov bl,[r14+0Ch]` after the stock terrain job returned). The body
    # runs as stock calls it, then the same native tail as status 1.
    t.at("stock_body")
    t.restore()
    # t_44dcb2dd: recording scope of the stock-replayed body, opened with the stock entry state
    # saved and restored around the export call.
    t.emit(_SAVE)
    t.emit("4c89e6")            # rsi = r12 (popped record)
    t.image()                   # rdi = image base
    t.call("scope_enter")
    t.keep_result()             # saved rax = token (rax is not a job-body argument)
    t.restore()
    t.emit("5050")              # push token twice: the body call keeps its 16-byte alignment
    t.emit("498b7c2410")        # mov rdi,[r12+10h]
    t.emit("418b742418")        # mov esi,[r12+18h]
    t.emit("41ff542408")        # call [r12+8]
    t.emit(_SAVE)
    t.emit(SCOPE_TOKEN_RELOAD)  # rdi = token (the slot pushed before the body)
    t.emit("4885ff")            # test rdi,rdi: 0 = not entered, no exit call
    t.rel("0f84", "scope_done")
    t.call("scope_exit")
    t.at("scope_done")
    t.restore()
    t.emit(SCOPE_DROP_SLOT)     # lea rsp,[rsp+10h] (flags untouched)
    t.at("tail")
    t.rel("48833d", cell - 1)   # cmp qword [0A3E9D68],0  (imm8 after disp32)
    t.emit("00")
    t.emit("7405")              # je over the weak call
    t.rel("e8", weak)           # call <weak hook> as 08BD23C9
    t.emit("4d89ef")            # mov r15,r13 (08BD24D7)
    t.resume(TAIL_RESUME[0])    # 08BD24E9: r13 hook, TLS clears, freelist return
    t.at("stock")
    t.restore()
    t.replay()                  # original three instructions, then 08BD23BF
    return t.finish()


def emit_fanout(base, iats):
    elf, original = FANOUT
    t = _Thunk(base, _pe(elf), original, iats)
    t.test_mask("enabled", 0x01)
    t.rel("0f85", "inline")
    t.restore()
    t.emit("3b1481")                    # cmp edx,[rcx+rax*4]
    t.rel("0f81", _pe(FANOUT_TARGET))   # jno fan-out
    t.resume()                          # inline path 08BD1BDC
    t.at("inline")
    t.restore()
    t.resume()
    return t.finish()


def emit_skip(base, iats, window):
    elf, original, join = window
    t = _Thunk(base, _pe(elf), original, iats)
    t.test_mask("enabled", 0x01)
    t.rel("0f84", "stock")
    t.restore()
    t.resume(join)              # armed: no context restart
    t.at("stock")
    t.restore()
    t.emit("f645a001")          # test byte [rbp-60h],1
    t.rel("0f84", _pe(join))    # je join (rel8 widened)
    t.resume()                  # site+6: stock context restart
    return t.finish()


def _guest_tls(t):
    """RAX = guest fs base, exactly as the converter shim computes it (clobbers RCX)."""
    t.emit("65488b042558000000")         # mov rax, gs:[58h]
    t.rel("8b0d", ANYPS5_TLS_INDEX_RVA)  # mov ecx, [TLS index]
    t.emit("488b04c8")                   # mov rax, [rax+rcx*8]
    t.emit("488d8040130000")             # lea rax, [rax+1340h]


def emit_prologue(base, iats, original, hook):
    cell, weak = hook
    elf, _ = PROLOGUE
    t = _Thunk(base, _pe(elf), original, iats)
    t.test_mask("enabled", 0x01)
    t.rel("0f84", "stock")
    t.image()                   # rdi = image base
    t.call("prologue")
    t.emit("83f801")
    t.rel("0f87", "reject")     # 2: named stop
    t.rel("0f82", "stock")      # 0: stock prologue
    t.restore()                 # 1: game-visible stores replayed
    # 08BD1FDA/08BD1FF0/08BD1FF2 profiler weak hook, as in the TAIL path. The export returns 0
    # (stock arm, which takes the hook itself) when [0A3E9D68] != 0 before any store, so on this
    # arm the call is not taken; it is kept so the native arm skips nothing game-visible.
    t.rel("48833d", cell - 1)   # cmp qword [0A3E9D68],0  (imm8 after disp32)
    t.emit("00")
    t.emit("7405")              # je over the weak call
    t.rel("e8", weak)           # call <weak hook> as 08BD1FF2
    _guest_tls(t)               # rax = fs base (stock 08BD239C; the hook call may clobber rax)
    t.emit("4c8bb0d8ffffff")    # mov r14,[rax-28h]  (stock 08BD1FE9)
    t.rel("488d1d", _pe(SLOT_TABLE))  # lea rbx,[0E3D1BE0] (stock 08BD1FE2)
    t.resume(DISPATCH[0])       # existing dispatch cut 08BD23B0
    t.at("stock")
    t.restore()
    t.replay()                  # mov r14,[rax-28h]; jmp 08BD1FF0 (flags preserved by restore)
    return t.finish()


def check_mainview_queue_entry(read_instructions):
    """The native owner is keyed by the exact entry stored at job record +8."""
    enqueue = sym("StoreMainViewRenderJobQueueEntry")
    entry = sym("MainViewRenderJobQueueEntry")
    body = sym("Row180C08ReaderFunction5")  # MainViewRenderPhase_ExecuteJob 0369E590
    store = read_instructions(_pe(enqueue), 14)
    if (len(store) != 14 or store[:3] != bytes.fromhex("4c8d05")
            or store[7:] != bytes.fromhex("4889024c894208")
            or enqueue + 7 + struct.unpack_from("<i", store, 3)[0] != entry):
        raise ValueError(f"Unexpected MainView job record producer at ELF {enqueue:#010x}")
    jump = read_instructions(_pe(entry), 5)
    if len(jump) != 5 or jump[0] != 0xE9 or entry + 5 + struct.unpack_from("<i", jump, 1)[0] != body:
        raise ValueError(f"Unexpected MainView queue entry at ELF {entry:#010x}")


def install_frame_graph_jobs(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append the five thunks; every window is byte-checked against the stock image first."""
    check_static()
    check_mainview_queue_entry(read_instructions)
    for elf, original in WINDOWS:
        expected = bytes.fromhex(original)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected render-job consumer bytes at ELF {elf:#010x}")
    for elf, original, _ in SKIPS:
        if read_instructions(_pe(elf), 6) != bytes.fromhex(original):
            raise ValueError(f"Unexpected render-job context restart bytes at ELF {elf:#010x}")
    hook = check_tail(read_instructions)
    prologue_original = PROLOGUE[1]
    prologue_weak = prologue_hook(read_instructions)
    if read_instructions(_pe(PROLOGUE[0]), 7) != bytes.fromhex(prologue_original):
        raise ValueError(f"Unexpected render-job prologue bytes at ELF {PROLOGUE[0]:#010x}")
    iats = {key: export_iat_rva(name) for key, name in {**_NAMES, **_SCOPE_NAMES}.items()}
    for window, emit in ((FANOUT, emit_fanout), (DISPATCH, lambda b, i: emit_dispatch(b, i, hook))):
        elf, original = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit(base, iats))
        app_retarget(_pe(elf), original, base, b"\xe9")
    base = scene_code_rva + len(scene_code)
    scene_code.extend(emit_prologue(base, iats, prologue_original, prologue_weak))
    app_retarget(_pe(PROLOGUE[0]), prologue_original, base, b"\xe9")
    for window in SKIPS:
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_skip(base, iats, window))
        app_retarget(_pe(window[0]), window[1], base, b"\xe9")
    return len(WINDOWS) + 1 + len(SKIPS)
