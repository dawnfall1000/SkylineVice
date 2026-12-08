"""Keep stock row 180 archive and freelist operations on owned mapped memory."""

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

_EXPORTS = {
    "origin": b"skylinevice_row180_freelist_origin",
    "archive": b"skylinevice_check_row180_archive_copy",
    "freelist": b"skylinevice_check_row180_freelist",
}
EXPORTS = tuple(_EXPORTS.values())


def install_row180_arena_consumers(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_bytes):
    base = scene_code_rva + len(scene_code)
    iats = {key: export_iat_rva(symbol) for key, symbol in _EXPORTS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected row 180 arena bytes at ELF {site:#x}")

    def begin(site, original):
        check(site, original)
        entry = base + len(fragment)
        patches.append((_pe(site), original, entry, b"\xe9"))
        return _Thunk(entry, _pe(site), original, iats)

    check(sym("CallRetailModeTwoGeometryArchiveInstanceCopy"), "e8c5264c00e8e0800600")

    # Keep the original cursor reservation and trap on the stock full edge.
    # Bound the memcpy at the call instruction, using the original row in RBX.
    check(sym("ReserveRetailModeTwoGeometryArchiveInstanceBytes"), "f00fc115c63aca0701d63b35ba3aca070f877c020000")
    thunk = begin(sym("call_memcpy_6996412"), "e829145d02")
    thunk.emit("4889fe4889d9")  # RSI = original destination, RCX = archive row.
    thunk.image()
    thunk.call("archive")
    thunk.emit("84c0")
    thunk.rel("0f84", "reject")
    thunk.restore()
    thunk.replay(1, 5)
    fragment.extend(thunk.finish())

    # Substitute only the CPU origin used by the stock row alignment divide.
    thunk = begin(sym("ReadRetailModeTwoGeometryFreeListOrigin"), "488b1d6b2fe807")
    thunk.emit("4889ee")  # RSI = original freelist frame.
    thunk.image()
    thunk.call("origin")
    thunk.emit("4885c0")
    thunk.rel("0f84", "stock")
    thunk.emit("4889c3")  # RBX is the displaced load's destination.
    thunk.restore()
    thunk.resume()
    thunk.at("stock")
    thunk.restore()
    thunk.replay(3, 7)
    fragment.extend(thunk.finish())

    # Both cuts follow the stock capacity branch and are only reached when
    # the shell will actually write links. Preserve both nullable shell paths.
    check(sym("CheckRetailModeTwoGeometryFreeListLinkIndex"), "4181fdffff01007751")
    check(sym("Row180ArenaConsumersRow180ArenaConsumersAnchor6"), "4181ffffff5f007741")
    for site, original, args in (
        (sym("Row180ArenaConsumersRow180ArenaConsumersAnchor7"), "498b4608488b4dc8",
         "498b76084489ea8b4dc84531c0"),  # shell+8, R13D, slot stride, false
        (sym("Row180ArenaConsumersRow180ArenaConsumersAnchor8"), "488b430848894310",
         "488b73084489e2b93000000041b801000000"),  # shell+8, R12D, 48, true
    ):
        thunk = begin(site, original)
        thunk.emit(args)
        thunk.emit("4989e9")  # R9 = original freelist frame.
        thunk.image()
        thunk.call("freelist")
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        thunk.replay()
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
