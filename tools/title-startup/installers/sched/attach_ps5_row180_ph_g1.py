"""Row-180 post-hair G1 exact producer, alias, retirement and gated-reader cuts.

C01 owns its embedded and explicit views through the CPU state recorder.
C23 builds its own eight startup/empty-frame reader cuts (access, semantic bind,
state enumeration; see attach_ps5_row180_ph_g1_readers._C23) and keeps the four
nonempty-work guards as focused traps. C05 still requires companion reader
coverage and remains disabled.
A nonzero semantic, mode bit or feature flag is not an occupancy gate.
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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_ph_g1_readers import build_c01_readers, build_c23_readers

_SYMBOLS = {op: f"skylinevice_{op}_row180_ph_g1".encode()
            for op in ("prepare", "publish", "retire", "status", "read", "read_c23")}
EXPORTS = tuple(_SYMBOLS.values())

# root and alias CALL VAs/bytes; (count, stride, format), alias descriptor RBP disp.
_PAIRS = (
    (sym("Row180PhG1PairsAnchor1"), "e8976c0000", sym("Row180PhG1PairsSite2"), "e8daeed8fe", 0xAB81A, 4, 0x27, -0x3c),
    (sym("Row180PhG1PairsAnchor3"), "e83a6c0000", sym("Row180PhG1PairsSite4"), "e88beed8fe", 0xAB81A, 4, 0x27, -0x3c),
    (sym("Row180PhG1PairsAnchor5"), "e834ba47fd", sym("Row180PhG1PairsSite6"), "e840d9f6fa", 0x8000, 32, 0x2d, -0x58),
    (sym("Row180PhG1PairsAnchor7"), "e8a0d70ffc", sym("Row180PhG1PairsSite8"), "e8a459e8fa", 0x60000, 16, 0xff, -0x1440),
    (sym("Row180PhG1PairsAnchor9"), "e86dd70ffc", sym("Row180PhG1PairsSite10"), "e88059e8fa", 0x18040, 16, 0xff, -0x1440),
)
_GROUPS = {"C01": (0, 1), "C05": (2,), "C23": (3, 4)}

# One alias and then one root for each pair. A root with an unconditional
# stock destructor is skipped only on native retirement. Null-tested loads
# can be replayed normally (stock null branch remains in place).
_TEARDOWN = (
    (0, 0, sym("Row180PhG1TeardownSite11"), "4c8b35beda1508", None),
    (0, 1, sym("Row180PhG1TeardownSite12"), "488b3d5bda1508e89e587bfa", sym("Row180PhG1TeardownSite13")),
    (1, 0, sym("Row180PhG1TeardownSite14"), "4c8b3557da1508", None),
    (1, 1, sym("Row180PhG1TeardownSite15"), "488b3df4d91508e82f587bfa", sym("Row180PhG1TeardownSite16")),
    (2, 0, sym("Row180PhG1TeardownSite17"), "488b1d13f79b05", None),
    (2, 1, sym("Row180PhG1TeardownSite18"), "488b3dadf69b05", None),
    (3, 0, sym("Row180PhG1TeardownSite19"), "488b1d55ad1707", None),
    (3, 1, sym("Row180PhG1TeardownSite20"), "488b3da3ac1707e85ecf7afa", sym("Row180PhG1TeardownSite21")),
    (4, 0, sym("Row180PhG1TeardownSite22"), "488b1d0aad1707", None),
    (4, 1, sym("Row180PhG1TeardownSite21"), "488b3d9fac1707e852cf7afa", sym("Row180PhG1TeardownSite24")),
)

# Gated by any nonzero r13+C00..C1C (lane 0), or r13+DA0 (lane 1).
# Both aliases are then further gated by the real semantic selector.
_NONEMPTY = (
    (3, sym("Row180PhG1NonemptySite25"), "488b15503c6f06"), (3, sym("Row180PhG1NonemptySite26"), "488b15df3b6f06"),
    (4, sym("Row180PhG1NonemptySite27"), "488b15bd366f06"), (4, sym("Row180PhG1NonemptySite28"), "488b154c366f06"),
)

# These are NOT traps. Producer staging requires real companion lowerings
# covering these instruction edges, including forwarded C01 alias readers.
REQUIRED_READER_CUTS = {
    "C01": frozenset((sym("Row180PhG1ReadersSelectSite28"), sym("Row180PhG1ReadersLaneSite104"), sym("Row180PhG1ReadersRecordedSite51"), sym("Row180PhG1ReadersRecordedSite52"), sym("Row180PhG1ReadersRecordedSite53"),
        sym("Row180PhG1ReadersRecordedSite54"), sym("Row180PhG1ReadersRecordedSite55"), sym("Row180PhG1ReadersRecordedSite56"), sym("Row180PhG1ReadersRecordedSite57"), sym("Row180PhG1ReadersKeepSite108"), sym("Row180PhG1ReadersRecordedSite59"),
        sym("Row180PhG1ReadersRecordedSite64"), sym("Row180PhG1ReadersRecordedSite65"), sym("Row180PhG1ReadersRecordedSite66"), sym("Row180PhG1ReadersBuildC01ReadersSite100"), sym("Row180PhG1ReadersRecordedSite67"), sym("Row180PhG1ReadersSelectSite30"),
        sym("Row180PhG1ReadersBuildC01ReadersSite101"), sym("Row180PhG1ReadersRecordedSite68"), sym("Row180PhG1ReadersForwardedSite40"), sym("Row180PhG1ReadersForwardedSite41"), sym("Row180PhG1ReadersBuildC01ReadersSite103"), sym("Row180PhG1ReadersForwardedSite42"),
        sym("Row180PhG1ReadersForwardedSite43"), sym("Row180PhG1ReadersForwardedSite45"), sym("Row180PhG1ReadersForwardedSite46"))),
    "C05": frozenset((sym("Row180PhG1RequiredReaderCutsSite57"), sym("Row180PhG1RequiredReaderCutsSite58"), sym("Row180PhG1RequiredReaderCutsSite59"), sym("Row180PhG1RequiredReaderCutsSite60"),
        sym("Row180PhG1RequiredReaderCutsSite61"), sym("Row180PhG1RequiredReaderCutsSite62"), sym("Row180PhG1RequiredReaderCutsSite63"))),
    "C23": frozenset((sym("Row180PhG1ReadersC23Site77"), sym("Row180PhG1ReadersC23Site78"), sym("Row180PhG1ReadersC23Site79"), sym("Row180PhG1ReadersC23Site80"), sym("Row180PhG1ReadersC23Site81"),
        sym("Row180PhG1ReadersC23Site82"), sym("Row180PhG1ReadersC23Site83"), sym("Row180PhG1ReadersC23ResumeSite89"))),
}

# Exact dataflow windows: verify construction, original failure, and occupancy.
_ANCHORS = {
    "C01": ((sym("Row180PhG1AnchorsAnchor72"), "e852a60ffc"), (sym("Row180PhG1AnchorsAnchor73"), "e827030000"),
            (sym("Row180PhG1AnchorsAnchor74"), "e816000000"),
            (sym("Row180PhG1AnchorsAnchor75"), "4883ec0841bc27000000bf1ab80a00be04000000ba0100000031c941b8880000004531c9415641564154"),
            (sym("Row180PhG1AnchorsAnchor76"), "488905d3ec060c31d24889de4c892b44897308"),
            (sym("Row180PhG1AnchorsAnchor77"), "488905cbec060c"), (sym("Row180PhG1AnchorsAnchor78"), "48890584ec060c")),
    "C05": ((sym("Row180PhG1AnchorsAnchor79"), "e8679af1ff"),
            (sym("Row180PhG1AnchorsAnchor80"), "4883ec08bf29004800be00800000ba2000000031c941b88800000041b92d000000ff3501049c05"),
            (sym("Row180PhG1AnchorsAnchor81"), "4883c410488b15f9039c05488d75a84889c7488905e3039c054c8926895e08"),
            (sym("Row180PhG1AnchorsAnchor82"), "488905cf039c05")),
    "C23": ((sym("CallRetailModeTwoGeometryInitializer"), "e8639dfeff"),
            (sym("Row180PhG1AnchorsAnchor84"), "4883ec08bb02000000bf0000060041bfff000000be10000000ba0100000031c941b8880000004531c94156534157"),
            (sym("Row180PhG1AnchorsAnchor85"), "488b3d2ab31807488b1533b318074889de4c893b44897308"),
            (sym("Row180PhG1AnchorsAnchor86"), "488b3d04b31807488b150db31807"), (sym("Row180PhG1AnchorsAnchor87"), "48890501b31807"),
            (sym("Row180PhG1AnchorsAnchor88"), "0f848d050000"), (sym("Row180PhG1AnchorsAnchor89"), "0f84fc040000")),
}


def _build(scene_rva, export_iat_rva, read_bytes, groups):
    iats = {name: export_iat_rva(sym) for name, sym in _SYMBOLS.items()}
    patch, code = [], bytearray()
    indices = {index for group in groups for index in _GROUPS[group]}

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 post-hair G1 bytes at ELF {site:08X}")

    def begin(site, original):
        check(site, original)
        entry = scene_rva + len(code)
        patch.append((_pe(site), original, entry, b"\xe9"))
        return _Thunk(entry, _pe(site), original, iats)

    def call(t, op, index):
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", index))
        t.call(op)

    def cmp(t, *comparisons):
        for binary in comparisons:
            t.emit(binary)
            t.rel("0f85", "mismatch")

    def ancestry(t, index):
        # For C01, inner 025CE740 -> wrapper -> row callback.
        if index < 2:
            t.rel("4c8d1d", _pe(sym("Row180PhG1AncestrySite90")))
            cmp(t, "4c395d08")
            t.emit("4c8b5500")  # r10 = saved wrapper RBP.
            t.rel("4c8d1d", _pe(sym("Row180PhG1AncestrySite91")))
            cmp(t, "4d395a08")
        else:
            t.rel("4c8d1d", _pe(sym("Row180PhG1AncestrySite92") if index == 2 else sym("Row180PhG1AncestrySite93")))
            cmp(t, "4c395d08")

    def stock_call(t, site, original):
        stock = _StockCall(t.base + len(t.code))
        stock.stock_call(site, original)
        t.emit(stock.code)

    def constructor(t, index, site, *, alias):
        call(t, "publish" if alias else "prepare", index)
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f803")
        t.rel("0f84", "stock" if alias else "native")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.at("native")
        t.restore()
        t.emit("b800000000")  # Original store/stack adjustment and flags preserved.
        t.resume()
        t.at("mismatch")
        call(t, "status", index)
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.at("stock")
        t.restore()
        stock_call(t, site, t.original)
        code.extend(t.finish())

    check(sym("PrimRawviewAnchorsAnchor7"), "4885ff0f84c6040000")
    check(sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41e933fbffff")
    for group in groups:
        for site, original in _ANCHORS[group]:
            check(site, original)

    for index in sorted(indices):
        root, rb, alias, ab, count, stride, fmt, desc = _PAIRS[index]
        t = begin(root, rb)
        ancestry(t, index)
        t.emit("4c8b9c2400020000")  # *_SAVE spill +0xd0 is the pre-CALL RSP.
        if index == 2:
            cmp(t, "81ff29004800", b"\x81\xfe" + struct.pack("<I", count),
                f"83fa{stride:02x}", "4885c9", "4181f888000000", "4183f92d", "4983bbd000000000")
        else:
            middle = 2 if index in (3, 4) else 0
            # 0xff requires imm32; imm8 sign-extends to -1.
            cmp(t, b"\x81\xff" + struct.pack("<I", count), f"83fe{stride:02x}", "83fa01",
                "4885c9", "4181f888000000", "4585c9",
                "4981bbd0000000" + struct.pack("<I", fmt).hex(),
                f"4983bbd8000000{middle:02x}", "4983bbe000000000")
        constructor(t, index, root, alias=False)

        t = begin(alias, ab)
        ancestry(t, index)
        t.emit(b"\x4c\x8d\x9d" + struct.pack("<i", desc))  # Verify the local before dereference.
        cmp(t, "4885ff", "4885d2", "4c39de", "833e00", "837e04ff", "837e0800")
        constructor(t, index, alias, alias=True)

    for index, part, site, original, skip in _TEARDOWN:
        if index not in indices:
            continue
        t = begin(site, original)
        t.emit(b"\xba" + struct.pack("<I", part))
        call(t, "retire", index)
        t.emit("83f801")
        t.rel("0f87", "reject")
        if skip is None:
            t.restore()
            t.replay(3, 7)
        else:
            t.rel("0f82", "stock")
            t.restore()
            # Null root is already proven by the Rust owner. RDI remains zero,
            # without fabricating any destructor return consumed by the caller.
            t.emit("bf00000000")
            t.resume(skip)
            t.at("stock")
            t.restore()
            # Relocate the load followed by original call with its exact return.
            load = t.original[:7]
            t.rel(load[:3], t.site + 7 + struct.unpack_from("<i", load, 3)[0])
            stock_call(t, site + 7, t.original[7:])
        code.extend(t.finish())

    for index, site, original in _NONEMPTY:
        if index not in indices:
            continue
        t = begin(site, original)
        call(t, "status", index)
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(3, 7)
        code.extend(t.finish())
    if "C01" in groups:
        covered = build_c01_readers(begin, check, code, _pe)
        missing = REQUIRED_READER_CUTS["C01"] - covered
        if missing:
            raise ValueError(f"C01 reader compiler omitted {sorted(missing)}")
    if "C23" in groups:
        covered = build_c23_readers(begin, check, code, _pe)
        missing = REQUIRED_READER_CUTS["C23"] - covered
        if missing:
            raise ValueError(f"C23 reader compiler omitted {sorted(missing)}")
    return patch, code


def install_row180_ph_g1(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                         read_bytes, *, groups=(), lowered_reads=()):
    """C01 and C23 build their own reader cuts; other groups need real receipts."""
    groups = tuple(dict.fromkeys(groups))
    lowered_reads = frozenset(lowered_reads)
    for group in groups:
        if group in ("C01", "C23"):
            continue
        missing = REQUIRED_READER_CUTS[group] - lowered_reads
        if missing:
            sites = ", ".join(f"{site:08X}" for site in sorted(missing))
            raise ValueError(f"Row 180 post-hair G1 {group}: missing native readers {sites}")
    if not groups:
        return 0
    patches, code = _build(scene_code_rva + len(scene_code), export_iat_rva, read_bytes, groups)
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
