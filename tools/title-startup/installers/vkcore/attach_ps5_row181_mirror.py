"""Stock-byte-checked native row-181 mirror setup and unsupported-use gates."""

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

from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_BASE = 0x10000
_IM = b"skylinevice_prepare_pending181_im"
_EFFECT = b"skylinevice_prepare_pending181_mirror"
_RECIPES = b"skylinevice_prepare_pending181_mirror_recipes"
_ACTIVE = b"skylinevice_startup_pending181_mirror_native"
_ATTACHMENT = b"skylinevice_create_mirror_attachment"
_VIEW = b"skylinevice_create_mirror_view"
_IMAGE = b"skylinevice_create_mirror_nested_image"
_IMAGE_VIEW = b"skylinevice_create_mirror_nested_image_view"
_BUFFER = b"skylinevice_create_mirror_nested_buffer"
_BUFFER_VIEW = b"skylinevice_create_mirror_nested_buffer_view"
# Host AtomicU8 set before any token keyed by the mirror 0xA0 owner leaves
# Rust (nested images/buffers/aliases and the cold +0x98 geometry child).
_NESTED_ACTIVE = b"skylinevice_mirror_nested_bank_active"
_NESTED_GEOMETRY = b"skylinevice_prepare_mirror_nested_geometry"
EXPORTS = (_IM, _EFFECT, _RECIPES, _ACTIVE, _ATTACHMENT, _VIEW,
           _IMAGE, _IMAGE_VIEW, _BUFFER, _BUFFER_VIEW,
           _NESTED_ACTIVE, _NESTED_GEOMETRY)

# Factory admission precedes the effect publication. Match the return chain.
_ROW = (sym("Row181MirrorRowSite2"),)
_NESTED = (sym("Row181MirrorNestedSite3"), *_ROW)
_TAIL = (sym("Row181MirrorTailSite4"), sym("Row181MirrorTailSite5"), *_ROW)

_ATTACHMENTS = (
    (sym("CreateRetailDeferredMirrorPrimaryColorAttachment"), "e80ac53bfd"), (sym("Row181MirrorAttachmentsAnchor7"), "e8cac43bfd"),
    (sym("Row181MirrorAttachmentsAnchor8"), "e88ac43bfd"), (sym("Row181MirrorAttachmentsAnchor9"), "e819c43bfd"),
    (sym("Row181MirrorAttachmentsAnchor10"), "e8a8c33bfd"), (sym("Row181MirrorAttachmentsAnchor11"), "e817c33bfd"),
    (sym("Row181MirrorAttachmentsAnchor12"), "e86ec23bfd"), (sym("Row181MirrorAttachmentsAnchor13"), "e8c5c13bfd"),
    (sym("Row181MirrorAttachmentsAnchor14"), "e81cc13bfd"), (sym("Row181MirrorAttachmentsAnchor15"), "e847c03bfd"),
    (sym("Row181MirrorAttachmentsAnchor16"), "e897bf3bfd"), (sym("Row181MirrorAttachmentsAnchor17"), "e8eabe3bfd"),
    (sym("Row181MirrorAttachmentsAnchor18"), "e81ebe3bfd"), (sym("Row181MirrorAttachmentsAnchor19"), "e81a7c71fb"),
    (sym("Row181MirrorAttachmentsAnchor20"), "e8d1bb3bfd"), (sym("Row181MirrorAttachmentsAnchor21"), "e8fa097bff"),
)

# Only overwrite a whole-instruction prefix; the stock format-test detours
# can still jump back into their original body when this is not the row call.
_VIEWS = (
    (sym("Row181MirrorViewsAnchor22"), "488b7808488d75b0", sym("Row181MirrorViewsSite23"), "4889c6"),
    (sym("Row181MirrorViewsAnchor24"), "410fb64713", sym("Row181MirrorViewsSite25"), "4c89fe"),
    (sym("Row181MirrorViewsAnchor26"), "410fb64713", sym("Row181MirrorViewsSite27"), "4c89fe"),
    (sym("Row181MirrorViewsAnchor28"), "410fb64713", sym("Row181MirrorViewsSite29"), "4c89fe"),
    (sym("Row181MirrorViewsAnchor30"), "410fb64713", sym("Row181MirrorViewsSite31"), "4c89fe"),
    (sym("Row181MirrorViewsAnchor32"), "488b7808488d75b0", sym("Row181MirrorViewsSite33"), "4889c6"),
    (sym("Row181MirrorViewsAnchor34"), "410fb64713", sym("Row181MirrorViewsSite35"), "4c89fe"),
    (sym("Row181MirrorViewsAnchor36"), "410fb64713", sym("Row181MirrorViewsSite37"), "4c89fe"),
    (sym("Row181MirrorViewsAnchor38"), "488b7808488d7590", sym("Row181MirrorViewsSite39"), "4889c6"),
    (sym("Row181MirrorViewsAnchor40"), "410fb64513", sym("Row181MirrorViewsSite41"), "4c89ee"),
    (sym("Row181MirrorViewsAnchor42"), "488b7808e857b771fb", sym("Row181MirrorViewsSite43"), "4889c6"),
    (sym("Row181MirrorViewsAnchor44"), "488b78084c89fe", sym("Row181MirrorViewsSite45"), "4889c6"),
    (sym("Row181MirrorViewsAnchor46"), "488b7808488d75b0", sym("Row181MirrorViewsSite47"), "4889c6"),
)

_BUFFERS = (
    (sym("Row181MirrorBuffersAnchor48"), "e89a6ed6fe"), (sym("Row181MirrorBuffersAnchor49"), "e8366ed6fe"),
    (sym("Row181MirrorBuffersAnchor50"), "e8e86dd6fe"), (sym("Row181MirrorBuffersAnchor51"), "e8946dd6fe"),
    (sym("Row181MirrorBuffersAnchor52"), "e870d0ffff"), (sym("Row181MirrorBuffersAnchor53"), "e809d0ffff"),
    (sym("Row181MirrorBuffersAnchor54"), "e8a0cfffff"), (sym("Row181MirrorBuffersAnchor55"), "e831cfffff"),
)
_BUFFER_VIEWS = (
    (sym("Row181MirrorBufferViewsAnchor56"), "e8def0aefd"), (sym("Row181MirrorBufferViewsAnchor57"), "e888f0aefd"),
    (sym("Row181MirrorBufferViewsAnchor58"), "e83af0aefd"), (sym("Row181MirrorBufferViewsAnchor59"), "e8e2efaefd"),
    (sym("Row181MirrorBufferViewsAnchor60"), "e875efaefd"), (sym("Row181MirrorBufferViewsAnchor61"), "e80eefaefd"),
    (sym("Row181MirrorBufferViewsAnchor62"), "e8a2eeaefd"), (sym("Row181MirrorBufferViewsAnchor63"), "e833eeaefd"),
)

_EFFECT_READS = (
    (sym("Row181MirrorEffectReadsAnchor64"), "488b0d5b2a8508"), (sym("Row181MirrorEffectReadsAnchor65"), "488b0d1f2a8508"),
    (sym("Row181MirrorEffectReadsAnchor66"), "488b0d478b8608"), (sym("Row181MirrorEffectReadsAnchor67"), "488b0d8e008508"),
    (sym("Row181MirrorEffectReadsAnchor68"), "488b0d52008508"), (sym("Row181MirrorEffectReadsAnchor69"), "488b0db3fc8408"),
    (sym("Row181MirrorEffectReadsAnchor70"), "488b0d7dfc8408"), (sym("Row181MirrorEffectReadsAnchor71"), "488d0d1822ac05"),
    (sym("Row181MirrorEffectReadsAnchor72"), "488b0d26068b08"), (sym("Row181MirrorEffectReadsAnchor73"), "488b0dea058b08"),
)
_RESOURCE_READS = (
    (sym("Row181MirrorResourceReadsAnchor74"), "4c8b3598b68508"), (sym("Row181MirrorResourceReadsAnchor75"), "4c8b3debca8c08"),
    (sym("Row181MirrorResourceReadsAnchor76"), "4c8b353a438b08"), (sym("Row181MirrorResourceReadsAnchor77"), "488b1d9e238508"),
    (sym("Row181MirrorResourceReadsAnchor78"), "4c8b2dd83d8b08"),
)


# 064AE99A loads this cell; 064AEA2D stores the (possibly reused) 0xA0 owner
# into it and 064AEA53 passes that same RDI to 0386E900, which keeps it in RBX.
_MIRROR_OWNER_CELL = sym("Row181MirrorMirrorOwnerCell")
MIRROR_NESTED_ANCHORS = (
    (sym("Row181MirrorMirrorNestedAnchorsAnchor79"), "488b3df7f3ab05"),
    (sym("Row181MirrorMirrorNestedAnchorsAnchor80"), "48893d64f3ab05"),
    (sym("Row181MirrorMirrorNestedAnchorsAnchor81"), "e8a8fe3bfd"),
)

# Every direct RIP load of the mirror owner outside its producer and the
# already guarded teardown (0699E5F3 -> 0699E602). Static edges only:
# 036A1281 -> 0133DEE0 (CPU writer of the +0x98 slots), 036BA71C -> 064AB0F0,
# 036BA729.., 036BBB50 -> 064ABF40, 036BBB61 -> 064ACBD0 and
# 036BBB94 -> 064AD440. Computed or aliased readers are not excluded.
_OWNER_READS = (
    (sym("Row181MirrorOwnerReadsAnchor82"), "488b3d23cb8c08"), (sym("Row181MirrorOwnerReadsAnchor83"), "488b3d7c368b08"),
    (sym("Row181MirrorOwnerReadsAnchor84"), "488b3d68368b08"), (sym("Row181MirrorOwnerReadsAnchor85"), "488b3d48228b08"),
    (sym("Row181MirrorOwnerReadsAnchor86"), "488b3d37228b08"), (sym("Row181MirrorOwnerReadsAnchor87"), "488b351f228b08"),
)


def mirror_nested_owner_or_trap(t):
    """Fall through only when RBX is the non-null owner published at 064AEA2D.

    Clobbers flags only. Shared 0386E900 cuts call this on the admitted
    mirror ancestry (064AEA58, 0699C0E3) before any native call.
    """
    t.raw("4885db7409")  # test rbx, rbx; je trap
    t.rel("483b1d", _MIRROR_OWNER_CELL + _BASE)  # cmp rbx, [rip+cell]
    t.raw("74020f0b")


class _Thunk:
    def __init__(self, base):
        self.base = base
        self.code = bytearray()

    def raw(self, hex_bytes):
        self.code.extend(bytes.fromhex(hex_bytes))

    def rel(self, opcode, rva):
        self.raw(opcode)
        self.code.extend(struct.pack("<i", rva - self.base - len(self.code) - 4))

    def branch(self, opcode):
        self.raw(opcode)
        offset = len(self.code)
        self.raw("00000000")
        return offset

    def bind(self, offsets):
        for offset in offsets:
            struct.pack_into("<i", self.code, offset, len(self.code) - offset - 4)

    def site_argument(self, elf):
        self.raw("bf")
        self.code.extend(struct.pack("<I", elf))

    def stock_call(self, elf, original):
        end = elf + _BASE + 5
        callee = end + struct.unpack("<i", original[1:])[0]
        # Reconstruct the original return address without changing live-ins.
        self.raw("50")
        self.rel("488d05", end)
        self.raw("48870424")
        self.rel("e9", callee)


def install_row181_mirror(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Append thunks with the main attacher's RVA, IAT and byte-check conventions."""
    iat = {name: export_iat_rva(name) for name in EXPORTS}

    def install(elf, original, build):
        original = bytes.fromhex(original)
        thunk = _Thunk(scene_code_rva + len(scene_code))
        build(thunk, original)
        app_retarget(elf + _BASE, original.hex(), thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def origin(t, returns):
        # RBP is the original pinned title frame, with its saved parent at +0.
        t.raw("4989ea")  # mov r10, rbp
        fallback = []
        for index, address in enumerate(returns):
            if index:
                t.raw("4d8b12")  # mov r10, [r10]
            t.rel("488d05", address + _BASE)
            t.raw("49394208")  # cmp [r10+8], rax
            fallback.append(t.branch("0f85"))
        return fallback

    def stock(t, elf, original, *, rip=False):
        if original[0] == 0xE8:
            t.stock_call(elf, original)
        elif elf == sym("Row181MirrorViewsAnchor42"):
            t.code.extend(original[:4])
            t.stock_call(elf + 4, original[4:])
        elif original[0] == 0xE9:
            dest = elf + len(original) + struct.unpack("<i", original[1:])[0]
            t.rel("e9", dest + _BASE)
        else:
            end = elf + _BASE + len(original)
            if rip:
                target = end + struct.unpack("<i", original[-4:])[0]
                t.rel(original[:-4].hex(), target)
            else:
                t.code.extend(original)
            t.rel("e9", end)

    def factory(elf, original, chain, name, args, rejoin, *, site_arg=None):
        def build(t, before):
            t.code.extend(_SAVE)
            fallback = origin(t, chain)
            t.raw("498b4340")  # Restore input RAX after the return-chain check.
            t.raw(args)
            if site_arg is not None:
                t.site_argument(site_arg)
            t.rel("ff15", iat[name])
            t.raw("4883f8ff75020f0b")
            # Saved caller stack pointer and saved RAX, respectively.
            t.raw("4c8b9c240002000049894340")
            t.code.extend(_RESTORE)
            t.rel("e9", rejoin + _BASE)
            t.bind(fallback)
            t.code.extend(_RESTORE)
            stock(t, elf, before)

        install(elf, original, build)

    def guard(elf, original, *, chain=None, rip=False, flags=(_ACTIVE,)):
        def build(t, before):
            # Preserve the title red zone, flags and scratch GPRs. The data
            # import points to the host owner's AtomicU8, not the flag value.
            t.raw("488d6424809c504152")
            if chain is None:
                for flag in flags:
                    t.rel("488b05", iat[flag])
                    t.raw("80380074020f0b")
            else:
                fallback = origin(t, chain)
                t.raw("0f0b")
                t.bind(fallback)
            t.raw("415a589d488da42480000000")
            stock(t, elf, before, rip=rip)

        install(elf, original, build)

    def prepare(elf, original, name, rejoin, native_live_out, *, rip=False):
        def build(t, before):
            t.code.extend(_SAVE)
            t.rel("488d3d", 0)  # Actual relocated PE image base.
            t.rel("ff15", iat[name])
            t.raw("83f801")
            success = t.branch("0f84")
            t.raw("85c074020f0b")
            if name in (_EFFECT, _RECIPES):
                # The row's factories already published D16. Failed native
                # effect admission must stop before stock recipes touch it.
                t.rel("48833d", sym("Row181MirrorBuildGlobal106") + _BASE - 1)
                t.raw("0074020f0b")
            t.code.extend(_RESTORE)
            stock(t, elf, before, rip=rip)
            t.bind([success])
            t.code.extend(_RESTORE)
            native_live_out(t)
            t.rel("e9", rejoin + _BASE)

        install(elf, original, build)

    prepare(sym("Row181MirrorRow181MirrorAnchor88"), "e8b3d0fafc", _IM, sym("Row181MirrorRow181MirrorSite89"),
            lambda t: t.raw("bf02000000"))
    prepare(sym("Row181MirrorRow181MirrorAnchor90"), "e8cfcefafc", _EFFECT, sym("Row181MirrorRow181MirrorSite91"),
            lambda t: t.raw("49bc00000000ffffffff"))

    def recipes_live_out(t):
        t.raw("49bf00000000ffffffff")
        t.rel("440fb725", sym("Row181MirrorRecipesLiveOutGlobal97"))

    prepare(sym("Row181MirrorRow181MirrorAnchor92"), "488b0562195d05", _RECIPES, sym("Row181MirrorRow181MirrorSite93"),
            recipes_live_out, rip=True)

    # Saved-title RSP is r11+0xd0 after the non-destructive save sequence.
    for elf, original in _ATTACHMENTS:
        if elf == sym("Row181MirrorAttachmentsAnchor19"):
            # previous=RDX, clear=R8, descriptor=RCX.
            args = "4889ce4c89c14989d0418b93d0000000"
        else:
            # previous=RSI, descriptor=RDX, clear=RCX.
            args = "4989f04889d6418b93d0000000"
        chain = _TAIL if elf == sym("Row181MirrorAttachmentsAnchor21") else _ROW
        factory(elf, original, chain, _ATTACHMENT, args, elf + 5, site_arg=elf)

    for elf, original, site, source in _VIEWS:
        factory(elf, original, _ROW, _VIEW, source, site + 5, site_arg=site)


    # Keep the original assertion instruction and its fault address. Guard
    # its resume jump so a native mandatory-null failure cannot enter a view.
    for elf, original in (
        (sym("Row181MirrorRow181MirrorAnchor99"), "e9d2f6ffff"), (sym("Row181MirrorRow181MirrorAnchor100"), "e92cfaffff"),
        (sym("Row181MirrorRow181MirrorAnchor101"), "e94dfcffff"), (sym("Row181MirrorRow181MirrorAnchor102"), "e9cdfeffff"),
        (sym("Row181MirrorRow181MirrorAnchor103"), "e913ffffff"),
    ):
        guard(elf, original, chain=_ROW)


    for elf, original in (*_EFFECT_READS, *_RESOURCE_READS):
        guard(elf, original, rip=True)

    # The first global mirror retirement precedes the raw and D16 pairs.
    # Until real GPU last-use is tracked, never clear their cells or call the
    # stock destructors for a native owner, including at reload.
    guard(sym("Row181MirrorRow181MirrorAnchor94"), "488b1d68e55605", rip=True)
    # The same destructor/reload also walks the nested owner's children,
    # including the three cold +0x98 slots, so either native owner fences it.
    guard(sym("Row181MirrorRow181MirrorAnchor95"), "e8a906b1ff", flags=(_ACTIVE, _NESTED_ACTIVE))
    guard(sym("Row181MirrorRow181MirrorAnchor96"), "e8ddecffff", flags=(_ACTIVE, _NESTED_ACTIVE))

    # Owner-qualified read/write fence: no legacy consumer may load the
    # mirror owner while its children are opaque native tokens.
    for elf, original in _OWNER_READS:
        guard(elf, original, rip=True, flags=(_NESTED_ACTIVE,))
