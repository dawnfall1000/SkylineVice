"""CN-G entry cut: ``UploadAndBindTransientBufferViewDcb`` 00090C10 (bc-constants).

Six SysV arguments ``(rdi ctx, esi slot word, rdx src, rcx bytes, r8d stride, r9d fmt)``; the
decompiler's seventh is the ``_XMM0`` pseudo-parameter. Stock returns the ring address of the
copy (0 for ``bytes == 0``). Entry bytes ``push rbp; mov rbp,rsp; push r15`` (6, no converter TLS
shim) become ``jmp thunk; nop``. Thunk, after the shared full register save::

    test rdi, rdi ; jnz stock          ; ctx != 0: stock bytes (live legacy context)
    lea  rdi, [image]                  ; ctx == 0: the export takes the mapped image instead
    push guest return address          ; 7th argument (t_38861195 routing + receipt site)
    call [skylinevice_boundary_upload_typed_view]    ; rsi/rdx/rcx/r8/r9 unchanged
    <saved rax = 0 receipt> ; restore ; ret
  stock:
    restore ; push rbp ; mov rbp, rsp ; push r15 ; jmp 00090C16

Owner: ``crates/skylinevice-arena-host/src/prim/startup_boundary_constant_upload.rs``. The
receipt is always 0: every caller feeds it to ``0092E0D0``, whose null-context arm treats 0 as
"no ref" (contract ``docs/engine/boundary-coverage/contracts/t_6ed9425a.md`` section 1).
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

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

ENTRY = 0x00090C10
# push rbp; mov rbp, rsp; push r15
ENTRY_BYTES = "554889e54157"
EXPORT = b"skylinevice_boundary_upload_typed_view"
EXPORTS = (EXPORT,)


def emit_thunk(base, export_iat):
    """The thunk (a ``_Thunk``, not yet ``finish``-ed) at RVA ``base``."""
    t = _Thunk(base, _pe(ENTRY), ENTRY_BYTES, {"upload": export_iat})
    t.emit("4885ff")          # test rdi, rdi
    t.rel("0f85", "stock")    # jnz stock
    t.image()                 # lea rdi, [image base]
    t.emit("4c8b9c2400020000")  # mov r11, [rsp+200h]   (spill block; original rsp = r11+0D0h)
    t.emit("4d8b9bd0000000")    # mov r11, [r11+0D0h]   (guest return address)
    t.emit("4883ec10")          # sub rsp, 16           (keeps the 16-byte alignment)
    t.emit("4c891c24")          # mov [rsp], r11        (7th argument)
    t.call("upload")          # vzeroupper; call [export]
    t.emit("4883c410")          # add rsp, 16
    t.keep_result()           # the export's rax (0) becomes the restored rax
    t.restore()
    t.emit("c3")              # ret to the caller
    t.at("stock")
    t.restore()
    t.replay()                # original three instructions, jmp 00090C16
    return t


def install_boundary_constant_upload(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Byte-checked entry cut; returns the thunk RVA."""
    if read_instructions(_pe(ENTRY), len(ENTRY_BYTES) // 2) != bytes.fromhex(ENTRY_BYTES):
        raise ValueError(f"Unexpected 00090C10 entry bytes at ELF {ENTRY:08X}")
    base = scene_code_rva + len(scene_code)
    code = emit_thunk(base, export_iat_rva(EXPORT)).finish()
    app_retarget(_pe(ENTRY), ENTRY_BYTES, base, b"\xe9")
    scene_code.extend(code)
    return base
