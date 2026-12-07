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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk

SHIFT = 0x10000
EXPORTS = (b"skylinevice_postgroup_sites",)
PRODUCE, READ, RETIRE = range(3)
REJOIN = sym("PostgroupSitesRejoin")

# Direct census scope, excluding the separately owned NV12 pair. Map each
# literal site to the applicable installed cut(s), NOT a native admission.
_SITES_BY_SINK = {
    sym("AllocateRendererResourceRegistryEntry"): (sym("PostgroupSitesSitesBySinkSite21"), sym("PostgroupSitesSitesBySinkSite22"), sym("PostgroupSitesSitesBySinkSite23"), sym("PostgroupSitesSitesBySinkSite24"), sym("PostgroupSitesSite125"),
                 sym("PostgroupSitesSite126"), sym("PostgroupSitesSitesBySinkSite27"), sym("PostgroupSitesSitesBySinkSite28"), sym("CallStateBlockInitInGridRootCtor"), sym("PostgroupSitesSitesBySinkSite30"),
                 sym("PostgroupSitesSite128"), sym("PostgroupSitesSite129"), sym("PostgroupSitesSitesBySinkSite33")),
    sym("CreateRetailStructuredBufferWithEmbeddedView"): (sym("PostgroupSitesSitesBySinkSite34"), sym("PostgroupSitesSitesBySinkSite35"), sym("CreateOptionalHalfFloatLutBuffer"), sym("PostgroupSitesSitesBySinkSite37"), sym("PostgroupSitesSitesBySinkSite38"),
                 sym("PostgroupSitesSitesBySinkSite39"), sym("PostgroupSitesSitesBySinkSite40"), sym("PostgroupSitesSitesBySinkSite41"), sym("PostgroupSitesSitesBySinkSite42")),
    sym("CreateRetailTextureBacking"): (sym("CreateBorrowedOwnerFrameTextureBacking"), sym("PostgroupSitesSitesBySinkSite44"), sym("PostgroupSitesSitesBySinkSite45"), sym("PostgroupSitesSitesBySinkSite46")),
    sym("InitTransientTextureBackingNode"): (sym("PostgroupSitesSite77"), sym("Row189VisibilityAttachmentChecksAnchor31"), sym("PostgroupSitesSite132"), sym("PostgroupSitesSite133"), sym("PostgroupSitesSite134")),
    sym("PrimRawviewRaw"): (sym("PostgroupSitesSite135"), sym("PostgroupSitesSite136"), sym("PostgroupSitesSite137"), sym("CreateRetailPostFxFootageStorageView"), sym("PostgroupSitesSitesBySinkSite56")),
    sym("BuildAuxiliaryColorTargetView"): (sym("PostgroupMapAnchorsAnchor13"), sym("PrimTexfamilyStandaloneAnchorsAnchor13")),
    sym("PostgroupSitesSitesBySinkSite8"): (sym("PostgroupSitesSite78"), sym("PostgroupSitesSite131")),
    sym("BuildColorTargetViewDescriptor"): (sym("PrimTexfamilyStandaloneAnchorsAnchor14"), sym("PostgroupSitesSite80")),
    sym("CreateRetailTypedDisplayGridBuffer"): (sym("CreateRetailPostFxFootageStorageBacking"), sym("PostgroupSitesCutsAnchor82")),
    sym("InitializeRetailCountStrideBufferBacking"): (sym("CallInitializeStage3SeededConstantBacking"), sym("CallInitializeStage3Unseeded16ByteBacking")),
    sym("ConstructTextureViewOfExistingBacking"): (sym("PostgroupSitesSite81"),),
}
SITES = {site: sink for sink, members in _SITES_BY_SINK.items() for site in members}
_SHARED_CUTS = {
    sym("AllocateRendererResourceRegistryEntry"): (sym("AllocateRendererResourceRegistryEntry"),),
    sym("CreateRetailStructuredBufferWithEmbeddedView"): (sym("CreateRetailStartupSlotChildConsoleView"),),
    sym("CreateRetailTextureBacking"): (sym("PostgroupMapTexfamilyEntry8Anchor1"),),
    sym("PrimRawviewRaw"): (sym("PrimRawviewRaw"),),
    sym("BuildAuxiliaryColorTargetView"): (sym("BuildAuxiliaryColorTargetView"),),
    sym("CreateRetailTypedDisplayGridBuffer"): (sym("CreateRetailTypedDisplayGridBuffer"),),
    sym("InitializeRetailCountStrideBufferBacking"): (sym("PrimMiscReadViewAnchor3"), sym("PrimMiscRangeCallAnchor4")),
    sym("ConstructTextureViewOfExistingBacking"): (sym("ConstructTextureViewOfExistingBacking"),),
}
OWNER_WINDOWS = {site: _SHARED_CUTS.get(sink, ()) for site, sink in SITES.items()}
OWNER_WINDOWS.update({
    sym("PostgroupSitesSite77"): (sym("CreateRetailColorTargetBacking"), sym("PostgroupSitesSite92")),
    sym("PostgroupSitesSite78"): (sym("BuildAuxiliaryColorTargetView"),),
    sym("PrimTexfamilyStandaloneAnchorsAnchor14"): (sym("BuildAuxiliaryColorTargetView"),),
    sym("PostgroupSitesSite80"): (sym("BuildAuxiliaryColorTargetView"), sym("PrimKeyedtargetTexture")),
    **{s: _SHARED_CUTS[SITES[s]] + (sym("PrimKeyedtargetTexture"), sym("Row180PhG5CutsAnchor31")) for s in
       (sym("PostgroupSitesSite125"), sym("PostgroupSitesSite126"), sym("PrimTexfamilyStandaloneAnchorsAnchor13"), sym("PostgroupSitesSite128"), sym("PostgroupSitesSite129"))},
    **{s: (sym("PrimKeyedtargetTexture"), sym("Row180PhG5CutsAnchor31")) for s in (sym("Row189VisibilityAttachmentChecksAnchor31"), sym("PostgroupSitesSite131"), sym("PostgroupSitesSite132"))},
    **{s: (sym("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor29"),) for s in (sym("PostgroupSitesSite133"), sym("PostgroupSitesSite134"))},
    sym("PostgroupSitesSite81"): (sym("ConstructTextureViewOfExistingBacking"), sym("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor29")),
    **{s: (sym("PrimRawviewRaw"), sym("Row189ResourcesRoot"), sym("Row189ResourcesRoot2"), sym("Row189ResourcesRoot3"), sym("Row189ResourcesInline"))
       for s in (sym("PostgroupSitesSite135"), sym("PostgroupSitesSite136"), sym("PostgroupSitesSite137"))},
})

CUTS = (
    (sym("PostgroupSitesCutsAnchor82"), "e825184cff", PRODUCE),
    (sym("PostgroupSitesCutsAnchor83"), "554889e553", RETIRE),
    (sym("PostgroupSitesCutsAnchor84"), "488b151803330c", READ),
    (sym("PostgroupSitesCutsAnchor85"), "488b152a085a09", READ),
    (sym("PostgroupSitesCutsAnchor86"), "488b15f3075a09", READ),
    (sym("PostgroupSitesCutsAnchor87"), "488b052fe59506", READ),
    (sym("PostgroupSitesCutsAnchor88"), "488b05e7e49506", READ),
    (sym("PostgroupSitesCutsAnchor89"), "488b0587e39506", READ),
    (sym("PostgroupSitesCutsAnchor90"), "488b053fe39506", READ),
)
# The admitted pair copies the original live source; verify the recipe producer,
# the skipped region including the alias transfer, and both stock publications.
WINDOWS = tuple((site, raw) for site, raw, _ in CUTS) + (
    (sym("PostgroupSitesWindowsAnchor99"), "4c8d95b0fdffff488d8dd0fdffffc5f9efc0668905e528b40931db4c891148c7410810000000c5fa7f4110c4c17a7f024889591d4883ec08bf01000000be10000000ba0100000041b8880100004531c953536a2d"),
    (sym("PostgroupSitesWindowsAnchor100"), "4883c420488b159228b40948b900000000ffffffff488db5c4fdffff4889c74889058f28b40948890e895e08e8649a24fe"),
    (sym("PostgroupSitesRejoin"), "448b3d5924b4094889055e28b409"),
    (sym("PostgroupSitesWindowsAnchor102"), "e813e5ffff"),  # exact caller of the seed producer
    (sym("PostgroupSitesWindowsAnchor103"), "4889dfe844530dff4c8d355527b409ba000200004889de4c89f7e8bd39e505c5f9efc0c5fa7f431048c7431d000000004c893348c74308000200004883ec08be2000000031db488d3dd726b4094c8d85d0fdffffba1000000031c941b9040100006a00e8a4b4b0ff"),
    (sym("PostgroupSitesWindowsAnchor104"), "ba1000000031c9488d3dec27b409be010000004531c041b90401000053e880b3b0ff"),
    (sym("PostgroupSitesWindowsAnchor105"), "488d0dd04bbd0a4a398cf34055000074304a898cf340550000"),
    (sym("PostgroupSitesWindowsAnchor106"), "e8d7feffff"), (sym("PostgroupSitesWindowsAnchor107"), "e8a9feffff488b3d5aa29409"),
    # Package 07 evidence only. Both branches carry borrowed storage; no patch.
    (sym("PostgroupMapAnchorsAnchor6"), "488b7f404885ff0f85f3020000807b71017571488b05bbae6c0a488b15bcae6c0a488d4d90"),
    (sym("PostgroupSitesWindowsAnchor109"), "4889411048895118488d45c0ba01000000c7412000000000c6412400c5fa7f006a00e966020000"),
    (sym("PostgroupMapAnchorsAnchor10"), "e82e9898ff84c0740f488b7b60e8d1353d0148894348eb03498b0631ff4885c0746b8b8d7cffffffc5f9efc0c5fa7f4590488945a048894da8897db0c645b400"),
    (sym("PostgroupSitesWindowsAnchor111"), "415250e8cdde37004883c4104889c748897b404885ff745c48837b50007536"),
    (sym("PostgroupMapAnchorsAnchor13"), "e879933700488943504885c07417488b0db1ab6c0ab0014885c97413c6815107000000eb0a4889dfe8911e000031c0"),
    (sym("PostgroupSitesWindowsAnchor113"), "4885f60f841d010000488b461041c1ed0e4885c00f94c14420e980f9010f845f1300004885c00f845813000048894718b001"),
    (sym("PostgroupSitesWindowsAnchor114"), "488d3dd472a205e8effb72fc4885c04889056d72a20548891d6e72a205"),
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
