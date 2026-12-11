"""Entry cuts of the console-frontier publishers and the resource-access bookkeeping, served on the
native thread render state block (design ``docs/design/renderer-thread-state.md``, work item 4).

======  =========================================================  =================================================
ELF VA  title function                                             export (``transient_publish.rs`` / ``resource_access_entry.rs``)
======  =========================================================  =================================================
00090520  PublishTransientShaderConstantRecord(ctx, id, src, n)      skylinevice_render_state_publish_constant
00090C10  UploadAndBindTransientBufferViewDcb(ctx, slot, ...)        skylinevice_render_state_publish_buffer_view
08535B30  UploadAndBindTransientTypedBufferViewDcb(dcb, slot, ...)   skylinevice_render_state_publish_typed_buffer_view
0023F890  RecordResourceAccessBookkeeping(ctx, a2, rec, range, k)    skylinevice_render_state_declare_access
0023CC20  sub_23CC20(ctx, flag)                                      skylinevice_render_state_declare_current_access
======  =========================================================  =================================================

Every entry starts with the stock prologue ``push rbp; mov rbp,rsp; push r15`` (``554889e54157``, six
bytes, an instruction boundary). The entry becomes ``jmp thunk`` + nop padding. The thunk has the
shape ``save the argument registers; call export(same arguments [, image]); if rdx == 0 replay the
stock prologue and jump to entry+6``: the exports return ``{rax = value, rdx = handled}`` and answer
``handled = 0`` for every ``ctx`` that is not a native state block, so behaviour outside the block's
scope is the stock body byte for byte (the replayed prologue and the rest of the function are
untouched). On ``handled = 1`` the thunk returns ``rax`` to the caller.

Thunk frame (entry ``rsp`` = 8 mod 16)::

    push rdi, rsi, rdx, rcx, r8, r9      ; 48 bytes: the original argument registers
    sub rsp, 8                           ; 16-byte aligned for the call (typed: sub 16, push [format byte])
    [lea r9 | rdx, [PE base]]            ; the image, after the stock arguments (0023F890: r9, 0023CC20: rdx)
    call [export IAT]
    add rsp, 8                           ; (typed: 24)
    test rdx, rdx ; jz stock
    add rsp, 48 ; ret
  stock:
    pop r9, r8, rcx, rdx, rsi, rdi ; push rbp ; mov rbp,rsp ; push r15 ; jmp entry+6

``08535B30`` takes seven integer arguments; the seventh (the format byte) is on the caller's stack at
``[entry rsp + 8]`` and is passed on with ``push qword [rsp + 72]``.

Existing call-site arms keep their precedence: the sites that other installers retarget
(``attach_ps5_regular_pixel_arm`` 0113CD7C/0113DA30 -> 0023F890, ``attach_ps5_sf_publish`` 01A22E70,
``attach_ps5_row180_c26``, the UI surface/HAL arms of 00090520) call the entries with a null or UI
context; the thunk declines for every non-block context and replays the stock prologue, so their byte
checks (which are on the call sites, not on these entries) are unaffected. No installer byte-checks
the five entries (grep of ``installers/**`` for the VAs: comments and callee symbols only), so the
install order is free; it is registered after the other entry cuts.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

from installers.vkcore.attach_ps5_row181_mirror import _Thunk

PUBLISH_CONSTANT = b"skylinevice_render_state_publish_constant"
PUBLISH_BUFFER_VIEW = b"skylinevice_render_state_publish_buffer_view"
PUBLISH_TYPED_BUFFER_VIEW = b"skylinevice_render_state_publish_typed_buffer_view"
DECLARE_ACCESS = b"skylinevice_render_state_declare_access"
DECLARE_CURRENT_ACCESS = b"skylinevice_render_state_declare_current_access"
EXPORTS = (PUBLISH_CONSTANT, PUBLISH_BUFFER_VIEW, PUBLISH_TYPED_BUFFER_VIEW,
           DECLARE_ACCESS, DECLARE_CURRENT_ACCESS)

_PE = 0x10000
# push rbp; mov rbp,rsp; push r15: the stock entry bytes of all five functions (ELF and baseline PE).
ENTRY_BYTES = "554889e54157"

# (ELF VA, export, image register opcode or None, extra stack argument)
CUTS = (
    (0x00090520, PUBLISH_CONSTANT, None, False),
    (0x00090C10, PUBLISH_BUFFER_VIEW, None, False),
    (0x08535B30, PUBLISH_TYPED_BUFFER_VIEW, None, True),
    (0x0023F890, DECLARE_ACCESS, "4c8d0d", False),        # lea r9,[image]  (5 stock arguments)
    (0x0023CC20, DECLARE_CURRENT_ACCESS, "488d15", False),  # lea rdx,[image] (2 stock arguments)
)

SAVE = "57" "56" "52" "51" "4150" "4151"
RESTORE = "4159" "4158" "59" "5a" "5e" "5f"


def build_thunk(base, site, iat_rva, image_lea=None, stack_arg=False, chain=None):
    """Machine code of one entry thunk placed at RVA ``base`` for the function entry ``site`` (PE address).

    ``chain``: RVA of an entry owner another installer already put at ``site`` (``jmp chain``). The
    declined path then restores the argument registers and jumps there instead of replaying the
    stock prologue, so that owner keeps every non-block context."""
    t = _Thunk(base)
    t.raw(SAVE)
    if stack_arg:
        t.raw("4883ec10")     # sub rsp,16 (pad: the pushed argument makes the call site 16-byte aligned)
        t.raw("ff742448")     # push qword [rsp+72]: the caller's 7th argument (entry rsp + 8)
    else:
        t.raw("4883ec08")     # sub rsp,8
    if image_lea is not None:
        t.rel(image_lea, 0)   # lea r9|rdx,[PE base]
    t.rel("ff15", iat_rva)    # call [iat]
    t.raw("4883c418" if stack_arg else "4883c408")   # drop the pad (and the pushed argument)
    t.raw("4885d2")           # test rdx,rdx
    stock = t.branch("0f84")  # jz stock
    t.raw("4883c430")         # add rsp,48
    t.raw("c3")               # ret (rax = the native value)
    t.bind([stock])
    t.raw(RESTORE)
    if chain is not None:
        t.rel("e9", chain)    # the earlier entry owner (entry state: registers and rsp restored)
        return bytes(t.code)
    t.raw(ENTRY_BYTES)        # the displaced stock prologue
    t.rel("e9", site + 6)     # continue the stock body
    return bytes(t.code)


def existing_entry_jump(read_bytes, site):
    """Target RVA of an earlier installer's ``jmp rel32; nop`` entry cut at ``site``, or ``None`` for stock."""
    if read_bytes is None:
        return None
    got = bytes(read_bytes(site, 6))
    if got == bytes.fromhex(ENTRY_BYTES):
        return None
    if len(got) != 6 or got[0] != 0xE9 or got[5] != 0x90:
        raise ValueError(f"unexpected render-state publisher entry bytes at RVA {site:#010x}: {got.hex()}")
    return site + 5 + int.from_bytes(got[1:5], "little", signed=True)


def install_render_state_publish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes=None):
    """Byte-checked entry jumps to the thunks above (``app_retarget`` verifies ``ENTRY_BYTES``).

    Where an earlier installer already cut the entry (integ: 00090520 transient constants,
    00090C10 boundary constant upload, 0023F890 resource access), the block thunk is chained in
    front of it: block contexts are served here, every other context goes to that owner. Must run
    after those installers (``read_bytes`` reads the already-patched buffer)."""
    thunks = []
    for va, export, image_lea, stack_arg in CUTS:
        site = va + _PE
        base = scene_code_rva + len(scene_code)
        chain = existing_entry_jump(read_bytes, site)
        code = build_thunk(base, site, export_iat_rva(export), image_lea, stack_arg, chain)
        original = ENTRY_BYTES if chain is None else bytes(read_bytes(site, 6)).hex()
        app_retarget(site, original, base, b"\xe9")
        scene_code.extend(code)
        thunks.append(base)
    return tuple(thunks)
