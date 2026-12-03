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
_ROW = (0x0699C0E3,)
_NESTED = (0x064AEA58, *_ROW)
_TAIL = (0x040B98D9, 0x064AEBA5, *_ROW)

_ATTACHMENTS = (
    (0x064AE181, "e80ac53bfd"), (0x064AE1C1, "e8cac43bfd"),
    (0x064AE201, "e88ac43bfd"), (0x064AE272, "e819c43bfd"),
    (0x064AE2E3, "e8a8c33bfd"), (0x064AE374, "e817c33bfd"),
    (0x064AE41D, "e86ec23bfd"), (0x064AE4C6, "e8c5c13bfd"),
    (0x064AE56F, "e81cc13bfd"), (0x064AE644, "e847c03bfd"),
    (0x064AE6F4, "e897bf3bfd"), (0x064AE7A1, "e8eabe3bfd"),
    (0x064AE86D, "e81ebe3bfd"), (0x064AE921, "e81a7c71fb"),
    (0x064AEABA, "e8d1bb3bfd"), (0x040B9C91, "e8fa097bff"),
)

# Only overwrite a whole-instruction prefix; the stock format-test detours
# can still jump back into their original body when this is not the row call.
_VIEWS = (
    (0x064AE326, "488b7808488d75b0", 0x064AE32E, "4889c6"),
    (0x064AE3A8, "410fb64713", 0x064AE3D8, "4c89fe"),
    (0x064AE451, "410fb64713", 0x064AE481, "4c89fe"),
    (0x064AE4FA, "410fb64713", 0x064AE52A, "4c89fe"),
    (0x064AE5A3, "410fb64713", 0x064AE5D3, "4c89fe"),
    (0x064AE687, "488b7808488d75b0", 0x064AE68F, "4889c6"),
    (0x064AE728, "410fb64713", 0x064AE758, "4c89fe"),
    (0x064AE7D5, "410fb64713", 0x064AE805, "4c89fe"),
    (0x064AE8AF, "488b7808488d7590", 0x064AE8B7, "4889c6"),
    (0x064AE955, "410fb64513", 0x064AE985, "4c89ee"),
    (0x064AEAF0, "488b7808e857b771fb", 0x064AEAF4, "4889c6"),
    (0x064AEB36, "488b78084c89fe", 0x064AEB3D, "4889c6"),
    (0x064AEB83, "488b7808488d75b0", 0x064AEB8B, "4889c6"),
)

_BUFFERS = (
    (0x0386EA31, "e89a6ed6fe"), (0x0386EA95, "e8366ed6fe"),
    (0x0386EAE3, "e8e86dd6fe"), (0x0386EB37, "e8946dd6fe"),
    (0x0386EB9B, "e870d0ffff"), (0x0386EC02, "e809d0ffff"),
    (0x0386EC6B, "e8a0cfffff"), (0x0386ECDA, "e831cfffff"),
)
_BUFFER_VIEWS = (
    (0x0386EA5D, "e8def0aefd"), (0x0386EAB3, "e888f0aefd"),
    (0x0386EB01, "e83af0aefd"), (0x0386EB59, "e8e2efaefd"),
    (0x0386EBC6, "e875efaefd"), (0x0386EC2D, "e80eefaefd"),
    (0x0386EC99, "e8a2eeaefd"), (0x0386ED08, "e833eeaefd"),
)

_EFFECT_READS = (
    (0x036B9C2E, "488b0d5b2a8508"), (0x036B9C6A, "488b0d1f2a8508"),
    (0x036A3B4A, "488b0d478b8608"), (0x036BC61B, "488b0d8e008508"),
    (0x036BC657, "488b0d52008508"), (0x036BC9FE, "488b0db3fc8408"),
    (0x036BCA34, "488b0d7dfc8408"), (0x064ABBA1, "488d0d1822ac05"),
    (0x036BD893, "488b0d26068b08"), (0x036BD8CF, "488b0dea058b08"),
)
_RESOURCE_READS = (
    (0x036B0BD1, "4c8b3598b68508"), (0x036A12B6, "4c8b3debca8c08"),
    (0x036B9A67, "4c8b353a438b08"), (0x036B9F1B, "488b1d9e238508"),
    (0x036B9FC1, "4c8b2dd83d8b08"),
)


# 064AE99A loads this cell; 064AEA2D stores the (possibly reused) 0xA0 owner
# into it and 064AEA53 passes that same RDI to 0386E900, which keeps it in RBX.
_MIRROR_OWNER_CELL = 0x0BF6DD98
MIRROR_NESTED_ANCHORS = (
    (0x064AE99A, "488b3df7f3ab05"),
    (0x064AEA2D, "48893d64f3ab05"),
    (0x064AEA53, "e8a8fe3bfd"),
)

# Every direct RIP load of the mirror owner outside its producer and the
# already guarded teardown (0699E5F3 -> 0699E602). Static edges only:
# 036A1281 -> 0133DEE0 (CPU writer of the +0x98 slots), 036BA71C -> 064AB0F0,
# 036BA729.., 036BBB50 -> 064ABF40, 036BBB61 -> 064ACBD0 and
# 036BBB94 -> 064AD440. Computed or aliased readers are not excluded.
_OWNER_READS = (
    (0x036A126E, "488b3d23cb8c08"), (0x036BA715, "488b3d7c368b08"),
    (0x036BA729, "488b3d68368b08"), (0x036BBB49, "488b3d48228b08"),
    (0x036BBB5A, "488b3d37228b08"), (0x036BBB72, "488b351f228b08"),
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
        elif elf == 0x064AEAF0:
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
                t.rel("48833d", 0x0BF6DDA8 + _BASE - 1)
                t.raw("0074020f0b")
            t.code.extend(_RESTORE)
            stock(t, elf, before, rip=rip)
            t.bind([success])
            t.code.extend(_RESTORE)
            native_live_out(t)
            t.rel("e9", rejoin + _BASE)

        install(elf, original, build)

    prepare(0x0699BF08, "e8b3d0fafc", _IM, 0x0699BF19,
            lambda t: t.raw("bf02000000"))
    prepare(0x0699C0EC, "e8cfcefafc", _EFFECT, 0x0699C3AE,
            lambda t: t.raw("49bc00000000ffffffff"))

    def recipes_live_out(t):
        t.raw("49bf00000000ffffffff")
        t.rel("440fb725", 0x0E3A2A4E)

    prepare(0x0699C43F, "488b0562195d05", _RECIPES, 0x0699C9FC,
            recipes_live_out, rip=True)

    # Saved-title RSP is r11+0xd0 after the non-destructive save sequence.
    for elf, original in _ATTACHMENTS:
        if elf == 0x064AE921:
            # previous=RDX, clear=R8, descriptor=RCX.
            args = "4889ce4c89c14989d0418b93d0000000"
        else:
            # previous=RSI, descriptor=RDX, clear=RCX.
            args = "4989f04889d6418b93d0000000"
        chain = _TAIL if elf == 0x040B9C91 else _ROW
        factory(elf, original, chain, _ATTACHMENT, args, elf + 5, site_arg=elf)

    for elf, original, site, source in _VIEWS:
        factory(elf, original, _ROW, _VIEW, source, site + 5, site_arg=site)


    # Keep the original assertion instruction and its fault address. Guard
    # its resume jump so a native mandatory-null failure cannot enter a view.
    for elf, original in (
        (0x064AEC4F, "e9d2f6ffff"), (0x064AEC56, "e92cfaffff"),
        (0x064AEC5D, "e94dfcffff"), (0x064AEC64, "e9cdfeffff"),
        (0x064AEC6B, "e913ffffff"),
    ):
        guard(elf, original, chain=_ROW)


    for elf, original in (*_EFFECT_READS, *_RESOURCE_READS):
        guard(elf, original, rip=True)

    # The first global mirror retirement precedes the raw and D16 pairs.
    # Until real GPU last-use is tracked, never clear their cells or call the
    # stock destructors for a native owner, including at reload.
    guard(0x0699DCB1, "488b1d68e55605", rip=True)
    # The same destructor/reload also walks the nested owner's children,
    # including the three cold +0x98 slots, so either native owner fences it.
    guard(0x0699E602, "e8a906b1ff", flags=(_ACTIVE, _NESTED_ACTIVE))
    guard(0x064AF26E, "e8ddecffff", flags=(_ACTIVE, _NESTED_ACTIVE))

    # Owner-qualified read/write fence: no legacy consumer may load the
    # mirror owner while its children are opaque native tokens.
    for elf, original in _OWNER_READS:
        guard(elf, original, rip=True, flags=(_NESTED_ACTIVE,))
