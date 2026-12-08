"""Entry replacement for the four staged ped-skinning workspace queues."""
import struct
from types import SimpleNamespace

from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE
from installers.symbols import sym
from installers.ui.attach_ps5_ui_composite import _tls_context
from installers.vkcore.attach_ps5_row181_mirror import _Thunk

EXPORT = b"skylinevice_flush_skin_workspace_uploads"
EXPORTS = (EXPORT,)
STOCK = "554889e54157"
SHIFT = 0x10000


def install_skin_flush(scene, rva, iat, retarget):
    site = sym("FlushRetailPedSkinningWorkspaceUploads") + SHIFT
    t = _Thunk(rva + len(scene))
    t.code.extend(_SAVE)
    stock = []
    _tls_context(SimpleNamespace(emit=t.raw, rel=t.rel), require_absent=False)
    from installers.ui.attach_ps5_ui_composite import CTX_SLOT
    t.raw("4883b8" + struct.pack("<I", CTX_SLOT).hex() + "00")
    stock.append(t.branch("0f85"))
    t.rel("488d3d", 0)
    t.rel("ff15", iat(EXPORT))
    t.raw("83f80174020f0b")  # Export logs every failure synchronously.
    t.code.extend(_RESTORE)
    t.raw("c3")
    t.bind(stock)
    t.code.extend(_RESTORE)
    t.raw(STOCK)
    t.rel("e9", site + len(bytes.fromhex(STOCK)))
    retarget(site, STOCK, t.base, b"\xe9")
    scene.extend(t.code)
