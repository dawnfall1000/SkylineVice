"""Single detour owner for shared 0386E900 factories; row 180 has a separate bank."""

from attach_ps5_row181_mirror import _BASE, _BUFFERS, _BUFFER_VIEWS, _NESTED, _Thunk
from attach_ps5_txd_views import _RESTORE, _SAVE

_ROW = (0x0386E859, 0x0299784A)
_OWNER = 0x0BF1FDB0
_ACTIVE = b"skylinevice_row180_nested_subsurface_active"
_GEOMETRY = b"skylinevice_prepare_row180_nested_geometry"
_KINDS = ("image", "image_view", "buffer", "buffer_view")
_ROW_EXPORTS = {kind: f"skylinevice_create_row180_nested_{kind}".encode() for kind in _KINDS}
_MIRROR_EXPORTS = {kind: f"skylinevice_create_mirror_nested_{kind}".encode() for kind in _KINDS}
EXPORTS = (*_ROW_EXPORTS.values(), _ACTIVE, _GEOMETRY)

_ANCHORS = (
    (0x02997845, "e8866fed00"),  # parent return at 0299784A (a sibling detour)
    (0x0386E81F, "488d3d8a156b08"),  # exact relocated BF1FDB0 address
    (0x0386E854, "e8a7000000"),
    (0x0386E99B, "745b"),  # R16 null skips the alias
    (0x0386E9EF, "e88cad35fe48894308"),
    (0x0386ED5F, "488983900000004883bb98000000007423"),
    (0x0386EDFE, "ff104885c00f84fc000000"),  # cold CPU allocation, unmodified
    (0x0386EE09, "4889c7ba08000000b91000000041b80100000041b904000000"
                 "c5f857c031f6c5fc114020c5fc110048898398000000"),
    (0x0386EE3D, "84c00f852bffffff"),
    (0x0135E038, "cd41"),
)

# First accesses that can take the row-180 bank into still-legacy readers.
# 01325D12 is a CPU/compute-facing use of the owner; 036B68D2 and 036B697E
# hand it to the subsurface passes. 064DDA53 otherwise enters the alias-first
# legacy destructor at 064AECB0.
_GUARDS = (
    (0x01325D12, "e8c9810100"),
    (0x036B68D2, "4c8d35d7948608"),
    (0x036B697E, "4c8d352b948608"),
    (0x064DDA53, "e85812fdff"),
)


def _origin(t, returns):
    t.raw("4989ea")  # r10 = unchanged title rbp
    mismatch = []
    for i, ret in enumerate(returns):
        if i:
            t.raw("4d8b12")
        t.rel("488d05", ret + _BASE)
        t.raw("49394208")
        mismatch.append(t.branch("0f85"))
    return mismatch


def _owner(t):
    t.rel("488d05", _OWNER + _BASE)
    t.raw("4839c3")  # cmp rbx, rax


def _stock(t, site, original):
    if original[0] == 0xe8:
        t.stock_call(site, original)
    else:
        t.code.extend(original)
        t.rel("e9", site + _BASE + len(original))


def install_row180_nested_subsurface(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_bytes):
    """Install INSTEAD OF the row-181 installer's shared 0386E900 detours."""
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []
    row = {kind: export_iat_rva(name) for kind, name in _ROW_EXPORTS.items()}
    mirror = {kind: export_iat_rva(name) for kind, name in _MIRROR_EXPORTS.items()}
    active = export_iat_rva(_ACTIVE)
    geometry = export_iat_rva(_GEOMETRY)

    def check(site, hex_bytes):
        original = bytes.fromhex(hex_bytes)
        if read_bytes(site + _BASE, len(original)) != original:
            raise ValueError(f"row 180 nested subsurface original bytes differ at ELF {site:#010x}")
        return original

    def install(site, hex_bytes, build):
        original = check(site, hex_bytes)
        t = _Thunk(base + len(fragment))
        build(t, original)
        patches.append((site + _BASE, hex_bytes, t.base, b"\xe9"))
        fragment.extend(t.code)

    def factory(site, hex_bytes, kind, args, rejoin=None, *, mirror_args=None):
        if rejoin is None:
            rejoin = site + 5

        def build(t, original):
            def invoke(iat, marshal):
                t.raw("498b4340")  # restore saved RAX after chain checks
                t.raw(marshal)
                if kind != "image_view":
                    t.site_argument(site)
                t.rel("ff15", iat)
                t.raw("4883f8ff75020f0b")  # diagnostic sentinel, never publish it
                t.raw("4c8b9c240002000049894340")  # update saved RAX only
                t.code.extend(_RESTORE)
                t.rel("e9", rejoin + _BASE)

            t.code.extend(_SAVE)
            other = _origin(t, _ROW)
            _owner(t)
            t.raw("74020f0b")  # correct ancestry but unexpected owner: reject
            null = []
            if kind == "buffer_view":
                t.raw("4885ff")  # source in original RDI
                nonnull = t.branch("0f85")
                t.raw("4885d274020f0b")  # never pass a possible native prior alias to stock
                null.append(t.branch("e9"))
                t.bind([nonnull])
            invoke(row[kind], args)
            t.bind(other)
            _owner(t)
            t.raw("75020f0b")  # this global must not hit a foreign caller's path
            stock = _origin(t, _NESTED)
            invoke(mirror[kind], args if mirror_args is None else mirror_args)
            t.bind(stock + null)
            t.code.extend(_RESTORE)
            _stock(t, site, original)

        install(site, hex_bytes, build)

    for site, hex_bytes in _ANCHORS:
        check(site, hex_bytes)

    factory(0x0386E98C, "e8af7b35fe", "image",
            "4989d14889de4889ca418b8bd0000000")
    factory(0x0386E9BD, "410fb6442413", "image_view", "4889df4c89e6", 0x0386E9F4)
    for site, original in _BUFFERS:
        first_four = site < 0x0386EB9B
        args = "89fa89f1" if first_four else "89d189f2"  # edx=count, ecx=stride
        # guest [rsp+0x10] vs [rsp]; saved r11 = guest rsp - 0xd0
        args += "4d8b83" + ("e0000000" if first_four else "d0000000") + "4889de"
        factory(site, original, "buffer", args)
    for site, original in _BUFFER_VIEWS:
        # Row 180 passes previous in RCX per its four-argument SysV ABI.
        # Keep the installed mirror marshalling unchanged for its own owner.
        factory(site, original, "buffer_view", "4889d14889fa4889de",
                mirror_args="4989d04889fa4889de")
    factory(0x0386ED5A, "e841c65700", "image", "4989d14889de4c89ea4489c14531c0")

    def cold(t, original):
        # No writes to the CPU shell; the original path has already allocated,
        # zeroed and stored it. Call the native producer only on the exact arm.
        t.raw("488d6424809c504152")
        other = _origin(t, _ROW)
        _owner(t)
        invalid = [t.branch("0f85")]
        t.raw("4885ff")
        invalid.append(t.branch("0f84"))
        t.raw("4839bb98000000")  # [rbx+98] == child in RDI
        invalid.append(t.branch("0f85"))
        for compare in ("85f6", "83fa08", "83f910", "4183f801", "4183f904"):
            t.raw(compare)
            invalid.append(t.branch("0f85"))
        for offset in range(0, 0x40, 8):
            t.raw(f"48837f{offset:02x}00")
            invalid.append(t.branch("0f85"))
        t.raw("415a589d488da42480000000")
        t.code.extend(_SAVE)
        # Keep the six stock register arguments. The seventh sits below the
        # vector save area, with pre-CALL alignment still intact.
        t.raw("4883ec1048891c24")
        t.rel("ff15", geometry)
        t.raw("4883c41083f80176020f0b")  # only false or true may resume
        t.raw("4c8b9c240002000049894340")
        t.code.extend(_RESTORE)
        t.rel("e9", 0x0386EE3D + _BASE)
        t.bind(invalid)
        t.raw("0f0b")  # changed ABI, pointer or shell
        t.bind(other)
        _owner(t)
        t.raw("75020f0b")
        stock = _origin(t, _NESTED)
        t.raw("0f0b")  # original row-181 cold guard, unchanged admission
        t.bind(stock)
        t.raw("415a589d488da42480000000")
        _stock(t, 0x0386EE38, original)

    install(0x0386EE38, "e803f94002", cold)

    def guard(site, t, original):
        t.raw("488d6424809c50")
        t.rel("488b05", active)
        t.raw("80380074020f0b")
        t.raw("589d488da42480000000")
        if original[0] == 0xe8:
            _stock(t, site, original)
        else:
            t.rel(original[:-4].hex(), _OWNER + _BASE)
            t.rel("e9", site + _BASE + len(original))

    for site, original in _GUARDS:
        install(site, original, lambda t, raw, site=site: guard(site, t, raw))

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
