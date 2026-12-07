"""Checked late row 180 declarations, scalar consumers and first-use guards."""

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


_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row180_late_effect",
    "semantic": b"skylinevice_row180_late_semantic",
    "native": b"skylinevice_row180_late_effect_native",
    "studio_recipes": b"skylinevice_prepare_row180_studio_recipes",
    "ped_allocate": b"skylinevice_allocate_row180_ped_head",
    "ped_retire": b"skylinevice_retire_row180_ped_head",
}
EXPORTS = tuple(_SYMBOLS.values())
GROUPS = ("studio_shot", "im", "puddle_detect", "ped_head")


def install_row180_late_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                               *, groups=GROUPS):
    """Append scoped hooks with stock failure paths and existing state writes."""
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}
    if any(group not in GROUPS for group in groups):
        raise ValueError("Unknown row 180 late effect group")

    def install(elf, stock, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code), _pe(elf), stock, iats)
        emit(thunk)
        code = thunk.finish()
        app_retarget(_pe(elf), stock, thunk.base, b"\xe9")
        scene_code.extend(code)

    def replay(thunk, reloc=None):
        if thunk.original[0] != 0xe8:
            if reloc is None:
                thunk.replay()
            else:
                thunk.replay(3, reloc)
            return
        end = thunk.site + 5
        target = end + struct.unpack_from("<i", thunk.original, 1)[0]
        thunk.emit("50")
        thunk.rel("488d05", end)
        thunk.emit("48870424")
        thunk.rel("e9", target)

    def declare(elf, stock, lane, rejoin, *, selector=None):
        def emit(thunk):
            thunk.emit(b"\xbe" + struct.pack("<I", lane))
            thunk.image()
            thunk.call("prepare")
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")
            thunk.rel("0f82", "stock")
            thunk.restore()
            if selector is not None:
                instruction, field = selector
                thunk.rel(instruction, _pe(field))
            thunk.resume(rejoin)
            thunk.at("stock")
            thunk.restore()
            replay(thunk)

        install(elf, stock, emit)

    def select(elf, stock, lane, rejoin, instruction, field, *, reloc=None):
        def emit(thunk):
            thunk.test_mask("native", 1 << lane)
            thunk.rel("0f84", "stock")
            thunk.restore()
            thunk.rel(instruction, _pe(field))
            thunk.resume(rejoin)
            thunk.at("stock")
            thunk.restore()
            replay(thunk, reloc)

        install(elf, stock, emit)

    def bindings(lane, sites):
        def emit(thunk):
            thunk.emit("89f289fe")  # EDX = class and ESI = key from original lookup.
            thunk.emit(b"\xb9" + struct.pack("<I", lane))
            thunk.image()
            thunk.call("semantic")
            thunk.emit("3d00000100")
            thunk.rel("0f87", "reject")
            thunk.rel("0f84", "stock")
            thunk.keep_result()
            thunk.restore()
            thunk.resume()
            thunk.at("stock")
            thunk.restore()
            replay(thunk)

        for elf in sites:
            stock = (b"\xe8" + struct.pack("<i", sym("LookupClassedFxdbSemanticId") - elf - 5)).hex()
            install(elf, stock, emit)

    def guard(elf, stock, lane, *, reloc=7):
        def emit(thunk):
            thunk.test_mask("native", 1 << lane)
            thunk.rel("0f85", "reject")
            thunk.restore()
            replay(thunk, reloc)

        install(elf, stock, emit)

    def presence(elf, stock, lane):
        """`cmp qword [root],0` read only as an effect-presence flag.

        A native declaration means the stock lookup would have found the effect
        (the declaration bridge returns native only when the stock root is null and
        the mounted catalog contains the effect), so the flag consumers must see
        "present". Native: `cmp rsp,0` after the flag restore gives ZF=0 CF=0 OF=0
        SF=0, the same ZF/CF/SF/OF as the stock compare against a nonnull user
        pointer. Otherwise the original compare is replayed.
        """
        def emit(thunk):
            thunk.test_mask("native", 1 << lane)
            thunk.rel("0f84", "stock")
            thunk.restore()
            thunk.emit("4883fc00")
            thunk.resume()
            thunk.at("stock")
            thunk.restore()
            replay(thunk, 8)

        install(elf, stock, emit)

    if "studio_shot" in groups:
        declare(sym("RequireRetailRow180StudioShotEffect"), "e89e98fa00", 0, sym("Row180LateEffectsRow180LateEffectsSite2"),
                selector=("8a15", sym("Row180LateEffectsRow180LateEffectsGlobal93")))
        bindings(0, (sym("Row180LateEffectsRow180LateEffectsSite26"), sym("Row180LateEffectsRow180LateEffectsSite27"), sym("Row180LateEffectsRow180LateEffectsSite28"), sym("Row180LateEffectsRow180LateEffectsSite29")))

        def studio_recipes(thunk):
            thunk.image()
            thunk.call("studio_recipes")
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")
            thunk.rel("0f82", "stock")
            thunk.restore()
            thunk.resume(sym("Row180LateEffectsStudioRecipesSite30"))  # Keep the original lock and allocator unwind.
            thunk.at("stock")
            thunk.restore()
            replay(thunk, 7)

        install(sym("Row180LateEffectsRow180LateEffectsAnchor3"), "488b056c8ca405", studio_recipes)
        for elf, stock in (
            # Guard original paths that enter after the grouped CPU producer.
            (sym("Row180LateEffectsRow180LateEffectsAnchor31"), "488b3d898ca405"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor32"), "4c8b0dd68ba405"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor33"), "4c8b05f98aa405"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor34"), "488b3df189a405"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor35"), "488b3d4e89a405"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor36"), "4c8b05e388a405"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor37"), "488b0548ecdb08"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor38"), "488b05dae6db08"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor39"), "488b05d7e0db08"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor40"), "488b058881a105"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor41"), "488b05697ca105"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor42"), "488b058d77a105"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor43"), "488b057164a105"),
        ):
            guard(elf, stock, 0)

    if "im" in groups:
        # Skip only publication of the stock effect pointer. Both TLS scope
        # removal arms run before the first selector is consumed at 064D74E8.
        declare(sym("RequireRetailRow180LateImmediateEffect"), "e80b1b47fd", 1, sym("Row180LateEffectsRow180LateEffectsSite5"))
        select(sym("Row180LateEffectsRow180LateEffectsAnchor6"), "0fb798f80c0000", 1, sym("Row180LateEffectsRow180LateEffectsSite7"), "0fb605", sym("Row180LateEffectsRow180LateEffectsGlobal8"))
        select(sym("Row180LateEffectsRow180LateEffectsAnchor9"), "43813cbec4a8be8c", 1, sym("Row180LateEffectsRow180LateEffectsSite10"), "440fb63d", sym("Row180LateEffectsRow180LateEffectsGlobal11"))
        select(sym("Row180LateEffectsRow180LateEffectsAnchor12"), "488b15b228a405", 1, sym("Row180LateEffectsRow180LateEffectsSite13"), "0fb605", sym("Row180LateEffectsRow180LateEffectsGlobal14"),
               reloc=7)
        # Leave the actual title parameter-name hashing and stores in place.
        bindings(1, (sym("Row180LateEffectsRow180LateEffectsSite44"), sym("Row180LateEffectsRow180LateEffectsSite45"), sym("Row180LateEffectsRow180LateEffectsSite46"), sym("Row180LateEffectsRow180LateEffectsSite47"), sym("Row180LateEffectsRow180LateEffectsSite48"),
                     sym("Row180LateEffectsRow180LateEffectsSite49"), sym("Row180LateEffectsRow180LateEffectsSite50"), sym("Row180LateEffectsRow180LateEffectsSite51"), sym("Row180LateEffectsRow180LateEffectsSite52"), sym("Row180LateEffectsRow180LateEffectsSite53"),
                     sym("Row180LateEffectsRow180LateEffectsSite54"), sym("Row180LateEffectsRow180LateEffectsSite55")))
        for elf, stock in (
            (sym("Row180LateEffectsRow180LateEffectsAnchor56"), "488b05544dd20a"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor57"), "488b059325590a"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor58"), "488b051822590a"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor59"), "488b05a175db08"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor60"), "488b052172db08"),
        ):
            guard(elf, stock, 1)
        # 01987B40 (GenerateMips) and 02BB7418 read the im root only as the
        # "compute arm present" flag. r27-t3: the arms they select, 01987BE0 (compute)
        # and 08540930 (library), are now served by the native mip-generation owner
        # (startup_mipgen.rs, cuts in attach_ps5_reader_draws.py), so the flag is
        # lowered to "present" exactly like 03868823; unclaimed (stock) textures
        # replay the stock arm through the same entries.
        for elf, stock in (
            (sym("GenerateTextureMips_ImCompute"), "48833d602a590a00"),
            (sym("PyramidSlotMipGenerationLoop_imPresence"), "48833d8831360900"),
        ):
            presence(elf, stock, 1)
        # r26-s1: the shared keyed target entries 03868800 and 03DEB340 read the im
        # root only to choose the usage word (0xA8/0x88 with the mip-capable bit when
        # im exists). The r25 witness stopped here (row 180, 038648A0 -> 03868800, LUT
        # 0D6FF3F8, quality 1). Lower the read to the stock-equivalent "present".
        for elf, stock in (
            (sym("Row180LateEffectsRow180LateEffectsAnchor63"), "48833d7d1d6b0800"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor64"), "48833d4df2120800"),
        ):
            presence(elf, stock, 1)

    if "puddle_detect" in groups:
        declare(sym("Row180LateEffectsRow180LateEffectsAnchor15"), "e83f524201", 2, sym("Row180LateEffectsRow180LateEffectsSite16"),
                selector=("8a0d", sym("Row180LateEffectsRow180LateEffectsGlobal94")))
        bindings(2, (sym("Row180LateEffectsRow180LateEffectsSite65"), sym("Row180LateEffectsRow180LateEffectsSite66")))
        # Retain prefix resources and the independent CPU warmup at 02523E64.
        guard(sym("Row180LateEffectsRow180LateEffectsAnchor17"), "48833d1b1ec90a00", 2, reloc=8)
        guard(sym("Row180LateEffectsRow180LateEffectsAnchor18"), "4c8b35241cc90a", 2)

    if "ped_head" in groups:
        declare(sym("Row180LateEffectsRow180LateEffectsAnchor19"), "e8871ffb00", 3, sym("Row180LateEffectsRow180LateEffectsSite20"),
                selector=("8a05", sym("Row180LateEffectsRow180LateEffectsGlobal95")))
        select(sym("Row180LateEffectsRow180LateEffectsAnchor21"), "b0ff4d85ff", 3, sym("Row180LateEffectsRow180LateEffectsSite22"), "8a05", sym("Row180LateEffectsRow180LateEffectsGlobal23"))
        bindings(3, (sym("Row180LateEffectsRow180LateEffectsSite67"), sym("Row180LateEffectsRow180LateEffectsSite68"), sym("Row180LateEffectsRow180LateEffectsSite69"), sym("Row180LateEffectsRow180LateEffectsSite70"), sym("Row180LateEffectsRow180LateEffectsSite71"),
                     sym("Row180LateEffectsRow180LateEffectsSite72"), sym("Row180LateEffectsRow180LateEffectsSite73"), sym("Row180LateEffectsRow180LateEffectsSite74"), sym("Row180LateEffectsRow180LateEffectsSite75"), sym("Row180LateEffectsRow180LateEffectsSite76"),
                     sym("Row180LateEffectsRow180LateEffectsSite77"), sym("Row180LateEffectsRow180LateEffectsSite78"), sym("Row180LateEffectsRow180LateEffectsSite79"), sym("Row180LateEffectsRow180LateEffectsSite80"), sym("Row180LateEffectsRow180LateEffectsSite81"),
                     sym("Row180LateEffectsRow180LateEffectsSite82"), sym("Row180LateEffectsRow180LateEffectsSite83"), sym("Row180LateEffectsRow180LateEffectsSite84")))
        def ped_allocate(thunk):
            # Count, stride, source and class come from the original call.
            # ECX and the seventh argument are both zero at this exact cut.
            thunk.emit("85c9")
            thunk.rel("0f85", "reject")
            thunk.emit("4c8b9c24000200004180bbd000000000")
            thunk.rel("0f85", "reject")
            thunk.emit("89f14189d24c89c24889fe4589d0")
            thunk.image()
            thunk.call("ped_allocate")
            thunk.emit("85c0")
            thunk.rel("0f84", "stock")
            thunk.emit("83f801")
            thunk.rel("0f84", "present")
            thunk.emit("83f803")
            thunk.rel("0f85", "reject")
            thunk.restore()
            thunk.emit("b800000000")  # Nullable failure returns false in AL.
            thunk.resume()
            thunk.at("present")
            thunk.restore()
            thunk.emit("b801000000")
            thunk.resume()
            thunk.at("stock")
            thunk.restore()
            replay(thunk)

        install(sym("Row180LateEffectsRow180LateEffectsAnchor24"), "e89c802800", ped_allocate)

        def ped_retire(thunk):
            thunk.emit("4889fe")
            thunk.image()
            thunk.call("ped_retire")
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")
            thunk.restore()
            replay(thunk)  # Release the original CPU shell through stock.

        install(sym("Row180LateEffectsRow180LateEffectsAnchor25"), "e88578e2fc", ped_retire)
        for elf, stock in (
            (sym("Row180LateEffectsRow180LateEffectsAnchor85"), "488b0572ab040b"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor86"), "488b05a6aa040b"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor87"), "488b05b1a8040b"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor88"), "488b0581a7040b"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor89"), "488b0d18fc110b"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor90"), "488b0d4ffb110b"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor91"), "488b0d5d911305"),
            (sym("Row180LateEffectsRow180LateEffectsAnchor92"), "488b0dbe901305"),
        ):
            guard(elf, stock, 3)
