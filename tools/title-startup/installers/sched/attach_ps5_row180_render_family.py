"""Checked producer, retirement, and binding guards for the early 063EF5E0 family."""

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


import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_PREPARE = b"skylinevice_prepare_row180_render_family"
_RETIRE = b"skylinevice_retire_row180_render_family"
_GUARD = b"skylinevice_guard_row180_render_family"
EXPORTS = (_PREPARE, _RETIRE, _GUARD)

_FACTORIES = (
    (0x063EF72D, "e85ea20dfb4883c4204c8d6d", 0),
    (0x063EF78B, "e800a20dfb4883c4208b352a", 1),
    (0x063EF7C3, "e848c447fd4883c410488b15", 2),
    (0x063EF7F1, "e84ae3f6fa8b35c8b19d0548", 3),
    (0x063EF82A, "e8e1c347fd4883c410488b15", 4),
    (0x063EF84E, "e8ede2f6fa4c892b48890553", 5),
    (0x063EF8A1, "e8eaa00dfb4883c420c5f857", 6),
    (0x063EF8F8, "e893a00dfb4883c4208b35c9", 7),
    (0x063EF930, "e8dbc247fd4883c410488b15", 8),
    (0x063EF954, "e8e7e1f6fa8b3575b09d0548", 9),
    (0x063EF98B, "e880c247fd4883c410488b15", 10),
    (0x063EF9B0, "e88be1f6fa488905140c9c05", 11),
)

_RETIREMENT = (
    (0x04179A6B, "488b3d3e6bc307", 0),
    (0x04179ABB, "488b3d266bc307", 1),
    (0x063F0D3C, "488b3d659c9d05", 2),
    (0x063F0CDE, "488b1dbb9c9d05", 3),
    (0x063F0DB6, "488b3dfb9b9d05", 4),
    (0x063F0D58, "488b1d519c9d05", 5),
    (0x04179A9B, "488b3de6e3c307", 6),
    (0x04179AAB, "488b3ddee3c307", 7),
    (0x063F0EAA, "488b3d07f79b05", 8),
    (0x063F0E4C, "488b1d6df79b05", 9),
    (0x063F0E30, "488b3d91f79b05", 10),
    (0x063F0DD2, "488b1df7f79b05", 11),
)

_READS = (
    (0x00925736, "488b0d73ae480b", 0),
    (0x009258BC, "488b0dedac480b", 0),
    (0x03235178, "488b053158b908", 5),
    (0x032351BA, "488b05e757b908", 2),
    (0x032359A9, "488b1500acb708", 0),
    (0x03235AE8, "488b15c1aab708", 0),
    (0x03235B6C, "488b153daab708", 0),
    (0x063F4620, "4e488b3580639d05", 2),
    (0x063F4639, "488b3570639d05", 5),
    (0x063F4676, "488b1523639d05", 3),
    (0x063F51F6, "488b35bbb39b05", 8),
    (0x063F520F, "488b35b2b39b05", 10),
    (0x063F523C, "488b157db39b05", 9),
    (0x063F5295, "488b051cb39b05", 8),
    (0x063F52F2, "488b15d7b29b05", 11),
    (0x063F6737, "488b358a9e9b05", 10),
    (0x063F683C, "488b3d859d9b05", 10),
    (0x063F699E, "488b05239c9b05", 10),
    (0x063F7FD2, "488b3def859b05", 10),
    (0x063FAA1C, "40488b3da45b9b05", 10),
    (0x063FB3D4, "4c8b3dcdf59c05", 2),
    (0x063FB464, "488b354df59c05", 4),
    (0x063FB62C, "488b1d75f39c05", 2),
    (0x063FB6BD, "488b3df4f29c05", 4),
    (0x063FC0EA, "488b05d7449b05", 10),
    (0x063FCA4E, "488b3d733b9b05", 10),
    (0x06401A37, "488b056a8f9c05", 2),
    (0x06402222, "488b0d7f879c05", 2),
    (0x0640294D, "488b0d64809c05", 4),
    (0x06403557, "488b3d6ad09a05", 10),
    (0x0640364B, "488b3566cf9a05", 8),
    (0x06403652, "488b156fcf9a05", 10),
    (0x06403A43, "4c8b355e6f9c05", 2),
    (0x06403AD4, "4c8b15dd6e9c05", 4),
    (0x0640456D, "488b0554c09a05", 10),
    (0x064058B3, "488b35ee509c05", 2),
    (0x064058F7, "488b35ba509c05", 4),
    (0x0640593B, "488b356eac9a05", 0),
    (0x06405985, "488b352cac9a05", 8),
    (0x064059C9, "488b35f8ab9a05", 10),
    (0x06407499, "488b3528919a05", 10),
    (0x0640757C, "488b3d45909a05", 10),
    (0x0640A1B6, "488b3d0b649a05", 10),
    (0x0640A876, "4c8b052b019c05", 2),
    (0x0640A927, "488b3d8a009c05", 4),
    (0x0640A9F6, "488b05abff9b05", 2),
    (0x0640AA7F, "488b3532ff9b05", 4),
    (0x0640CFDE, "488b3de3359a05", 10),
    (0x0640D852, "488b0d4fd19b05", 2),
    (0x0640D919, "4c8b0598d09b05", 4),
    (0x0640DA29, "4c8b1d78cf9b05", 2),
    (0x0640DACE, "488b35e3ce9b05", 4),
    (0x0640EE43, "488b357e179a05", 10),
    (0x0640EF06, "488b35bb169a05", 10),
    (0x0640F7C0, "488b3d010e9a05", 10),
    (0x0640FFE4, "488b3dbda99b05", 2),
    (0x06410080, "488b1531a99b05", 4),
    (0x06410149, "4c8b2d58a89b05", 2),
    (0x064101D5, "4c8b05dca79b05", 4),
    (0x06410E8F, "488b3532f79905", 10),
    (0x06411891, "4c8b1d10919b05", 2),
    (0x06411930, "488b1d81909b05", 4),
    (0x06412FE1, "488b35e0d59905", 10),
    (0x06413523, "4c8b1d7e749b05", 2),
    (0x064135B0, "488b3d01749b05", 4),
    (0x06414376, "488b0d6bc29905", 1),
    (0x06414507, "488b057a399a05", 6),
    (0x06414545, "488b0544399a05", 7),
)


_VIEWS = (3, 5, 9, 11)


def install_row180_render_family(
    scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes, *, bound_reads=()
):
    """An admitted native binding fragment may claim its exact original load sites."""
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "retire": export_iat_rva(_RETIRE),
        "guard": export_iat_rva(_GUARD),
    }
    bound_reads = frozenset(bound_reads)
    if not bound_reads <= {site for site, _, _ in _READS}:
        raise ValueError("Unknown 063EF5E0 binding replacement")
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected renderer-family bytes at ELF {site:#x}")

    def begin(site, original, index):
        check(site, original)
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        thunk = _Thunk(addr, _pe(site), original, iats)
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        return thunk

    check(0x064D5B74, "e8679af1ff")
    check(0x063EF5E0, "554889e541574156")
    check(0x063F0C74, "e967e9ffff")
    check(0x0135E038, "cd41")
    for site, window, index in _FACTORIES:
        check(site + 5, window[10:])
        thunk = begin(site, window[:10], index)
        thunk.emit("488b9424000200004889e9")  # Saved arguments and original RBP.
        thunk.image()
        thunk.call("prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        if index in _VIEWS:
            thunk.emit("83f804")
            thunk.rel("0f84", "stock")  # Real null-root diagnostic.
        thunk.emit("83f805")
        thunk.rel("0f84", "view_failed")
        thunk.emit("83f801")
        thunk.rel("0f84", "sidecar")
        thunk.emit("83f803")
        thunk.rel("0f85", "reject")
        thunk.at("sidecar")
        thunk.emit("31c0")  # The title slot stays vacant for a native resource.
        thunk.keep_result()
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        thunk.replay(1, 5)
        thunk.at("view_failed")
        thunk.restore()
        thunk.emit("cd410f0b")
        fragment.extend(thunk.finish())

    for entries, key in ((_RETIREMENT, "retire"), (_READS, "guard")):
        for site, original, index in entries:
            if key == "guard" and site in bound_reads:
                check(site, original)
                continue
            thunk = begin(site, original, index)
            if key == "guard":
                thunk.emit(b"\xba" + struct.pack("<I", site))
            thunk.image()
            thunk.call(key)
            thunk.emit("84c0")
            thunk.rel("0f84", "reject")
            thunk.restore()
            size = len(bytes.fromhex(original))
            thunk.replay(size - 4, size)
            fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
