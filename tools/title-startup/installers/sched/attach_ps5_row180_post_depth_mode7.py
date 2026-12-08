"""Shared guest-TLS frame selector (used by attach_ps5_row180_smh).

Phase 2 (banks): the row-180 post-depth mode-7 owner is gone. Its factory
(025CEE5D call 02F3FB60), retire, the two 0133E600 maps, the closes, the
range check and the ingress/child/cache guards run stock: 02F3FB60 builds the
three 0x28000 x 0x10 lanes through the shared bank-ring owners.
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

_BASE = 0x10000


def _frame(t):
    # Match the generated .gtcode helper: Windows static TLS index from the
    # PE32+ directory, TLS vector from TEB+0x58, guest FS base = block+0x1340.
    # Only the confirmed zero callback mode is supported. Never skip a nonzero
    # original 0133EC84 callback and then claim a successful mapping.
    t.rel("48833d", sym("ArenaAttachGlobal934") + _BASE - 1)
    t.emit("00")
    t.rel("0f85", "reject")
    t.image()
    t.emit("8b473c8b8407d000000085c0")   # TLS directory RVA from NT headers
    t.rel("0f84", "reject")
    t.emit("488b4407108b00654c8b1425580000004d85d2")
    t.rel("0f84", "reject")
    t.emit("498b04c24885c0")
    t.rel("0f84", "reject")
    t.emit("f6805012000006")             # native block + 0x1340 - 0xf0
    t.rel("0f84", "main_frame")
    t.rel("488b05", sym("g_retailApplicationRootSerialPointer") + _BASE)
    t.emit("4885c0")
    t.rel("0f84", "reject")
    t.rel("e9", "read_frame")
    t.at("main_frame")
    t.rel("488d05", sym("Row180PostDepthMode7FrameGlobal46") + _BASE)
    t.at("read_frame")
    t.emit("448b00")                     # r8d = exact TLS-selected frame
