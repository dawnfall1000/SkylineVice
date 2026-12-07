"""Install the retail mode-1 hair extent bank, its readers and retirement."""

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
import argparse
import hashlib
import json
from pathlib import Path
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _SAVE

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row180_hair_extent_bank",
    "extent": b"skylinevice_row180_hair_extent",
    "attach": b"skylinevice_attach_row180_hair_extent_plane",
    "retire": b"skylinevice_retire_row180_hair_extent_bank",
    "guard": b"skylinevice_guard_row180_hair_extent_bank",
}
EXPORTS = tuple(_SYMBOLS.values())
SHELL = sym("Row180HairExtentBankShell")
INITIAL, RECREATE = sym("Row180HairExtentBankSite4"), sym("Row180HairExtentBankSite5")
EXTENT, ATTACH, RETIRE = sym("Row180HairExtentBankSite6"), sym("Row180HairExtentBankSite7"), sym("Row180HairExtentBankSite8")
TEMPORAL = sym("Row180HairExtentBankTemporal")
READS = {
    sym("Row180HairExtentBankGuardSite31"): "be4f00000031d2",  # Nonempty hair callback, before its three shared callees.
    sym("Row180HairExtentBankReadsSite10"): "488b0597c1aa05",  # +08 callback can also arrive from 06456190.
    sym("Row180HairExtentBankReadsSite11"): "488b05c6c15309",  # +08 callback; don't assume all indirect callers.
    sym("Row180HairExtentBankReadsSite12"): "488b05e546ac05",  # All three direct +30 global reads.
    sym("Row180HairExtentBankReadsSite13"): "488b0de944ac05",
    sym("Row180HairExtentBankReadsSite14"): "488b05043fac05",
    TEMPORAL: "e8d04cc302",        # RDI is the bank; replay the CALL only for stock.
}
PATCHES = {
    INITIAL: "e875b5c3fd",
    RECREATE: "e888afc3fd",
    EXTENT: "488b5008408a78120fb772380fb7523a",
    ATTACH: "4d8b6630488b98d8ffffff",
    RETIRE: "e8c6f6f9ff",
    **READS,
}
ANCHORS = {
    sym("Row180HairExtentBankAnchorsSite15"): "488d3d911ca805b92000000041b82c00000041b9940000004881c310040000c7042401000000",
    sym("Row180HairExtentBankAnchorsSite16"): "488d3d9d16a805b92000000041b82c00000041b994000000c7042401000000",
    sym("Row180HairExtentBankAnchorsSite17"): "4889df",
    sym("Row180HairExtentBankAnchorsSite18"): "498b07483b45d8753c",
    sym("Row180HairExtentBankAnchorsSite19"): "40d0ef",
    sym("Row180HairExtentBankAnchorsSite20"): "4d85e47442",
    sym("Row180HairExtentBankAnchorsSite21"): "88477c",
    sym("AssertRetailDisplayGridViewDescriptorFailure"): "cd414531e4e949fdffff",
    sym("Row180HairExtentBankAnchorsSite23"): "554889e54156534c8b7708",
    sym("Row180HairExtentBankAnchorsSite24"): "488d3d2c12a205",  # Original teardown owner passed to the stock destructor.
}
# Original ELF and exact historical staged PE. Fresh combined stages relocate
# these JMPs; install requires previously emitted scene thunks.
FENCES = {
    sym("Row180NamedScopesNonemptyAnchor50"): ("803d2309e10801", "e95eace60c9090"),
    sym("Row180NamedScopesNonemptyAnchor48"): ("48833d12452c0a00", "e9d779e30f909090"),
    sym("Row180NamedScopesNonemptyAnchor49"): ("803d1c9fdd0b01", "e96c72e30f9090"),
    sym("Row180SmhGuardsAnchor4"): ("4c8b25c0be3e08", "e9294fcd099090"),
    sym("Row180SmhGuardsAnchor12"): ("554889e54157", "e99120ae0990"),
    sym("Row180NamedScopesRetireAnchor51"): ("488b3d8712a205", "e90defa7099090"),
}
TLS_SITE = sym("Row180HairExtentBankTlsSite")
TLS_STOCK = "64488b042500000000"
TLS_PE = "e9acd5520e90909090"
ELF_SHA256 = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"


def _check(read, site, expected):
    actual = read(_pe(site), len(expected) // 2).hex()
    if actual != expected:
        raise ValueError(f"Hair extent bank ELF {site:08X}: wanted {expected}, found {actual}")


def check_windows(read_rva, profile):
    if profile not in ("elf", "baseline", "staged"):
        raise ValueError(f"unknown preflight profile {profile}")
    expected = PATCHES | ANCHORS | {site: pair[profile == "staged"] for site, pair in FENCES.items()}
    expected[TLS_SITE] = TLS_STOCK if profile == "elf" else TLS_PE
    for site, raw in expected.items():
        _check(read_rva, site, raw)
    return expected


def _stock_call(t):
    # The installed E8 already put the exact return PC at [rsp]. JMP uses
    # it without moving any outgoing stack argument.
    target = t.site + 5 + struct.unpack("<i", t.original[1:])[0]
    t.rel("e9", target)


def _prepare(t, site):
    # _SAVE spill +D0 = original CALL return; +D8 = outgoing byte. The
    # bridge's three SysV stack args use a separate aligned 32-byte area.
    t.emit("4c8b9c24000200004883ec20")
    t.emit("418b4318890424418b431089442408410fb683d800000089442410")
    # R9d=ordinal0 (old ECX), R8d=height (old EDX), ECX=width (old ESI),
    # RDX=shell (old RDI), RSI=original return word, RDI=image base.
    t.emit("4189c989f14189d04889fa498bb3d0000000")
    t.image()
    t.call("prepare")
    t.emit("4883c4204885c0")
    t.rel("0f84", "stock")
    t.emit("4883f802")  # completion and recorded failure use the same void return
    t.rel("0f87", "reject")
    t.restore()
    if site == INITIAL:
        t.emit("4889df")  # Tail B’s stock argument; original 0647E37B move still executes.
    t.emit("c3")
    t.at("stock")
    t.restore()
    _stock_call(t)


def _extent(t):
    t.rel("488d35", _pe(SHELL))
    t.image()
    t.call("extent")
    t.emit("4885c0")
    t.rel("0f84", "stock")
    t.emit("4989c249c1ea204983fa01")  # Require exact native marker at bit 32.
    t.rel("0f85", "reject")
    # DIL only; both of the stock MOVZX instructions zero-extend the full GPR.
    t.emit("4c8b9c24000200000fb7d0c1e810498953284989433041c6432000")
    t.restore()
    t.resume()
    t.at("stock")
    t.restore()
    t.replay()


def _attach(t):
    t.rel("488d35", _pe(SHELL))
    t.emit("4939f6")  # R14 is the real owner (shared with the mode-0 mirror).
    t.rel("0f85", "stock")
    t.emit("488b90d8ffffff")  # RDX = [original title TLS base - 0x28]
    t.image()
    t.call("attach")
    t.emit("4883f801")
    t.rel("0f82", "stock")
    t.rel("0f87", "reject")
    t.restore()
    t.emit("488b98d8ffffff41bc00000000")  # RBX as stock, R12=0, flags intact.
    t.resume()
    t.at("stock")
    t.restore()
    t.replay()


def _retire(t):
    t.emit("4889fe")
    t.image()
    t.call("retire")
    t.emit("4883f801")
    t.rel("0f87", "reject")
    t.restore()
    _stock_call(t)


def _guard(t, site):
    if site == TEMPORAL:
        t.emit("4889fe")
    else:
        t.rel("488d35", _pe(SHELL))
    t.emit(b"\xba" + struct.pack("<I", site))
    t.image()
    t.call("guard")
    t.emit("4885c0")
    t.rel("0f85", "reject")
    t.restore()
    if site == TEMPORAL:
        _stock_call(t)
    elif site == sym("Row180HairExtentBankGuardSite31"):
        t.replay()
    else:
        t.replay(3, 7)


def _emit(base, export_iat_rva):
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []
    for site, original in PATCHES.items():
        address = base + len(fragment)
        t = _Thunk(address, _pe(site), original, iats)
        patches.append((_pe(site), original, address, b"\xe8" if original.startswith("e8") else b"\xe9"))
        if site in (INITIAL, RECREATE):
            _prepare(t, site)
        elif site == EXTENT:
            _extent(t)
        elif site == ATTACH:
            _attach(t)
        elif site == RETIRE:
            _retire(t)
        else:
            _guard(t, site)
        fragment.extend(t.finish())
    return fragment, patches


def install_row180_hair_extent_bank(scene_code, scene_code_rva, export_iat_rva,
                                    app_retarget, read_bytes):
    """Append detours after the named-scope and SMH installers. Fail closed."""
    for site, raw in (PATCHES | ANCHORS | {TLS_SITE: TLS_PE}).items():
        _check(read_bytes, site, raw)
    for site, (stock, _) in FENCES.items():
        raw = read_bytes(_pe(site), len(stock) // 2)
        if raw[:1] == b"\xe9" and raw[5:] == b"\x90" * (len(stock) // 2 - 5):
            target = _pe(site) + 5 + struct.unpack_from("<i", raw, 1)[0] - scene_code_rva
            if 0 <= target < len(scene_code) and scene_code[target:target + len(_SAVE)] == _SAVE:
                continue
        raise ValueError(f"Missing installed hair extent dependency ELF {site:08X}: {raw.hex()}")
    fragment, patches = _emit(scene_code_rva + len(scene_code), export_iat_rva)
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)


def inspect_image(path, profile):
    with path.open('rb') as f:
        def at(offset, size):
            f.seek(offset)
            return f.read(size)

        if profile == 'elf':
            ident = at(0, 6)
            f.seek(0)
            if ident != b'\x7fELF\x02\x01' or hashlib.file_digest(f, 'sha256').hexdigest() != ELF_SHA256:
                raise ValueError('not the pinned retail ELF')
            phoff, = struct.unpack('<Q', at(0x20, 8))
            size, count = struct.unpack('<HH', at(0x36, 4))
            sections = []
            for i in range(count):
                kind, flags, off, va, _, length, _, _ = struct.unpack('<II6Q', at(phoff + size*i, 56))
                if kind == 1 and flags & 1:
                    sections.append((_pe(va), length, off))
        else:
            pe, = struct.unpack('<I', at(0x3c, 4))
            if at(0, 2) != b'MZ' or at(pe, 6) != b'PE\0\0\x64\x86':
                raise ValueError('not an x64 PE')
            count, = struct.unpack('<H', at(pe + 6, 2))
            opt, = struct.unpack('<H', at(pe + 20, 2))
            sections = [struct.unpack('<III', at(pe + 24 + opt + 40*i + 12, 12)) for i in range(count)]

        def read_rva(rva, size):
            for start, raw_size, file_offset in sections:
                if start <= rva and rva + size <= start + raw_size:
                    return at(file_offset + rva - start, size)
            raise ValueError(f'unbacked RVA {rva:08X}')

        verified = check_windows(read_rva, profile)
        if profile == 'staged':
            for site, (_, installed) in FENCES.items():
                target = _pe(site) + 5 + struct.unpack_from('<i', bytes.fromhex(installed), 1)[0]
                if read_rva(target, len(_SAVE)) != _SAVE:
                    raise ValueError(f'historical fence ELF {site:08X} has no saved-register thunk')
    return {f'{site:08X}': raw for site, raw in verified.items()}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('image', type=Path)
    parser.add_argument('report', type=Path)
    parser.add_argument('--profile', choices=('elf', 'baseline', 'staged'), default='baseline')
    args = parser.parse_args()
    result = inspect_image(args.image, args.profile)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps({'source': str(args.image), 'windows_elf': result}, indent=2) + '\n')
    print(f'{args.profile}: {len(result)} byte-checked windows')
