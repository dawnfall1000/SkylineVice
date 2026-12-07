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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_c07c08 import EXPORT as BANK_READER, GATES, READERS, emit_readers

EXPORTS = (b"skylinevice_row180_ph_g3_produce", b"skylinevice_row180_ph_g3_edge", BANK_READER)

# C10: ELF VA, original CALL, stock target, immediate caller's return, successful
# rejoin, and number of caller-owned stack bytes to discard on the native arm.
PRODUCERS = (
    (sym("Row180PhG3ProducersAnchor23"), "e8336bb3fe", sym("CreateRetailStructuredBufferWithEmbeddedView"), sym("Row180PhG3ProducersSite25"), sym("Row180PhG3ProducersSite26"), 0x20),
)

# Indirect-lighting resource banks: every typed-grid root (025D58D0) and its raw
# alias (0135DB40) in C06 04248F00, C07 062FEDB0, C08 063263F0 and C09 041EA650.
# (ELF VA, original CALL, lane register or None). Cells, scales and parents live
# in BANK_SITES (startup_row180_ph_g3.rs); test_ps5_row180_ph_g3.py --bank
# re-derives both tables from the original bytes. The other primitives these
# banks call (01BC6540, 01BC7E10, 01BC9780, 01BCA490, 0386A690, 0386BC10,
# 014C9990, 02C1F370) are served at their primitive entries.
GRID, RAW = sym("CreateRetailTypedDisplayGridBuffer"), sym("PrimRawviewRaw")
BANK = (
    (sym("Row180PhG3BankAnchor27"), "e892a83efe", None),
    (sym("Row180PhG3BankAnchor28"), "e8d42a17fd", None),
    (sym("Row180PhG3BankAnchor29"), "e86aa73efe", None),
    (sym("Row180PhG3BankAnchor30"), "e8ac2917fd", None),
    (sym("Row180PhG3BankAnchor31"), "e848c838fe", 'r14'),
    (sym("Row180PhG3BankAnchor32"), "e8894a11fd", 'r14'),
    (sym("Row180PhG3BankAnchor33"), "e8e5c638fe", 'r14'),
    (sym("Row180PhG3BankAnchor34"), "e81d4911fd", 'r14'),
    (sym("Row180PhG3BankAnchor35"), "e8e0c038fe", 'r14'),
    (sym("Row180PhG3BankAnchor36"), "e8124311fd", 'r14'),
    (sym("Row180PhG3BankAnchor37"), "e85fc038fe", 'r14'),
    (sym("Row180PhG3BankAnchor38"), "e8984211fd", 'r14'),
    (sym("Row180PhG3BankAnchor39"), "e8e8bf38fe", 'r14'),
    (sym("Row180PhG3BankAnchor40"), "e8214211fd", 'r14'),
    (sym("Row180PhG3BankAnchor41"), "e874bf38fe", 'r14'),
    (sym("Row180PhG3BankAnchor42"), "e8a44111fd", 'r14'),
    (sym("Row180PhG3BankAnchor43"), "e8f7be38fe", 'r14'),
    (sym("Row180PhG3BankAnchor44"), "e8304111fd", 'r14'),
    (sym("Row180PhG3BankAnchor45"), "e880bc38fe", 'r14'),
    (sym("Row180PhG3BankAnchor46"), "e8b53e11fd", 'r14'),
    (sym("Row180PhG3BankAnchor47"), "e802bc38fe", 'r14'),
    (sym("Row180PhG3BankAnchor48"), "e83e3e11fd", 'r14'),
    (sym("Row180PhG3BankAnchor49"), "e88dbb38fe", 'r14'),
    (sym("Row180PhG3BankAnchor50"), "e8ca3d11fd", 'r14'),
    (sym("Row180PhG3BankAnchor51"), "e81cbb38fe", 'r14'),
    (sym("Row180PhG3BankAnchor52"), "e8593d11fd", 'r14'),
    (sym("Row180PhG3BankAnchor53"), "e8acba38fe", 'r14'),
    (sym("Row180PhG3BankAnchor54"), "e8e83c11fd", 'r14'),
    (sym("Row180PhG3BankAnchor55"), "e840b838fe", 'r14'),
    (sym("Row180PhG3BankAnchor56"), "e8743a11fd", 'r14'),
    (sym("Row180PhG3BankAnchor57"), "e8cbb738fe", 'r14'),
    (sym("Row180PhG3BankAnchor58"), "e8ff3911fd", 'r14'),
    (sym("Row180PhG3BankAnchor59"), "e856b738fe", 'r14'),
    (sym("Row180PhG3BankAnchor60"), "e8893911fd", 'r14'),
    (sym("Row180PhG3BankAnchor61"), "e8dcb438fe", 'r14'),
    (sym("Row180PhG3BankAnchor62"), "e80f3711fd", 'r14'),
    (sym("Row180PhG3BankAnchor63"), "e861b438fe", 'r14'),
    (sym("Row180PhG3BankAnchor64"), "e89e3611fd", 'r14'),
    (sym("Row180PhG3BankAnchor65"), "e8edb338fe", 'r14'),
    (sym("Row180PhG3BankAnchor66"), "e8223611fd", 'r14'),
    (sym("Row180PhG3BankAnchor67"), "e876b338fe", 'r14'),
    (sym("Row180PhG3BankAnchor68"), "e8ab3511fd", 'r14'),
    (sym("Row180PhG3BankAnchor69"), "e8f8b238fe", 'r14'),
    (sym("Row180PhG3BankAnchor70"), "e8313511fd", 'r14'),
    (sym("Row180PhG3BankAnchor71"), "e87bb238fe", 'r14'),
    (sym("Row180PhG3BankAnchor72"), "e8b83411fd", 'r14'),
    (sym("Row180PhG3BankAnchor73"), "e80fb238fe", 'r14'),
    (sym("Row180PhG3BankAnchor74"), "e84c3411fd", 'r14'),
    (sym("Row180PhG3BankAnchor75"), "e890ab38fe", None),
    (sym("Row180PhG3BankAnchor76"), "e8d52d11fd", None),
    (sym("Row180PhG3BankAnchor77"), "e88ba838fe", None),
    (sym("Row180PhG3BankAnchor78"), "e8d02a11fd", None),
    (sym("Row180PhG3BankAnchor79"), "e848a338fe", None),
    (sym("Row180PhG3BankAnchor80"), "e88d2511fd", None),
    (sym("Row180PhG3BankAnchor81"), "e8dfa238fe", None),
    (sym("Row180PhG3BankAnchor82"), "e8222511fd", None),
    (sym("Row180PhG3BankAnchor83"), "e87aa238fe", None),
    (sym("Row180PhG3BankAnchor84"), "e8ba2411fd", None),
    (sym("Row180PhG3BankAnchor85"), "e80ea238fe", None),
    (sym("Row180PhG3BankAnchor86"), "e8502411fd", None),
    (sym("Row180PhG3BankAnchor87"), "e83f9f38fe", None),
    (sym("Row180PhG3BankAnchor88"), "e8842111fd", None),
    (sym("Row180PhG3BankAnchor89"), "e8d49e38fe", None),
    (sym("Row180PhG3BankAnchor90"), "e8172111fd", None),
    (sym("Row180PhG3BankAnchor91"), "e86d9e38fe", None),
    (sym("Row180PhG3BankAnchor92"), "e8ad2011fd", None),
    (sym("Row180PhG3BankAnchor93"), "e8059e38fe", None),
    (sym("Row180PhG3BankAnchor94"), "e8472011fd", None),
    (sym("Row180PhG3BankAnchor95"), "e8df9c38fe", None),
    (sym("Row180PhG3BankAnchor96"), "e8241f11fd", None),
    (sym("Row180PhG3BankAnchor97"), "e8749c38fe", None),
    (sym("Row180PhG3BankAnchor98"), "e8b71e11fd", None),
    (sym("Row180PhG3BankAnchor99"), "e80d9c38fe", None),
    (sym("Row180PhG3BankAnchor100"), "e84d1e11fd", None),
    (sym("Row180PhG3BankAnchor101"), "e8a59b38fe", None),
    (sym("Row180PhG3BankAnchor102"), "e8ea1d11fd", None),
    (sym("Row180PhG3BankAnchor103"), "e8759538fe", None),
    (sym("Row180PhG3BankAnchor104"), "e8ba1711fd", None),
    (sym("Row180PhG3BankAnchor105"), "e8169538fe", None),
    (sym("Row180PhG3BankAnchor106"), "e85b1711fd", None),
    (sym("Row180PhG3BankAnchor107"), "e8af9438fe", None),
    (sym("Row180PhG3BankAnchor108"), "e8f71611fd", None),
    (sym("Row180PhG3BankAnchor109"), "e8ea5d2dfc", None),
    (sym("Row180PhG3BankAnchor110"), "e825e005fb", None),
    (sym("Row180PhG3BankAnchor111"), "e87d5d2dfc", None),
    (sym("Row180PhG3BankAnchor112"), "e8c9df05fb", None),
    (sym("Row180PhG3BankAnchor113"), "e8275d2dfc", None),
    (sym("Row180PhG3BankAnchor114"), "e873df05fb", None),
    (sym("Row180PhG3BankAnchor115"), "e867582dfc", 'r15'),
    (sym("Row180PhG3BankAnchor116"), "e89dda05fb", 'r15'),
    (sym("Row180PhG3BankAnchor117"), "e8ee572dfc", 'r15'),
    (sym("Row180PhG3BankAnchor118"), "e832da05fb", 'r15'),
    (sym("Row180PhG3BankAnchor119"), "e887572dfc", 'r15'),
    (sym("Row180PhG3BankAnchor120"), "e8cbd905fb", 'r15'),
    (sym("Row180PhG3BankAnchor121"), "e8bb512dfc", 'r15'),
    (sym("Row180PhG3BankAnchor122"), "e8edd305fb", 'r15'),
    (sym("Row180PhG3BankAnchor123"), "e842512dfc", 'r15'),
    (sym("Row180PhG3BankAnchor124"), "e87bd305fb", 'r15'),
    (sym("Row180PhG3BankAnchor125"), "e8104d2dfc", None),
    (sym("Row180PhG3BankAnchor126"), "e84ecf05fb", None),
    (sym("Row180PhG3BankAnchor127"), "e816472dfc", None),
    (sym("Row180PhG3BankAnchor128"), "e862c905fb", None),
    (sym("Row180PhG3BankAnchor129"), "e87d452dfc", None),
    (sym("Row180PhG3BankAnchor130"), "e8b6c705fb", None),
    (sym("Row180PhG3BankAnchor131"), "e8bc442dfc", None),
    (sym("Row180PhG3BankAnchor132"), "e8fac605fb", None),
    (sym("Row180PhG3BankAnchor133"), "e8eb432dfc", None),
    (sym("Row180PhG3BankAnchor134"), "e823c605fb", None),
    (sym("Row180PhG3BankAnchor135"), "e811432dfc", None),
    (sym("Row180PhG3BankAnchor136"), "e856c505fb", None),
    (sym("Row180PhG3BankAnchor137"), "e892422dfc", None),
    (sym("Row180PhG3BankAnchor138"), "e8dec405fb", None),
    (sym("Row180PhG3BankAnchor139"), "e830422dfc", None),
    (sym("Row180PhG3BankAnchor140"), "e87bc405fb", None),
    (sym("Row180PhG3BankAnchor141"), "e8d3412dfc", None),
    (sym("Row180PhG3BankAnchor142"), "e81bc405fb", None),
    (sym("Row180PhG3BankAnchor143"), "e86f412dfc", None),
    (sym("Row180PhG3BankAnchor144"), "e8bbc305fb", None),
    (sym("Row180PhG3BankAnchor145"), "e814e02afc", None),
    (sym("Row180PhG3BankAnchor146"), "e84f6203fb", None),
    (sym("Row180PhG3BankAnchor147"), "e894df2afc", None),
    (sym("Row180PhG3BankAnchor148"), "e8d76103fb", None),
    (sym("Row180PhG3BankAnchor149"), "e81fdf2afc", None),
    (sym("Row180PhG3BankAnchor150"), "e8626103fb", None),
    (sym("Row180PhG3BankAnchor151"), "e8bcde2afc", None),
    (sym("Row180PhG3BankAnchor152"), "e8fc6003fb", None),
    (sym("Row180PhG3BankAnchor153"), "e845de2afc", None),
    (sym("Row180PhG3BankAnchor154"), "e8876003fb", None),
    (sym("Row180PhG3BankAnchor155"), "e8dbdd2afc", None),
    (sym("Row180PhG3BankAnchor156"), "e81d6003fb", None),
    (sym("Row180PhG3BankAnchor157"), "e871dd2afc", None),
    (sym("Row180PhG3BankAnchor158"), "e8b65f03fb", None),
    (sym("Row180PhG3BankAnchor159"), "e810dd2afc", None),
    (sym("Row180PhG3BankAnchor160"), "e8525f03fb", None),
    (sym("Row180PhG3BankAnchor161"), "e8a8dc2afc", None),
    (sym("Row180PhG3BankAnchor162"), "e8ea5e03fb", None),
    (sym("Row180PhG3BankAnchor163"), "e83edc2afc", None),
    (sym("Row180PhG3BankAnchor164"), "e8835e03fb", None),
    (sym("Row180PhG3BankAnchor165"), "e8d7db2afc", None),
    (sym("Row180PhG3BankAnchor166"), "e81f5e03fb", None),
    (sym("Row180PhG3BankAnchor167"), "e873db2afc", None),
    (sym("Row180PhG3BankAnchor168"), "e8bb5d03fb", None),
    (sym("Row180PhG3BankAnchor169"), "e815db2afc", None),
    (sym("Row180PhG3BankAnchor170"), "e85d5d03fb", None),
    (sym("Row180PhG3BankAnchor171"), "e8afda2afc", None),
    (sym("Row180PhG3BankAnchor172"), "e8f95c03fb", None),
    (sym("Row180PhG3BankAnchor173"), "e84fda2afc", None),
    (sym("Row180PhG3BankAnchor174"), "e8925c03fb", None),
    (sym("Row180PhG3BankAnchor175"), "e8dcd92afc", None),
    (sym("Row180PhG3BankAnchor176"), "e81f5c03fb", None),
    (sym("Row180PhG3BankAnchor177"), "e87bd92afc", None),
    (sym("Row180PhG3BankAnchor178"), "e8c15b03fb", None),
    (sym("Row180PhG3BankAnchor179"), "e8ebcb2afc", 'r15'),
    (sym("Row180PhG3BankAnchor180"), "e8244e03fb", 'r15'),
    (sym("Row180PhG3BankAnchor181"), "e872cb2afc", None),
    (sym("Row180PhG3BankAnchor182"), "e8a94d03fb", None),
    (sym("Row180PhG3BankAnchor183"), "e8f7ca2afc", 'r15'),
    (sym("Row180PhG3BankAnchor184"), "e82c4d03fb", 'r15'),
    (sym("Row180PhG3BankAnchor185"), "e84cc62afc", None),
    (sym("Row180PhG3BankAnchor186"), "e88f4803fb", None),
)

LANE = {None: "31c9", "r14": "4c89f1", "r15": "4c89f9", "r13": "4c89e9"}

# C06 direct table-base references. Pause before table exposure while any
# native C06 bank cell is live. These aren't claims that all indexed use has
# been recovered.
PROBE_EDGES = {
    sym("Row180PhG3ProbeEdgesSite3"): "488d15a4f80d05", sym("Row180PhG3ProbeEdgesSite4"): "488d1535eb0d05",
    sym("Row180PhG3ProbeEdgesSite5"): "4c8d35f5390d05", sym("Row180PhG3ProbeEdgesSite6"): "488d1d4b3a0e05",
    sym("Row180PhG3ProbeEdgesSite7"): "488d15a241d407", sym("Row180PhG3ProbeEdgesSite8"): "488d0db53bd407",
    sym("Row180PhG3ProbeEdgesSite9"): "488d15c2ceab0a", sym("Row180PhG3ProbeEdgesSite10"): "488d159ac8ab0a",
    sym("Row180PhG3ProbeEdgesSite11"): "488d0da8f90d05", sym("Row180PhG3ProbeEdgesSite12"): "4c8d3d84e80d05",
    sym("Row180PhG3ProbeEdgesSite13"): "4c8d2dcf3a0e05", sym("Row180PhG3ProbeEdgesSite14"): "4c8d2dae360e05",
    sym("Row180PhG3ProbeEdgesSite15"): "488d15d3fad407", sym("Row180PhG3ProbeEdgesSite16"): "488d0d4e00d507",
}
TEMPORAL_EDGES = {
    sym("Row180PhG3TemporalEdgesSite17"): "488b15f9ff6b08", sym("Row180PhG3TemporalEdgesSite18"): "488b0572ff6b08",
    sym("Row180PhG3TemporalEdgesSite19"): "488b151bff6b08", sym("Row180PhG3Row180PhG3Site187"): "8b05b250a705",
    sym("Row180PhG3TemporalEdgesSite21"): "488b3d37bba205",  # stock retirement still tests the guest root
}

TEMPORAL_CONTINUATION = "4883c42048890548915709488b4028488b4018482b0529e3df0b48c1e80489051785dd0b5dc3"
WINDOWS = {
    **{row[0]: row[1] for row in PRODUCERS},
    **{site: original for site, original, _ in BANK},
    **PROBE_EDGES, **TEMPORAL_EDGES,
    sym("Row180PhG3WindowsSite22"): TEMPORAL_CONTINUATION,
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
        t.replay(2 if va == sym("Row180PhG3Row180PhG3Site187") else 3, len(bytes.fromhex(original)))
        fragment.extend(t.finish())

    emit_readers(begin, fragment)
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
