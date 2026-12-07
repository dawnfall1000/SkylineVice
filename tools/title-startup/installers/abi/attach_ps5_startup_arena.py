"""Checked startup arena owner cut (ELF ``0655AFE0``) and arm-flag wiring for the
heap-slab owner (``0847EC30``). Round 22 p6; see ``target/handoff-r22-p6.md``.

``0655AFE0 InitializeStartupDirectMemoryArena`` stock sequence (20 MiB at the
fixed engine address 0xFA00000000, local ``[rbp-0x20]`` holds the address):

  0655B019 call sceKernelReserveVirtualRange(&[rbp-20], 0x1400000, 0x10000, 0x400090)
  0655B024 call sceKernelGetDirectMemorySize
  0655B042 call sceKernelAllocateDirectMemory(0, size, 0x1400000, 0x10000, 11, &[rbp-28])
  0655B06A call sceKernelMapDirectMemory(&[rbp-20], 0x1400000, 2, [rbp-28], 0x10000, 0x400010)
  0655B075 mov rdi,[rbp-0x20]; mov [0C05C1E8],rdi   <- publishes the backing

The window ``0655B019..0655B075`` (0x5C bytes, no external jump target) becomes
one call of ``skylinevice_startup_arena_backing`` (sv_core::startup_core_backing:
checked loader claim + commit of exactly 0xFA00000000+20 MiB). RAX = base is
written to ``[rbp-0x20]`` and the stock code rejoins at ``0655B075``. A zero result
takes the stock fatal edge (``INT 41; ud2``). The window also covers the stock
``INT 41`` failure stubs, so the failure behaviour of every removed call is the
same abort.

Arm flags (attach() keyword and CLI, default off; unarmed = no patch, stock
bytes, slab export absent from the import table):
  --arm-startup-arena  -> 0655AFE0 cut
  --arm-heap-slab      -> 0847EC30 cut (attach_ps5_heap_slab)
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

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.abi import attach_ps5_heap_slab as _slab

_ARENA_SYMBOL = b"skylinevice_startup_arena_backing"  # already in the arena export list

ARENA_WINDOW = (
    sym("call_sceKernelReserveVirtualRange_655b019"),
    "e8c2b9a002" "85c07402cd41"                        # Reserve + test + INT 41
    "e8d7b9a002"                                       # GetDirectMemorySize
    "4c8d4dd8ba00004001b9000001004889c641b80b00000031ff"   # Allocate args
    "e8a9b9a00285c07402cd41"                           # Allocate + test + INT 41
    "4c8b45d8488d7de0be0000400141b900000100ba02000000b910004000"  # Map args
    "e8a1b9a00285c07402cd41",                          # Map + test + INT 41
)
ARENA_REJOIN = sym("startup_arena_continue_with_host_backing")
ARENA_ANCHORS = (
    (sym("InitializeStartupDirectMemoryArena"), "554889e54156534883ec20"),             # prologue
    (sym("StartupArenaArenaAnchorsAnchor4"), "48b80000000" "0fa000000488907"),      # [rdi] = 0xFA00000000
    (ARENA_REJOIN, "488b7de048893d6811b005"),           # reads [rbp-20], publishes it
    (sym("startup_arena_after_publication"), "498b06483b45e875"),                   # stack guard check
)


def export_names(arm_heap_slab=False):
    """Export names the armed cuts add to the import table (documented additions).
    The arena export `skylinevice_startup_arena_backing` is already always present."""
    return tuple(_slab.EXPORTS) if arm_heap_slab else ()


def install_startup_arena(scene_code, scene_code_rva, export_iat_rva,
                          app_retarget, read_instructions):
    for site, stock in (*ARENA_ANCHORS, ARENA_WINDOW):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected startup arena bytes at ELF {site:#010x}")
    site, stock = ARENA_WINDOW
    entry = scene_code_rva + len(scene_code)
    t = _Thunk(entry, _pe(site), stock, {"backing": export_iat_rva(_ARENA_SYMBOL)})
    t.call("backing")
    t.emit("4885c0")                    # test rax,rax
    t.rel("0f84", "failed")             # zero: stock fatal edge
    t.keep_result()                     # saved RAX = backing base
    t.restore()
    t.emit("488945e0")                  # mov [rbp-0x20],rax (stock local, read at 0655B075)
    t.rel("e9", _pe(ARENA_REJOIN))
    t.at("failed")
    t.restore()
    t.emit("cd410f0b")                  # INT 41; ud2
    fragment = t.finish()
    app_retarget(_pe(site), stock, entry, b"\xe9")
    scene_code.extend(fragment)


def install_memory_owners(scene_code, scene_code_rva, export_iat_rva,
                          app_retarget, read_instructions, *,
                          arm_startup_arena=False, arm_heap_slab=False):
    """Install every armed memory-owner cut; unarmed ones leave stock bytes alone."""
    if arm_startup_arena:
        install_startup_arena(scene_code, scene_code_rva, export_iat_rva,
                              app_retarget, read_instructions)
    if arm_heap_slab:
        _slab.install_heap_slab(scene_code, scene_code_rva, export_iat_rva,
                                app_retarget, read_instructions)
