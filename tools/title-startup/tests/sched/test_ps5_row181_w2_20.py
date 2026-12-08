"""w2-20: exact row-181 boundary evidence, not a title or GPU fixture."""

import struct
import sys
from pathlib import Path

START = Path(__file__).resolve().parents[2]
if str(START) not in sys.path:
    sys.path.insert(0, str(START))

from installers.prim import attach_ps5_prim_misc as misc
from installers.prim import attach_ps5_prim_texfamily as texfamily
from installers.prim import attach_ps5_prim_textureview as textureview
from installers.sched import attach_ps5_row180_named_scopes as scopes
from installers.vkcore import attach_ps5_row181_mirror as mirror

# w2-20: (ELF site, next instruction, sink entry, disposition, defining cut/gate).
# The numeric continuation of an inline pool load is not an ABI return word.
ROWS = (
    (0x00C7ECAF, 0x00C7ECB4, 0x00C81BD0, "OPEN", 0x00000000),
    (0x01375937, 0x0137593C, 0x01BCBAB0, "WATER_RANGE_OFF", 0x02997A77),
    (0x014C6028, 0x014C602D, 0x014C9990, "STRUCTURED", 0x014C9BB4),
    (0x014C78B8, 0x014C78BD, 0x02C1F370, "COUNT", 0x02C1F56E),
    (0x01BCB4D6, 0x01BCB4DD, 0x01BCB3A0, "RIVER_STATE", 0x01BCBCD8),
    (0x029922DB, 0x029922E0, 0x02C1F370, "COUNT", 0x02C1F56E),
    (0x0299DC8F, 0x0299DC94, 0x01BCBCD0, "BACKING", 0x01BCBCD8),
    (0x029A36D9, 0x029A36DE, 0x01BCBCD0, "BACKING", 0x01BCBCD8),
    (0x02C1E96F, 0x02C1E974, 0x02C1F370, "COUNT", 0x02C1F56E),
    (0x02C1F6D2, 0x02C1F6D9, 0x02C1F370, "WATER_READ_OFF", 0x02997A77),
    (0x02C20281, 0x02C20286, 0x02C1F370, "COUNT", 0x02C1F56E),
    (0x02F38E9F, 0x02F38EA6, 0x02F38DC0, "SCOPE", 0x02F38E5A),
    (0x03863777, 0x0386377C, 0x02C1F370, "COUNT", 0x02C1F56E),
    (0x03863836, 0x0386383B, 0x014C9990, "STRUCTURED", 0x014C9BB4),
    (0x0386720D, 0x03867212, 0x01BCBCD0, "BACKING", 0x01BCBCD8),
    (0x03867241, 0x03867246, 0x01BC9780, "IMMEDIATE_VIEW", 0x01BC9780),
    (0x040B998D, 0x040B9992, 0x0386A690, "HAIR_MODE_0", 0x040B9949),
    (0x040B99E6, 0x040B99EB, 0x01BC9780, "HAIR_MODE_0", 0x040B9949),
    (0x040B9A21, 0x040B9A26, 0x0386BC10, "HAIR_MODE_0", 0x040B9949),
    (0x040B9A4B, 0x040B9A50, 0x0135DB40, "HAIR_MODE_0", 0x040B9949),
    (0x040B9A7A, 0x040B9A7F, 0x025D58D0, "HAIR_MODE_0", 0x040B9949),
    (0x040B9A9A, 0x040B9A9F, 0x0135DB40, "HAIR_MODE_0", 0x040B9949),
    (0x040B9B12, 0x040B9B17, 0x0386A690, "HAIR_MODE_0", 0x040B9949),
    (0x040B9B6A, 0x040B9B6F, 0x01BC9780, "HAIR_MODE_0", 0x040B9949),
    (0x040B9BA6, 0x040B9BAB, 0x0386A690, "HAIR_MODE_0", 0x040B9949),
    (0x040B9BD7, 0x040B9BDC, 0x0386BC10, "HAIR_MODE_0", 0x040B9949),
    (0x040B9C02, 0x040B9C07, 0x0135DB40, "HAIR_MODE_0", 0x040B9949),
    (0x040B9C33, 0x040B9C38, 0x025D58D0, "HAIR_MODE_0", 0x040B9949),
    (0x040B9C52, 0x040B9C57, 0x0135DB40, "HAIR_MODE_0", 0x040B9949),
    (0x05B99060, 0x05B99065, 0x02F38DC0, "SCOPE", 0x02F38E5A),
    (0x05B9907B, 0x05B99080, 0x02F38DC0, "SCOPE", 0x02F38E5A),
    (0x05B99096, 0x05B9909B, 0x02F38DC0, "SCOPE", 0x02F38E5A),
    (0x05B990B1, 0x05B990B6, 0x02F38DC0, "SCOPE", 0x02F38E5A),
    (0x05B990CC, 0x05B990D1, 0x02F38DC0, "SCOPE", 0x02F38E5A),
    (0x064AE32E, 0x064AE333, 0x01BC9780, "MIRROR", 0x064AE326),
    (0x064AE3D8, 0x064AE3DD, 0x01BC9780, "MIRROR", 0x064AE3A8),
    (0x064AE481, 0x064AE486, 0x01BC9780, "MIRROR", 0x064AE451),
    (0x064AE52A, 0x064AE52F, 0x01BC9780, "MIRROR", 0x064AE4FA),
    (0x064AE5D3, 0x064AE5D8, 0x01BC9780, "MIRROR", 0x064AE5A3),
    (0x064AE68F, 0x064AE694, 0x01BC9780, "MIRROR", 0x064AE687),
    (0x064AE758, 0x064AE75D, 0x01BC9780, "MIRROR", 0x064AE728),
    (0x064AE805, 0x064AE80A, 0x01BC9780, "MIRROR", 0x064AE7D5),
    (0x064AE8B7, 0x064AE8BC, 0x01BCA490, "MIRROR", 0x064AE8AF),
    (0x064AE985, 0x064AE98A, 0x01BC9780, "MIRROR", 0x064AE955),
    (0x064AEB3D, 0x064AEB42, 0x01BC9780, "MIRROR", 0x064AEB36),
    (0x064AEB8B, 0x064AEB90, 0x01BCA490, "MIRROR", 0x064AEB83),
)

INLINE = (0x01BCB4D6, 0x02C1F6D2, 0x02F38E9F)


def verify_routes(read_elf):
    """Check every original edge and the byte anchors of each claimed route."""
    def expect(site, raw):
        expected = bytes.fromhex(raw)
        assert read_elf(site, len(expected)) == expected, f"ELF {site:08X}"

    tex_entries = {site: raw for site, _, raw, *_ in texfamily.ENTRIES}
    assert mirror._ROW == (0x0699C0E3,)
    assert mirror._TAIL == (0x040B98D9, 0x064AEBA5, 0x0699C0E3)
    assert len(ROWS) == len({row[0] for row in ROWS}) == 46
    for site, following, sink, route, cut in ROWS:
        op = read_elf(site, following - site)
        if site in INLINE:
            assert len(op) == 7 and op[:3] in (b"\x48\x8b\x05", b"\x48\x8b\x0d")
        else:
            assert len(op) == 5 and op[0] == 0xE8
            assert following + struct.unpack_from("<i", op, 1)[0] == sink
        if route == "MIRROR":
            # Phase 2 (world): the mirror view wrappers run stock; the view call reaches
            # the shared texture-family view constructors by its arguments.
            assert not hasattr(mirror, "_VIEWS") and sink in (0x01BC9780, 0x01BCA490, 0x01BCA250)
        elif route in {"BACKING", "RIVER_STATE"}:
            expect(cut, tex_entries[cut])
        elif route == "SCOPE":
            assert cut == scopes._CTOR[0]
            expect(*scopes._CTOR)
        elif route == "COUNT":
            assert cut == misc._COUNT_STORE[0]
            expect(*misc._COUNT_STORE)
            assert any(at <= site and following <= at + len(raw) // 2
                       for at, raw in misc._COUNT_STORE_W2_20)
        elif route == "STRUCTURED":
            assert cut == misc._STRUCTURED_CALL[0]
            expect(*misc._STRUCTURED_CALL)
        elif route == "HAIR_MODE_0":
            assert cut == 0x040B9949 and cut < site < 0x040B9C64
            expect(0x040B98CD, "c7042400000000e817000000")  # outgoing mode = 0
            expect(0x040B990B, "8a4510")  # AL = incoming mode
            expect(cut, "84c00f8413030000")  # jz 040B9C64
        elif route in {"WATER_RANGE_OFF", "WATER_READ_OFF"}:
            assert cut == 0x02997A77
            expect(0x02997A3D, "41b904010000")  # R9D = 0x104 (no bit 3)
            expect(cut, "e8f4782800")
            expect(0x02C1F4B9, "41f6c1080f84d5feffff")  # both view arms are skipped
            expect(0x02C1F618, "488d75c44c89f731d2e81a6175fe")  # new range view: prior = 0
        elif route == "IMMEDIATE_VIEW":
            assert cut == sink == textureview.ENTRY[0]
            expect(*textureview.ENTRY)
            expect(0x0386721E, "4b8904264889c74889de")  # previous native result becomes RDI
            expect(0x03867232, "c745c0ff0f000048c745c400000000")
            expect(0x09AB0C60, "02000000000000000f00000000000000")
        else:
            assert route == "OPEN" and site == 0x00C7ECAF
    expect(0x0699C0DE, "e86d1eb1ff")
    expect(0x064AEBA0, "e8bbacc0fd")
    expect(0x01BCC00A, "e891f3ffff")  # old registry edge replaced upstream
    expect(0x0299DC4A, "c7060100010066c746040100c6460a01c74606011cff00")
    expect(0x0299DC6A, "c7008080808048c7410804000000")
    expect(0x029A3694, "c7060100010066c746040100c6460a01c74606011cff00")
    expect(0x029A36B4, "c70000007e0048c7410804000000")
    expect(0x038671C7, "c745a20001000166c745a6010044886dacc745a80118ff00")
    expect(0x038671FD, "31c941b888000000")  # no cfg, flags 0x88
    expect(0x0137575D, "4d85ff0f85ce010000")  # a prior enters release; RDX=0 above
    expect(0x02C1E433, "e878040000")  # rope first index child
    expect(0x02C1E4BF, "e8ec030000")  # rope second index child
    expect(0x02C1A4F3, "e8885c0000")  # rope vertex child
    expect(0x0608B5A1, "e88ad88bfd")  # glass_breakable_crack wrapper
    expect(0x03948ED5, "e846040000")
    expect(0x03949741, "e99a4f33fd")  # tail keeps the return from 03948ED5
    for at, raw in misc._COUNT_STORE_W2_20:
        expect(at, raw)


def test_w2_20_boundary_table():
    import os
    from tests.prim.test_ps5_prim_misc import Elf

    default = START.parents[1] / "_decomp/ps5-retail/eboot.elf"
    verify_routes(Elf(os.environ.get("SKYLINEVICE_RETAIL_ELF", default)).read)
