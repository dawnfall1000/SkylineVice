"""r425: block cuts of UpdateTerrainVirtualTextureState 0354A0F0 (terrain VT, spec S7 stages 0/1).

The job type 33 body 011F5060 and the game-core CPU blocks of 0354A0F0 run stock; its inlined
renderer blocks go to the native owner ``crates/skylinevice-arena-host/src/sched/native_terrain_vt.rs``.
Boundaries and rejoin state were verified by static liveness over the ELF
(``target/wk-r425-terrain/handoff.md``): every window below is whole stock instructions, none is a
converter TLS shim (``mov reg, fs:[0]``) and no branch enters a window past its first byte.

| site (ELF) | stock bytes | patch | thunk |
|---|---|---|---|
| W 0354A300 | ``call 03745390`` | ``call`` | ``sub rsp,8; lea rdi,[PE]; call [warmup]; test eax,eax; jne trap; add rsp,8; ret`` |
| W tail 0354A323 | ``jmp 06445EB0`` | ``jmp`` | same shape, export ``clear_feedback`` (returns to 0354A0F0's caller) |
| F 0354A3AF | ``cmp qword [A3E9CC0],0`` | ``jmp; nop*3`` | ``lea rdi,[PE]; call [feedback]; test eax,eax; jne trap; jmp 0354B0D7`` |
| A 0354B270 | ``cmp qword [A3E9CC0],0`` | ``jmp; nop*3`` | ``mov eax,[C36B91C]; test eax,eax; jne 0354B59E; jmp 0354D2F4`` (no export) |
| P+C 0354BC2E | ``cmp qword [A3E9CC0],0`` | ``jmp; nop*3`` | ``lea rdi,[PE]; mov esi,[C36B91C]; call [pages_refused]; test eax,eax; jne trap; jmp 0354D2F4`` |
| I+E 0354D2FD | ``mov esi,36h`` (after the 0354D2F4 TLS shim: rax = guest TLS) | ``jmp`` | ``mov rdi,[rax-28h]; mov esi,36h; call 01208090; lea rdi,[PE]; call [indirection]; test eax,eax; jne trap; mov rbx,[A3E9FA8]; jmp 0354E68B`` |

Status protocol of every export: 0 continue, anything else = named refusal (already logged) ->
``ud2``. Rejoin state: F/A/P+C/I need no register except A's ``eax = [C36B91C]`` on the count != 0
path (read at 0354B70F) and I's ``rbx`` = stack-guard pointer (read at 0354E68B); both are set.

The legacy row-181 arms inside the cut blocks (0354A3C7, A58A, A982, AC29, AEFB, AFF0, B049, B085,
BCC8, BD02, BD12, CEE6, D139, D31B, D6F4, E126, and inside 03745390 / 06445EB0) are unreachable
behind these cuts; the I block calls the same recorders (pending clear, FXDB 2691..2694 batches).
Install after ``install_row181_terrain_compute`` (it byte-checks bytes next to these windows).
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


from installers.vkcore.attach_ps5_row181_mirror import _Thunk


_PE = 0x10000
WARMUP = b"skylinevice_terrain_vt_warmup"
CLEAR_FEEDBACK = b"skylinevice_terrain_vt_clear_feedback"
FEEDBACK = b"skylinevice_terrain_vt_feedback"
PAGES_REFUSED = b"skylinevice_terrain_vt_pages_refused"
INDIRECTION = b"skylinevice_terrain_vt_indirection"
EXPORTS = (WARMUP, CLEAR_FEEDBACK, FEEDBACK, PAGES_REFUSED, INDIRECTION)

# Sites (ELF VA) and their stock bytes.
W_CALL = (0x0354A300, "e88bb01f00")         # call 03745390 RunTerrainWarmup
W_TAIL = (0x0354A323, "e988bbef02")         # jmp 06445EB0 (feedback-image clear)
F_ENTRY = (0x0354A3AF, "48833d09f9e90600")  # cmp qword [A3E9CC0], 0
A_ENTRY = (0x0354B270, "48833d48eae90600")  # cmp qword [A3E9CC0], 0
PC_ENTRY = (0x0354BC2E, "48833d8ae0e90600")  # cmp qword [A3E9CC0], 0
I_ENTRY = (0x0354D2FD, "be36000000")        # mov esi, 36h (TLS shim 0354D2F4 returns here)
SITES = (W_CALL, W_TAIL, F_ENTRY, A_ENTRY, PC_ENTRY, I_ENTRY)

F_REJOIN = 0x0354B0D7
A_PAGES = 0x0354B59E
INDIRECTION_ENTRY = 0x0354D2F4   # TLS shim of the indirection block (stock zero-page target)
I_REJOIN = 0x0354E68B
PAGE_JOB_COUNT = 0x0C36B91C      # g_terrainPageJobCount (0354B350 / 0354B573 / 0354B590)
STACK_GUARD_SLOT = 0x0A3E9FA8    # 0354A104 `mov rbx, [rip+...]` (stack_chk_guard pointer)
ROWS_BIND = 0x01208090           # BindRetailRotatingFrameConstantRows (r422 native entry cut)
# Continuation bytes checked before patching (the rejoin targets and the instructions they start).
REJOIN_CHECKS = (
    (F_REJOIN, "8b058711e208"),          # mov eax, [C36C264]
    (A_PAGES, "8b0dfc3fe208"),           # mov ecx, [C36F5A0]
    (I_REJOIN, "488b03483b45d0"),        # mov rax,[rbx]; cmp rax,[rbp-30h]
    (0x0354D309, "e882adcbfd"),          # call 01208090 (the call the I thunk reissues)
)


def _call_export(thunk, iat):
    thunk.rel("488d3d", 0)       # lea rdi, [PE base]
    thunk.rel("ff15", iat)       # call [iat]
    thunk.raw("85c0")            # test eax, eax
    return thunk.branch("0f85")  # jne trap


def emit_function_thunk(base, iat):
    """W and W tail: function-shaped (rsp = 8 mod 16 at entry)."""
    t = _Thunk(base)
    t.raw("4883ec08")            # sub rsp, 8
    trap = _call_export(t, iat)
    t.raw("4883c408")            # add rsp, 8
    t.raw("c3")                  # ret
    t.bind([trap])
    t.raw("0f0b")
    return t


def emit_feedback_thunk(base, iat):
    t = _Thunk(base)
    trap = _call_export(t, iat)
    t.rel("e9", F_REJOIN + _PE)
    t.bind([trap])
    t.raw("0f0b")
    return t


def emit_a_thunk(base):
    t = _Thunk(base)
    t.rel("8b05", PAGE_JOB_COUNT + _PE)     # mov eax, [C36B91C]
    t.raw("85c0")                           # test eax, eax
    t.rel("0f85", A_PAGES + _PE)            # jne 0354B59E
    t.rel("e9", INDIRECTION_ENTRY + _PE)    # jmp 0354D2F4
    return t


def emit_pages_thunk(base, iat):
    t = _Thunk(base)
    t.rel("488d3d", 0)                      # lea rdi, [PE base]
    t.rel("8b35", PAGE_JOB_COUNT + _PE)     # mov esi, [C36B91C]
    t.rel("ff15", iat)
    t.raw("85c0")
    trap = t.branch("0f85")
    t.rel("e9", INDIRECTION_ENTRY + _PE)
    t.bind([trap])
    t.raw("0f0b")
    return t


def emit_indirection_thunk(base, iat):
    t = _Thunk(base)
    t.raw("488bb8d8ffffff")                 # mov rdi, [rax-28h]
    t.raw("be36000000")                     # mov esi, 36h
    t.rel("e8", ROWS_BIND + _PE)            # call 01208090
    trap = _call_export(t, iat)
    t.rel("488b1d", STACK_GUARD_SLOT + _PE)  # mov rbx, [A3E9FA8]
    t.rel("e9", I_REJOIN + _PE)
    t.bind([trap])
    t.raw("0f0b")
    return t


def install_terrain_vt_cuts(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Byte-checked block cuts; returns {ELF site: thunk RVA}."""
    for site, original in SITES:
        if read_instructions(site + _PE, len(original) // 2) != bytes.fromhex(original):
            raise ValueError(f"Unexpected terrain VT cut bytes at {site:08X}")
    for site, original in REJOIN_CHECKS:
        if read_instructions(site + _PE, len(original) // 2) != bytes.fromhex(original):
            raise ValueError(f"Unexpected terrain VT continuation bytes at {site:08X}")
    plan = (
        (W_CALL, b"\xe8", lambda b: emit_function_thunk(b, export_iat_rva(WARMUP))),
        (W_TAIL, b"\xe9", lambda b: emit_function_thunk(b, export_iat_rva(CLEAR_FEEDBACK))),
        (F_ENTRY, b"\xe9", lambda b: emit_feedback_thunk(b, export_iat_rva(FEEDBACK))),
        (A_ENTRY, b"\xe9", emit_a_thunk),
        (PC_ENTRY, b"\xe9", lambda b: emit_pages_thunk(b, export_iat_rva(PAGES_REFUSED))),
        (I_ENTRY, b"\xe9", lambda b: emit_indirection_thunk(b, export_iat_rva(INDIRECTION))),
    )
    thunks = {}
    for (site, original), opcode, build in plan:
        thunk = build(scene_code_rva + len(scene_code))
        app_retarget(site + _PE, original, thunk.base, opcode)
        scene_code.extend(thunk.code)
        thunks[site] = thunk.base
    return thunks
