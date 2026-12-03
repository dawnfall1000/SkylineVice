"""Opcode-checked title edges for the native sampled TXD default view."""

import struct


EXPORT = b"skylinevice_txd_view_edge"
_PE_OFFSET = 0x10000
_REG = {name: index for index, name in enumerate(
    ("rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi",
     "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15")
)}

# Each original byte span has no position-dependent instruction. These are
# guards for the recovered stock consumers, not native descriptor bindings.
# Keep the normal renderer's unsupported-operation gates in force.
_READS = (
    # Semantic bind passes the auxiliary record into the title context.
    (0x0092A310, "554889e54157", "rsi"),
    # Descriptor-copy and descriptor-address readers.
    (0x085365E0, "554889e54157", "rsi"),
    (0x08D84D60, "488b4628488b4018", "rsi"),
    (0x08535804, "488b4028488b5018", "rax"),
    # Recipe CPU packing reduces a view pointer to a legacy heap index.
    (0x00921649, "488b49284c8b7918", "rcx"),
    (0x0092166B, "488b52284c8b6218", "rdx"),
    (0x0092183A, "488b40284c8b6018", "rax"),
    (0x002F0FC3, "488b49284c8b7918", "rcx"),
    (0x002F0FE5, "488b52284c8b7218", "rdx"),
    (0x002F149D, "488b49284c8b6118", "rcx"),
    (0x002F14BF, "488b5228488b5a18", "rdx"),
    (0x002F1A69, "488b40284c8b7018", "rax"),
    (0x002F2002, "488b4028488b5818", "rax"),
    (0x00356378, "498b4828488b4918", "r8"),
    (0x00356398, "498b4928488b4918", "r9"),
    (0x00356433, "488b4128488b4018", "rcx"),
    (0x0134C04F, "488b79284c8b4718", "rcx"),
    (0x0134C1F5, "4c8b41284d8b4018", "rcx"),
    (0x0134C324, "488b79284c8b4718", "rcx"),
    (0x0134C4CA, "4c8b41284d8b4018", "rcx"),
    (0x0134C662, "488b4928488b5118", "rcx"),
    (0x0134C821, "488b5628488b7a18", "rsi"),
    (0x0134C9E4, "488b7e28488b7f18", "rsi"),
    (0x0134CB94, "488b7628488b7e18", "rsi"),
    (0x0134CD54, "488b4628488b4018", "rsi"),
)

_RELEASES = (
    # Shared complete/deleting texture destructor and the inlined owner
    # release. Jump to the original slot clear and allocator-matched tail.
    (0x002F267E, "4d8b75184d85f6", "rbx", "r13", 0x002F272C),
    (0x002EF308, "498b5f184885db", "r14", "r15", 0x002EF3BB),
)


def _move(dest, source):
    dest, source = _REG[dest], _REG[source]
    return bytes((0x48 | ((source >> 3) << 2) | (dest >> 3),
                  0x89, 0xC0 | ((source & 7) << 3) | (dest & 7)))


def _vectors(opcode):
    # vmovdqu [rsp+disp32], ymm or the reverse. Preserve the upper halves
    # as well: some renderer packing cuts have live AVX data.
    return b"".join(
        bytes((0xC5, 0xFE if n < 8 else 0x7E, opcode, 0x84 | ((n & 7) << 3), 0x24))
        + struct.pack("<I", n * 32)
        for n in range(16)
    )


_SAVE = (
    # Leave the guest red zone intact before saving the flags and registers.
    bytes.fromhex("488d6424809c505152565741504151415241534989e34883e4e04881ec20020000"
                  "4c899c24000200000fae9c2408020000")
    + _vectors(0x7F)
)
_RESTORE = (
    _vectors(0x6F)
    + bytes.fromhex("0fae942408020000488ba42400020000415b415a415941585f5e5a59589d488da42480000000")
)


def install_txd_view_edges(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Append stock-safe thunks. app_retarget validates the full byte span."""

    def install(site, original, texture, *, auxiliary=None, operation=0, retired=None, owned=False):
        site += _PE_OFFSET
        base = scene_code_rva + len(scene_code)
        code = bytearray(_SAVE)
        stock_branches = []

        def jump(address, opcode=b"\xe9"):
            code.extend(opcode)
            code.extend(struct.pack("<i", address - base - len(code) - 4))

        def stock_if_zero():
            code.extend(b"\x0f\x84")
            stock_branches.append(len(code))
            code.extend(b"\0" * 4)

        code.extend(_move("rdi", texture))
        if auxiliary is None:
            code.extend(bytes.fromhex("4885ff"))
            stock_if_zero()
            if owned:
                # Last unref has a separate legacy pixel backing free before
                # the view destructor, only when texture +0x10 bit 2 is set.
                code.extend(bytes.fromhex("f6471004"))
                stock_if_zero()
            code.extend(bytes.fromhex("488b77284885f6"))
            stock_if_zero()
        else:
            code.extend(_move("rsi", auxiliary))
        code.extend(bytes.fromhex("488b56184885d2"))
        stock_if_zero()
        code.extend(b"\xb9" + struct.pack("<I", operation))
        code.extend(bytes.fromhex("c5f877"))  # vzeroupper after saving AVX state
        jump(export_iat_rva, b"\xff\x15")
        code.extend(bytes.fromhex("85c0"))
        stock_if_zero()
        if retired is not None:
            # Only exact registry retirement may bypass the stock pool.
            code.extend(bytes.fromhex("83f801"))
            # Skip restore + jump on mismatch, then trap with original state.
            code.extend(b"\x0f\x85" + struct.pack("<i", len(_RESTORE) + 5))
            code.extend(_RESTORE)
            jump(retired + _PE_OFFSET)
        code.extend(_RESTORE)
        code.extend(bytes.fromhex("cd410f0b"))

        stock = len(code)
        for branch in stock_branches:
            struct.pack_into("<i", code, branch, stock - branch - 4)
        code.extend(_RESTORE)
        code.extend(bytes.fromhex(original))
        jump(site + len(bytes.fromhex(original)))
        app_retarget(site, original, base, b"\xe9")
        scene_code.extend(code)

    for site, original, texture in _READS:
        install(site, original, texture)
    for site, original, texture, auxiliary, retired in _RELEASES:
        install(site, original, texture, auxiliary=auxiliary, operation=1, retired=retired)

    # Prevent a second stock normalization from replacing a retained native
    # view; register replacement deliberately once its ownership is proven.
    install(0x00AC41BC, "488b4b1889c0", "rbx", operation=2)
    install(0x00C879C2, "f64710044889fb", "rdi", owned=True)
