"""Lifecycle cuts for the post-group map (arena-host/src/startup_postgroup_map.rs).

Three one-shot sites, all ELF VAs (PE RVA = VA + 0x10000). Each thunk saves the
full register file, calls `skylinevice_postgroup_map_note(image, site, frame)`,
restores it and replays the original instruction. Stage-three publication
also arms the native UserService launch-pad notification; the original
UserService poller, not this thunk, consumes it:

* 0449C70B  `mov rbx,[rip+...]` (0DCDBCA0) right after the outer completion helper
            `0449C706 -> 0449D640` returned: the startup group has drained.
* 041E4C7F  `mov word [rax+0x12],3`: install lifecycle stage 3 published
            (RAX = stage object; the thunk passes the saved frame, RAX at +0x40).
* 04498849  `mov rax,[rip+...]` (0DCECDE8) in the stage-3 enter, after its first
            game-state pump `0449A460` returned.

The rest of the file is read-only preflight: windows of the producers the map
lists as uncovered (the recipes decoded by the Rust module) and the texfamily
entry+8 cut they must stay disjoint from.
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
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORT = b"skylinevice_postgroup_map_note"
EXPORTS = (EXPORT,)

# (site, window, replay args, id) -- id is the ELF VA, passed in ESI.
NOTES = (
    (sym("MenuWitnessStartupGroupMainReturn"), "488b1d8ef58309", (3, 7), "outer return"),
    (sym("PublishRetailInstallLifecycleStageThree"), "66c740120300", None, "stage-3 publish"),
    (sym("PostgroupMapNotesAnchor4"), "488b0598458509", (3, 7), "stage-3 enter"),
)
CUTS = tuple((site, window) for site, window, _, _ in NOTES)

# Read-only anchors: (site, window). All are unpatched in the baseline PE and
# in the round-4 stage except 01BCBCD8, which texfamily owns (its JMP is
# checked separately by the test).
ANCHORS = (
    (sym("PostgroupMapAnchorsAnchor5"), "554889e54157"),  # MenuLifecycleFrameTextures entry
    (sym("PostgroupMapAnchorsAnchor6"), "488b7f40"),      # mov rdi,[rdi+0x40] (existing root)
    (sym("PostgroupMapAnchorsAnchor7"), "807b7101"),      # cmp byte [rbx+0x71],1 (fixed arm)
    (sym("PostgroupMapAnchorsAnchor8"), "488b05bbae6c0a"),  # mov rax,[0BF189E8]
    (sym("PostgroupMapAnchorsAnchor9"), "c5fa7e4330"),    # vmovq xmm0,[rbx+0x30] (owner arm)
    (sym("PostgroupMapAnchorsAnchor10"), "e82e9898ff"),    # call 011D75B0
    (sym("PostgroupMapAnchorsAnchor11"), "e8d1353d01"),    # call 02C21360
    (sym("CreateBorrowedOwnerFrameTextureBacking"), "e8cdde3700"),    # call 01BCBCD0 (borrowed cfg)
    (sym("PostgroupMapAnchorsAnchor13"), "e879933700"),    # call BuildAuxiliaryColorTargetView
    (sym("PostgroupMapAnchorsAnchor14"), "554889e54157"),  # AvPlayer output scheduler entry
    (sym("PostgroupMapAnchorsAnchor15"), "e805d8ffff"),    # call 08D555D0
    (sym("PostgroupMapAnchorsAnchor16"), "554889e54156"),  # AvPlayer output pair producer
    (sym("PostgroupMapAnchorsAnchor17"), "e8063ee7f8"),    # call 01BCBCD0 (rcx = 0, flags 0x28)
    (sym("PostgroupMapAnchorsAnchor18"), "e8caf2e6f8"),    # call BuildAuxiliaryColorTargetView
    (sym("cfg_arg_site_081A1290_01BCBCD0"), "e83398a2f9"),    # Bink plane root
    (sym("CreateRetailBinkPlaneTextureView"), "e8f1b7c1fd"),    # AllocateRetailBinkPlaneBacking root
)
TEXFAMILY_ENTRY8 = (sym("PostgroupMapTexfamilyEntry8Anchor1"), "4155415453")


def build_note(base, iat, elf, window, replay, *, site=None):
    site = _pe(elf) if site is None else site
    t = _Thunk(base, site, window, {"note": iat})
    t.image()                              # RDI = image
    t.emit(b"\xbe" + struct.pack("<I", elf))  # ESI = ELF VA of the site
    t.emit("488b942400020000")             # RDX = saved-register frame
    t.call("note")
    t.restore()
    if replay is None:
        t.replay()
    else:
        t.replay(*replay)
    return t.finish()


def install_postgroup_map(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append the thunks after verifying every window; returns the cut count."""
    for elf, window in (*CUTS, *ANCHORS):
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected post-group map bytes at ELF {elf:#010x}")
    iat = export_iat_rva(EXPORT)
    fragment, patches = bytearray(), []
    for elf, window, replay, _ in NOTES:
        base = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_note(base, iat, elf, window, replay))
        patches.append((_pe(elf), window, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
