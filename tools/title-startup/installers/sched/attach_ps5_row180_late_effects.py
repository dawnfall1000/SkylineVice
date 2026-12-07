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
            stock = (b"\xe8" + struct.pack("<i", 0x0299ADE0 - elf - 5)).hex()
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
        declare(0x0299F71D, "e89e98fa00", 0, 0x0299F794,
                selector=("8a15", 0x0A91E9DE))
        bindings(0, (0x0299F7A4, 0x0299F7B7, 0x0299F7CA, 0x0299F7E0))

        def studio_recipes(thunk):
            thunk.image()
            thunk.call("studio_recipes")
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")
            thunk.rel("0f82", "stock")
            thunk.restore()
            thunk.resume(0x064D734C)  # Keep the original lock and allocator unwind.
            thunk.at("stock")
            thunk.restore()
            replay(thunk, 7)

        install(0x064D6ED5, "488b056c8ca405", studio_recipes)
        for elf, stock in (
            # Guard original paths that enter after the grouped CPU producer.
            (0x064D6F18, "488b3d898ca405"),
            (0x064D6FCB, "4c8b0dd68ba405"),
            (0x064D70A8, "4c8b05f98aa405"),
            (0x064D71B0, "488b3df189a405"),
            (0x064D7253, "488b3d4e89a405"),
            (0x064D72BE, "4c8b05e388a405"),
            (0x03160F59, "488b0548ecdb08"),
            (0x031614C7, "488b05dae6db08"),
            (0x03161ACA, "488b05d7e0db08"),
            (0x06507A19, "488b058881a105"),
            (0x06507F38, "488b05697ca105"),
            (0x06508414, "488b058d77a105"),
            (0x06509730, "488b057164a105"),
        ):
            guard(elf, stock, 0)

    if "im" in groups:
        # Skip only publication of the stock effect pointer. Both TLS scope
        # removal arms run before the first selector is consumed at 064D74E8.
        declare(0x064D74B0, "e80b1b47fd", 1, 0x064D74BC)
        select(0x064D74E8, "0fb798f80c0000", 1, 0x064D7515, "0fb605", 0x0BF1A548)
        select(0x064D7547, "43813cbec4a8be8c", 1, 0x064D7722, "440fb63d", 0x0BF1A570)
        select(0x064D7CEF, "488b15b228a405", 1, 0x064D7D22, "0fb605", 0x0A91D630,
               reloc=7)
        # Leave the actual title parameter-name hashing and stores in place.
        bindings(1, (0x064D7525, 0x064D753B, 0x064D7730, 0x064D77CA, 0x064D7846,
                     0x064D78C2, 0x064D793F, 0x064D79BC, 0x064D7A39, 0x064D7AB6,
                     0x064D7B33, 0x064D7D32))
        for elf, stock in (
            (0x011F584D, "488b05544dd20a"),
            (0x0198800E, "488b059325590a"),
            (0x01988389, "488b051822590a"),
            (0x03163000, "488b05a175db08"),
            (0x03163380, "488b052172db08"),
        ):
            guard(elf, stock, 1)
        # 01987B40 (GenerateMips) and 02BB7418 read the im root only as the
        # "compute arm present" flag. r27-t3: the arms they select, 01987BE0 (compute)
        # and 08540930 (library), are now served by the native mip-generation owner
        # (startup_mipgen.rs, cuts in attach_ps5_reader_draws.py), so the flag is
        # lowered to "present" exactly like 03868823; unclaimed (stock) textures
        # replay the stock arm through the same entries.
        for elf, stock in (
            (0x01987B40, "48833d602a590a00"),
            (0x02BB7418, "48833d8831360900"),
        ):
            presence(elf, stock, 1)
        # r26-s1: the shared keyed target entries 03868800 and 03DEB340 read the im
        # root only to choose the usage word (0xA8/0x88 with the mip-capable bit when
        # im exists). The r25 witness stopped here (row 180, 038648A0 -> 03868800, LUT
        # 0D6FF3F8, quality 1). Lower the read to the stock-equivalent "present".
        for elf, stock in (
            (0x03868823, "48833d7d1d6b0800"),
            (0x03DEB353, "48833d4df2120800"),
        ):
            presence(elf, stock, 1)

    if "puddle_detect" in groups:
        declare(0x02523D7C, "e83f524201", 2, 0x02523DB4,
                selector=("8a0d", 0x0BE84918))
        bindings(2, (0x02523DC1, 0x02523DD7))
        # Retain prefix resources and the independent CPU warmup at 02523E64.
        guard(0x011F2AED, "48833d1b1ec90a00", 2, reloc=8)
        guard(0x011F2CE5, "4c8b35241cc90a", 2)

    if "ped_head" in groups:
        declare(0x02997034, "e8871ffb00", 3, 0x029970C6,
                selector=("8a05", 0x0B1706F2))
        select(0x02997199, "b0ff4d85ff", 3, 0x029971BE, "8a05", 0x0B1706F3)
        bindings(3, (0x029970D6, 0x029970EC, 0x02997102, 0x02997115, 0x02997128,
                     0x0299713B, 0x02997151, 0x02997164, 0x0299717A, 0x0299718D,
                     0x029971CB, 0x029971DE, 0x029971F1, 0x02997204, 0x02997217,
                     0x0299722A, 0x0299723D, 0x02997253))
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

        install(0x029972CF, "e89c802800", ped_allocate)

        def ped_retire(thunk):
            thunk.emit("4889fe")
            thunk.image()
            thunk.call("ped_retire")
            thunk.emit("83f801")
            thunk.rel("0f87", "reject")
            thunk.restore()
            replay(thunk)  # Release the original CPU shell through stock.

        install(0x064E4D06, "e88578e2fc", ped_retire)
        for elf, stock in (
            (0x00125B6F, "488b0572ab040b"),
            (0x00125C3B, "488b05a6aa040b"),
            (0x00125E30, "488b05b1a8040b"),
            (0x00125F60, "488b0581a7040b"),
            (0x00050B11, "488b0d18fc110b"),
            (0x00050BDA, "488b0d4ffb110b"),
            (0x060375CC, "488b0d5d911305"),
            (0x0603766B, "488b0dbe901305"),
        ):
            guard(elf, stock, 3)
