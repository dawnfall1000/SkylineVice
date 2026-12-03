"""Post-group seeded fallback bank: one producer cut, owner-qualified reader frontiers."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk

SHIFT = 0x10000
EXPORTS = (b"skylinevice_postgroup_sites",)
PRODUCE, READ, RETIRE = range(3)
REJOIN = 0x031140DC

# Direct census scope, excluding the separately owned NV12 pair. Map each
# literal site to the applicable installed cut(s), NOT a native admission.
_SITES_BY_SINK = {
    0x01BCB3A0: (0x00ABE57A, 0x0135775B, 0x013582FB, 0x014C9CA1, 0x01BC8155,
                 0x01BC82E6, 0x01BCC00A, 0x01BCC1AC, 0x025D59FD, 0x02C1F3F5,
                 0x040D4561, 0x040D479B, 0x04167001),
    0x014C9990: (0x011C2FC3, 0x014C97A0, 0x014C98E0, 0x014CA090, 0x03305304,
                 0x03305734, 0x03305EE4, 0x03307868, 0x03950ACB),
    0x01BCBCD0: (0x0184DDFE, 0x01BC3EC4, 0x041E47D3, 0x06525D03),
    0x040D4180: (0x01BC668C, 0x0386A8FE, 0x0386A974, 0x03DEB46A, 0x03DEB4C4),
    0x0135DB40: (0x025D3512, 0x025D3538, 0x025D355E, 0x029A1F97, 0x031140D7),
    0x01BC71C0: (0x0184DE42, 0x0386A7B4),
    0x08516FE0: (0x01BC7213, 0x0386A926),
    0x08517340: (0x01BC7313, 0x08517100),
    0x025D58D0: (0x029A1F6B, 0x031140A6),
    0x02C1F370: (0x03113EC7, 0x03113FEB),
    0x01BC9780: (0x01BC8981,),
}
SITES = {site: sink for sink, members in _SITES_BY_SINK.items() for site in members}
_SHARED_CUTS = {
    0x01BCB3A0: (0x01BCB3A0,),
    0x014C9990: (0x014C9BB4,),
    0x01BCBCD0: (0x01BCBCD8,),
    0x0135DB40: (0x0135DB40,),
    0x01BC71C0: (0x01BC71C0,),
    0x025D58D0: (0x025D58D0,),
    0x02C1F370: (0x02C1F6AE, 0x01375859),
    0x01BC9780: (0x01BC9780,),
}
OWNER_WINDOWS = {site: _SHARED_CUTS.get(sink, ()) for site, sink in SITES.items()}
OWNER_WINDOWS.update({
    0x01BC668C: (0x01BC6540, 0x03869A06),
    0x01BC7213: (0x01BC71C0,),
    0x01BC7313: (0x01BC71C0,),
    0x08517100: (0x01BC71C0, 0x0386A690),
    **{s: _SHARED_CUTS[SITES[s]] + (0x0386A690, 0x06480424) for s in
       (0x01BC8155, 0x01BC82E6, 0x0386A7B4, 0x040D4561, 0x040D479B)},
    **{s: (0x0386A690, 0x06480424) for s in (0x0386A8FE, 0x0386A926, 0x0386A974)},
    **{s: (0x0386ED5A,) for s in (0x03DEB46A, 0x03DEB4C4)},
    0x01BC8981: (0x01BC9780, 0x0386ED5A),
    **{s: (0x0135DB40, 0x025D3426, 0x025D3458, 0x025D3483, 0x025D34FA)
       for s in (0x025D3512, 0x025D3538, 0x025D355E)},
})

CUTS = (
    (0x031140A6, "e825184cff", PRODUCE),
    (0x0330C6A0, "554889e553", RETIRE),
    (0x00926641, "488b151803330c", READ),
    (0x036B612F, "488b152a085a09", READ),
    (0x036B6166, "488b15f3075a09", READ),
    (0x062F8412, "488b052fe59506", READ),
    (0x062F845A, "488b05e7e49506", READ),
    (0x062F85BA, "488b0587e39506", READ),
    (0x062F8602, "488b053fe39506", READ),
)
# The admitted pair copies the original live source; verify the recipe producer,
# the skipped region including the alias transfer, and both stock publications.
WINDOWS = tuple((site, raw) for site, raw, _ in CUTS) + (
    (0x03114052, "4c8d95b0fdffff488d8dd0fdffffc5f9efc0668905e528b40931db4c891148c7410810000000c5fa7f4110c4c17a7f024889591d4883ec08bf01000000be10000000ba0100000041b8880100004531c953536a2d"),
    (0x031140AB, "4883c420488b159228b40948b900000000ffffffff488db5c4fdffff4889c74889058f28b40948890e895e08e8649a24fe"),
    (0x031140DC, "448b3d5924b4094889055e28b409"),
    (0x03115858, "e813e5ffff"),  # exact caller of the seed producer
    (0x03113E64, "4889dfe844530dff4c8d355527b409ba000200004889de4c89f7e8bd39e505c5f9efc0c5fa7f431048c7431d000000004c893348c74308000200004883ec08be2000000031db488d3dd726b4094c8d85d0fdffffba1000000031c941b9040100006a00e8a4b4b0ff"),
    (0x03113FCE, "ba1000000031c9488d3dec27b409be010000004531c041b90401000053e880b3b0ff"),
    (0x020819B1, "488d0dd04bbd0a4a398cf34055000074304a898cf340550000"),
    (0x0330C6B4, "e8d7feffff"), (0x0330C6E2, "e8a9feffff488b3d5aa29409"),
    # Package 07 evidence only. Both branches carry borrowed storage; no patch.
    (0x0184DB13, "488b7f404885ff0f85f3020000807b71017571488b05bbae6c0a488b15bcae6c0a488d4d90"),
    (0x0184DB70, "4889411048895118488d45c0ba01000000c7412000000000c6412400c5fa7f006a00e966020000"),
    (0x0184DD7D, "e82e9898ff84c0740f488b7b60e8d1353d0148894348eb03498b0631ff4885c0746b8b8d7cffffffc5f9efc0c5fa7f4590488945a048894da8897db0c645b400"),
    (0x0184DDFB, "415250e8cdde37004883c4104889c748897b404885ff745c48837b50007536"),
    (0x0184DE42, "e879933700488943504885c07417488b0db1ab6c0ab0014885c97413c6815107000000eb0a4889dfe8911e000031c0"),
    (0x01BCC6DF, "4885f60f841d010000488b461041c1ed0e4885c00f94c14420e980f9010f845f1300004885c00f845813000048894718b001"),
    (0x064F1765, "488d3dd472a205e8effb72fc4885c04889056d72a20548891d6e72a205"),
)


def build_thunk(base, site, raw, iat, op, *, rejoin=REJOIN + SHIFT):
    """Bridge SysV (image, operation, spill*, original RBP), preserving stock inputs."""
    t = _Thunk(base, site, raw, {"sites": iat})
    t.emit("488b9424000200004889e9")
    t.image()
    t.emit(b"\xbe" + struct.pack("<I", op))
    t.call("sites")
    if op == PRODUCE:
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.emit("4883c420b800000000")  # caller's stack-argument cleanup, null alias publication
        t.rel("e9", rejoin)
        t.at("stock")
        t.restore()
        # Push the original return word, not a thunk return, without losing RAX.
        t.emit("50")
        t.rel("488d05", site + 5)
        t.emit("48870424")
        t.rel("e9", site + 5 + struct.unpack_from("<i", t.original, 1)[0])
    else:
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        if op == READ:
            t.replay(3, 7)
        else:
            t.replay()
    return t.finish()


def install_postgroup_sites(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, raw in WINDOWS:
        expected = bytes.fromhex(raw)
        if read_bytes(elf + SHIFT, len(expected)) != expected:
            raise ValueError(f"Unexpected post-group sites window at ELF {elf:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    fragment, pending = bytearray(), []
    for elf, raw, op in CUTS:
        rva = elf + SHIFT
        base = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_thunk(base, rva, raw, iat, op))
        pending.append((rva, raw, base, b"\xe9"))
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(pending)
