"""Row-180 G3: indirect-lighting bank typed grids, C10 temporal backing, reader edges."""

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
from installers.sched.attach_ps5_row180_c07c08 import EXPORT as BANK_READER, GATES, READERS, emit_readers

EXPORTS = (b"skylinevice_row180_ph_g3_produce", b"skylinevice_row180_ph_g3_edge", BANK_READER)

# C10: ELF VA, original CALL, stock target, immediate caller's return, successful
# rejoin, and number of caller-owned stack bytes to discard on the native arm.
PRODUCERS = (
    (0x02992E58, "e8336bb3fe", 0x014C9990, 0x064D68C7, 0x02992E81, 0x20),
)

# Indirect-lighting resource banks: every typed-grid root (025D58D0) and its raw
# alias (0135DB40) in C06 04248F00, C07 062FEDB0, C08 063263F0 and C09 041EA650.
# (ELF VA, original CALL, lane register or None). Cells, scales and parents live
# in BANK_SITES (startup_row180_ph_g3.rs); test_ps5_row180_ph_g3.py --bank
# re-derives both tables from the original bytes. The other primitives these
# banks call (01BC6540, 01BC7E10, 01BC9780, 01BCA490, 0386A690, 0386BC10,
# 014C9990, 02C1F370) are served at their primitive entries.
GRID, RAW = 0x025D58D0, 0x0135DB40
BANK = (
    (0x041EB039, "e892a83efe", None),
    (0x041EB067, "e8d42a17fd", None),
    (0x041EB161, "e86aa73efe", None),
    (0x041EB18F, "e8ac2917fd", None),
    (0x04249083, "e848c838fe", 'r14'),
    (0x042490B2, "e8894a11fd", 'r14'),
    (0x042491E6, "e8e5c638fe", 'r14'),
    (0x0424921E, "e81d4911fd", 'r14'),
    (0x042497EB, "e8e0c038fe", 'r14'),
    (0x04249829, "e8124311fd", 'r14'),
    (0x0424986C, "e85fc038fe", 'r14'),
    (0x042498A3, "e8984211fd", 'r14'),
    (0x042498E3, "e8e8bf38fe", 'r14'),
    (0x0424991A, "e8214211fd", 'r14'),
    (0x04249957, "e874bf38fe", 'r14'),
    (0x04249997, "e8a44111fd", 'r14'),
    (0x042499D4, "e8f7be38fe", 'r14'),
    (0x04249A0B, "e8304111fd", 'r14'),
    (0x04249C4B, "e880bc38fe", 'r14'),
    (0x04249C86, "e8b53e11fd", 'r14'),
    (0x04249CC9, "e802bc38fe", 'r14'),
    (0x04249CFD, "e83e3e11fd", 'r14'),
    (0x04249D3E, "e88dbb38fe", 'r14'),
    (0x04249D71, "e8ca3d11fd", 'r14'),
    (0x04249DAF, "e81cbb38fe", 'r14'),
    (0x04249DE2, "e8593d11fd", 'r14'),
    (0x04249E1F, "e8acba38fe", 'r14'),
    (0x04249E53, "e8e83c11fd", 'r14'),
    (0x0424A08B, "e840b838fe", 'r14'),
    (0x0424A0C7, "e8743a11fd", 'r14'),
    (0x0424A100, "e8cbb738fe", 'r14'),
    (0x0424A13C, "e8ff3911fd", 'r14'),
    (0x0424A175, "e856b738fe", 'r14'),
    (0x0424A1B2, "e8893911fd", 'r14'),
    (0x0424A3EF, "e8dcb438fe", 'r14'),
    (0x0424A42C, "e80f3711fd", 'r14'),
    (0x0424A46A, "e861b438fe", 'r14'),
    (0x0424A49D, "e89e3611fd", 'r14'),
    (0x0424A4DE, "e8edb338fe", 'r14'),
    (0x0424A519, "e8223611fd", 'r14'),
    (0x0424A555, "e876b338fe", 'r14'),
    (0x0424A590, "e8ab3511fd", 'r14'),
    (0x0424A5D3, "e8f8b238fe", 'r14'),
    (0x0424A60A, "e8313511fd", 'r14'),
    (0x0424A650, "e87bb238fe", 'r14'),
    (0x0424A683, "e8b83411fd", 'r14'),
    (0x0424A6BC, "e80fb238fe", 'r14'),
    (0x0424A6EF, "e84c3411fd", 'r14'),
    (0x0424AD3B, "e890ab38fe", None),
    (0x0424AD66, "e8d52d11fd", None),
    (0x0424B040, "e88ba838fe", None),
    (0x0424B06B, "e8d02a11fd", None),
    (0x0424B583, "e848a338fe", None),
    (0x0424B5AE, "e88d2511fd", None),
    (0x0424B5EC, "e8dfa238fe", None),
    (0x0424B619, "e8222511fd", None),
    (0x0424B651, "e87aa238fe", None),
    (0x0424B681, "e8ba2411fd", None),
    (0x0424B6BD, "e80ea238fe", None),
    (0x0424B6EB, "e8502411fd", None),
    (0x0424B98C, "e83f9f38fe", None),
    (0x0424B9B7, "e8842111fd", None),
    (0x0424B9F7, "e8d49e38fe", None),
    (0x0424BA24, "e8172111fd", None),
    (0x0424BA5E, "e86d9e38fe", None),
    (0x0424BA8E, "e8ad2011fd", None),
    (0x0424BAC6, "e8059e38fe", None),
    (0x0424BAF4, "e8472011fd", None),
    (0x0424BBEC, "e8df9c38fe", None),
    (0x0424BC17, "e8241f11fd", None),
    (0x0424BC57, "e8749c38fe", None),
    (0x0424BC84, "e8b71e11fd", None),
    (0x0424BCBE, "e80d9c38fe", None),
    (0x0424BCEE, "e84d1e11fd", None),
    (0x0424BD26, "e8a59b38fe", None),
    (0x0424BD51, "e8ea1d11fd", None),
    (0x0424C356, "e8759538fe", None),
    (0x0424C381, "e8ba1711fd", None),
    (0x0424C3B5, "e8169538fe", None),
    (0x0424C3E0, "e85b1711fd", None),
    (0x0424C41C, "e8af9438fe", None),
    (0x0424C444, "e8f71611fd", None),
    (0x062FFAE1, "e8ea5d2dfc", None),
    (0x062FFB16, "e825e005fb", None),
    (0x062FFB4E, "e87d5d2dfc", None),
    (0x062FFB72, "e8c9df05fb", None),
    (0x062FFBA4, "e8275d2dfc", None),
    (0x062FFBC8, "e873df05fb", None),
    (0x06300064, "e867582dfc", 'r15'),
    (0x0630009E, "e89dda05fb", 'r15'),
    (0x063000DD, "e8ee572dfc", 'r15'),
    (0x06300109, "e832da05fb", 'r15'),
    (0x06300144, "e887572dfc", 'r15'),
    (0x06300170, "e8cbd905fb", 'r15'),
    (0x06300710, "e8bb512dfc", 'r15'),
    (0x0630074E, "e8edd305fb", 'r15'),
    (0x06300789, "e842512dfc", 'r15'),
    (0x063007C0, "e87bd305fb", 'r15'),
    (0x06300BBB, "e8104d2dfc", None),
    (0x06300BED, "e84ecf05fb", None),
    (0x063011B5, "e816472dfc", None),
    (0x063011D9, "e862c905fb", None),
    (0x0630134E, "e87d452dfc", None),
    (0x06301385, "e8b6c705fb", None),
    (0x0630140F, "e8bc442dfc", None),
    (0x06301441, "e8fac605fb", None),
    (0x063014E0, "e8eb432dfc", None),
    (0x06301518, "e823c605fb", None),
    (0x063015BA, "e811432dfc", None),
    (0x063015E5, "e856c505fb", None),
    (0x06301639, "e892422dfc", None),
    (0x0630165D, "e8dec405fb", None),
    (0x0630169B, "e830422dfc", None),
    (0x063016C0, "e87bc405fb", None),
    (0x063016F8, "e8d3412dfc", None),
    (0x06301720, "e81bc405fb", None),
    (0x0630175C, "e86f412dfc", None),
    (0x06301780, "e8bbc305fb", None),
    (0x063278B7, "e814e02afc", None),
    (0x063278EC, "e84f6203fb", None),
    (0x06327937, "e894df2afc", None),
    (0x06327964, "e8d76103fb", None),
    (0x063279AC, "e81fdf2afc", None),
    (0x063279D9, "e8626103fb", None),
    (0x06327A0F, "e8bcde2afc", None),
    (0x06327A3F, "e8fc6003fb", None),
    (0x06327A86, "e845de2afc", None),
    (0x06327AB4, "e8876003fb", None),
    (0x06327AF0, "e8dbdd2afc", None),
    (0x06327B1E, "e81d6003fb", None),
    (0x06327B5A, "e871dd2afc", None),
    (0x06327B85, "e8b65f03fb", None),
    (0x06327BBB, "e810dd2afc", None),
    (0x06327BE9, "e8525f03fb", None),
    (0x06327C23, "e8a8dc2afc", None),
    (0x06327C51, "e8ea5e03fb", None),
    (0x06327C8D, "e83edc2afc", None),
    (0x06327CB8, "e8835e03fb", None),
    (0x06327CF4, "e8d7db2afc", None),
    (0x06327D1C, "e81f5e03fb", None),
    (0x06327D58, "e873db2afc", None),
    (0x06327D80, "e8bb5d03fb", None),
    (0x06327DB6, "e815db2afc", None),
    (0x06327DDE, "e85d5d03fb", None),
    (0x06327E1C, "e8afda2afc", None),
    (0x06327E42, "e8f95c03fb", None),
    (0x06327E7C, "e84fda2afc", None),
    (0x06327EA9, "e8925c03fb", None),
    (0x06327EEF, "e8dcd92afc", None),
    (0x06327F1C, "e81f5c03fb", None),
    (0x06327F50, "e87bd92afc", None),
    (0x06327F7A, "e8c15b03fb", None),
    (0x06328CE0, "e8ebcb2afc", 'r15'),
    (0x06328D17, "e8244e03fb", 'r15'),
    (0x06328D59, "e872cb2afc", None),
    (0x06328D92, "e8a94d03fb", None),
    (0x06328DD4, "e8f7ca2afc", 'r15'),
    (0x06328E0F, "e82c4d03fb", 'r15'),
    (0x0632927F, "e84cc62afc", None),
    (0x063292AC, "e88f4803fb", None),
)

LANE = {None: "31c9", "r14": "4c89f1", "r15": "4c89f9", "r13": "4c89e9"}

# C06 direct table-base references. Pause before table exposure while any
# native C06 bank cell is live. These aren't claims that all indexed use has
# been recovered.
PROBE_EDGES = {
    0x06312BD5: "488d15a4f80d05", 0x06313944: "488d1535eb0d05",
    0x0631EA84: "4c8d35f5390d05", 0x0630EA2E: "488d1d4b3a0e05",
    0x036AE2D7: "488d15a241d407", 0x036AE8C4: "488d0db53bd407",
    0x009355B7: "488d15c2ceab0a", 0x00935BDF: "488d159ac8ab0a",
    0x06312AE1: "488d0da8f90d05", 0x06313C05: "4c8d3d84e80d05",
    0x0630E9BA: "4c8d2dcf3a0e05", 0x0630EDDB: "4c8d2dae360e05",
    0x036A29B6: "488d15d3fad407", 0x036A243B: "488d0d4e00d507",
}
TEMPORAL_EDGES = {
    0x0384BFB0: "488b15f9ff6b08", 0x0384C037: "488b0572ff6b08",
    0x0384C08E: "488b151bff6b08", 0x08CF62E0: "8b05b250a705",
    0x064E0472: "488b3d37bba205",  # stock retirement still tests the guest root
}

TEMPORAL_CONTINUATION = "4883c42048890548915709488b4028488b4018482b0529e3df0b48c1e80489051785dd0b5dc3"
WINDOWS = {
    **{row[0]: row[1] for row in PRODUCERS},
    **{site: original for site, original, _ in BANK},
    **PROBE_EDGES, **TEMPORAL_EDGES,
    0x02992E5D: TEMPORAL_CONTINUATION,
    **{site: row[0] for site, row in READERS.items()}, **GATES,
}


def stock_call(t, target):
    # Install the exact retail return word and preserve all live registers,
    # original stack arguments and flags. No call into a shim return address.
    t.emit("4153")
    t.rel("4c8d1d", t.site + 5)
    t.emit("4c871c24")
    t.resume(target)


def _call_target(va, original):
    raw = bytes.fromhex(original)
    assert raw[0] == 0xE8 and len(raw) == 5
    return va + 5 + struct.unpack_from("<i", raw, 1)[0]


def install_row180_ph_g3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for va, hex_bytes in WINDOWS.items():
        expected = bytes.fromhex(hex_bytes)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"G3 original-byte mismatch at ELF {va:08X}")

    iats = dict(zip(("produce", "edge", "bank_reader"), map(export_iat_rva, EXPORTS), strict=True))
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def begin(va, original):
        addr = base + len(fragment)
        patches.append((_pe(va), original, addr, b"\xe9"))
        return _Thunk(addr, _pe(va), original, iats)

    for va, original, target, parent, rejoin, drop_stack in PRODUCERS:
        t = begin(va, original)
        t.emit(b"\xbe" + struct.pack("<I", va))
        t.emit("488b9424000200004c89f14989d84989e9")  # RDX=spill, RCX=R14, R8=RBX, R9=RBP
        t.image()
        t.call("produce")
        t.emit("83f801")
        t.rel("0f82", "stock")
        t.rel("0f84", "native")
        t.emit("83f803")
        t.rel("0f85", "reject")
        # Allocation failure: return the stock null result to its own continuation.
        t.emit("31c0")
        t.keep_result()
        t.restore()
        t.resume()
        t.at("native")
        t.emit("31c0")
        t.keep_result()
        t.restore()
        if drop_stack:
            t.emit(bytes((0x48, 0x83, 0xc4, drop_stack)))
        t.resume(rejoin)
        t.at("stock")
        t.restore()
        stock_call(t, target)
        fragment.extend(t.finish())

    for va, original, lane in BANK:
        target = _call_target(va, original)
        if target not in (GRID, RAW):
            raise ValueError(f"G3 bank call at ELF {va:08X} no longer targets a bank primitive")
        t = begin(va, original)
        t.emit(b"\xbe" + struct.pack("<I", va))
        t.emit("488b942400020000")  # RDX = saved call registers.
        t.emit(LANE[lane])  # RCX = lane register (0 for fixed cells).
        t.emit("4989d84989e9")  # R8=RBX, R9=RBP.
        t.image()
        t.call("produce")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f802")
        t.rel("0f84", "reject")
        t.emit("83f803")
        t.rel("0f87", "reject")
        # 1 = native sidecar, 3 = stock null result: the guest cell stays null.
        t.emit("31c0")
        t.keep_result()
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        stock_call(t, target)
        fragment.extend(t.finish())

    for va, original in {**PROBE_EDGES, **TEMPORAL_EDGES}.items():
        t = begin(va, original)
        t.emit(b"\xbe" + struct.pack("<I", va))
        t.image()
        t.call("edge")
        t.emit("84c0")
        t.rel("0f84", "reject")
        t.restore()
        t.replay(2 if va == 0x08CF62E0 else 3, len(bytes.fromhex(original)))
        fragment.extend(t.finish())

    emit_readers(begin, fragment)
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
