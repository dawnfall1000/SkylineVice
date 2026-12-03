"""Install the checked CPU record grow for the two deferred-graph lanes."""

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

_FINISH = b"skylinevice_finish_deferred_graph_record_growth"
EXPORTS = (_FINISH,)


def install_deferred_graph_records(scene_code, scene_code_rva, export_iat_rva,
                                   app_retarget, read_bytes):
    def check(elf, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(blob)) != blob:
            raise ValueError(f"Unexpected deferred graph record bytes at ELF {elf:#x}")

    check(0x0394C668, "488d3df134aa07be401f0000e887b0c8fee9cefeffff")
    check(0x0394C694, "488d3dd534aa07be401f0000e85bb0c8feeb81")
    check(0x025D770A, "4989fe89f789f3be0400000048c1e704e8e189fffd")
    check(0x025D7731, "4989460841891e4883c4085b415e415f5dc3")
    check(0x025D775E, "e83dd5dcfd")
    check(0x003A4CA0, "554889e541574156415453")

    # Keep the allocator CALL and all original return addresses in place.
    # After allocation, RAX is the candidate and R14/EBX are owner/capacity.
    site, original = 0x025D771F, "418b56044885d2"
    check(site, original)
    target = scene_code_rva + len(scene_code)
    thunk = _Thunk(target, _pe(site), original, {"finish": export_iat_rva(_FINISH)})
    thunk.emit("4889ee4c89f24889c14189d8")  # RSI=RBP, RDX=R14, RCX=RAX, R8D=EBX.
    thunk.image()
    thunk.call("finish")
    thunk.emit("84c0")
    thunk.rel("0f84", "stock")
    thunk.restore()
    thunk.resume(0x025D7738)
    thunk.at("stock")
    thunk.restore()
    thunk.replay()
    fragment = thunk.finish()
    app_retarget(_pe(site), original, target, b"\xe9")
    scene_code.extend(fragment)
