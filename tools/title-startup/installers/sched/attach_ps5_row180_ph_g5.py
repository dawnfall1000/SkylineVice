"""Checked row 180 post-hair G5 cuts (ledger C15, C20, C22, C24, C25, C27, C29).

One producer cut per stock constructor call (39 distinct ELF call sites, see
`_CUTS`): each is a JMP detour that saves the original register frame and
calls `skylinevice_row180_ph_g5_cut(image, site, frame, rbp, rbx, r13)`. The
owner admits only when the enclosing return word ([rbp+8]), every register,
every stack argument and the cold guest cell match the pinned recipe. Results:
0 replays the stock call with its original return word and stack arguments;
1 (native) and 3 (native allocation failed) resume after the call with RAX = 0,
so the stock store publishes null exactly as a failed stock factory does;
4 (record) resumes after the call with the saved RAX, which the owner set to a
native engine root record built by the shared grid-root owner (readback ring
shells of 03A6DB80, enclosing return word 03A6DBD9); anything else is a focused
UD2.

Guest cells stay null for admitted owners. Every direct RIP load of a withheld
cell outside the producer span (`_READS`) is guarded by
`skylinevice_row180_ph_g5_status` and traps while native ownership or its
tombstone exists. The stock teardown loads (`_TEARDOWN`) call
`skylinevice_row180_ph_g5_retire(image, cell)` and replay the load (null).
053B9DD0 retires withheld shell slots by the incoming shell identity before
replaying the original destructor. Address-of uses (LEA) of the cells and the
two array-pointer reloads in the 0C59FDF8/0C59FE00 release loops are not guarded;
see target/handoff-ph-g5.md for the residual list.

Run as a script for a byte-check preflight: it applies the installer to an
in-memory copy of a PE with placeholder IAT slots and writes a JSON report.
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


import struct

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "cut": b"skylinevice_row180_ph_g5_cut",
    "retire": b"skylinevice_row180_ph_g5_retire",
    "retire_shell": b"skylinevice_row180_ph_g5_retire_shell",
    "status": b"skylinevice_row180_ph_g5_status",
}
EXPORTS = tuple(_SYMBOLS.values())

# (ELF call site, original `call rel32`). Same set as ROWS in
# startup_row180_ph_g5.rs (checked by test_ps5_row180_ph_g5.py).
_CUTS = (
    (0x014CCE3B, "e850cbffff"),
    (0x025D3426, "e8a5240000"),
    (0x025D3458, "e873240000"),
    (0x025D3483, "e848240000"),
    (0x025D4533, "e898130000"),
    (0x025D4565, "e8d695d8fe"),
    (0x025D45AE, "e81d130000"),
    (0x025D45D9, "e8c284effe"),
    (0x025D4604, "e83795d8fe"),
    (0x025D467B, "e850120000"),
    (0x025D46B4, "e88794d8fe"),
    (0x025D46FD, "e8ce110000"),
    (0x025D472C, "e86f83effe"),
    (0x025D4751, "e8ea93d8fe"),
    (0x0386A676, "e815000000"),
    (0x0386AC3D, "e84efaffff"),
    (0x0409126F, "e85caab3fd"),
    (0x0637ECE3, "e8e86b25fc"),
    (0x0637ED1A, "e8b16b25fc"),
    (0x0637ED51, "e87a6b25fc"),
    (0x0637ED85, "e8b6edfdfa"),
    (0x0637EDA4, "e897edfdfa"),
    (0x0637EDC3, "e878edfdfa"),
    (0x0637EE24, "e877dc14fb"),
    (0x0637EE43, "e858dc14fb"),
    (0x06480424, "e867a23efd"),
    (0x0648048E, "e8fda13efd"),
    (0x06480500, "e88ba13efd"),
    (0x06480572, "e819a13efd"),
    (0x064805E4, "e8a7a03efd"),
    (0x06480656, "e835a03efd"),
    (0x064D864B, "e880d20ffc"),
    (0x064D8683, "e848d20ffc"),
    (0x064D86B7, "e8d412fffa"),
    (0x064D86F0, "e84b54e8fa"),
    (0x064D8718, "e82354e8fa"),
    (0x064D876A, "e82112fffa"),
    (0x064D87A3, "e8e811fffa"),
    (0x064D880E, "e87d11fffa"),
)
CUT_SITES = [site for site, _ in _CUTS]

# (ELF load, original bytes, guest cell): every direct RIP qword load of a
# withheld cell outside the producer spans, from a whole-image scan of the
# executable PT_LOAD. Replayed on the stock arm; native ownership traps.
_READS = (
    (0x000B5657, "488b15aaa74e0c", 0x0C59FE08),
    (0x000B56A5, "488b1564a74e0c", 0x0C59FE10),
    (0x000B56E5, "488b152ca74e0c", 0x0C59FE18),
    (0x000B5770, "488b0581a64e0c", 0x0C59FDF8),
    (0x000B57AD, "488b054ca64e0c", 0x0C59FE00),
    (0x000B58A2, "2e488b0d76a54e0c", 0x0C59FE20),
    (0x000B58DC, "2e488b0d44a54e0c", 0x0C59FE28),
    (0x000B5A98, "488b0581a34e0c", 0x0C59FE20),
    (0x000B5AE0, "488b0541a34e0c", 0x0C59FE28),
    (0x000B7679, "488b0578874e0c", 0x0C59FDF8),
    (0x000B76D0, "488b0521874e0c", 0x0C59FDF8),
    (0x000B7950, "488b15b1844e0c", 0x0C59FE08),
    (0x000B798D, "488b157c844e0c", 0x0C59FE10),
    (0x000B79F3, "488b050e844e0c", 0x0C59FE08),
    (0x000B7AAC, "488b055d834e0c", 0x0C59FE10),
    (0x000B7B84, "488b0d6d824e0c", 0x0C59FDF8),
    (0x000B7C06, "488b05f3814e0c", 0x0C59FE00),
    (0x000B7CA6, "488b0553814e0c", 0x0C59FE00),
    (0x000B7D5B, "488b0da6804e0c", 0x0C59FE08),
    (0x000B7E0D, "488b05fc7f4e0c", 0x0C59FE10),
    (0x000B7ED3, "488b0d3e7f4e0c", 0x0C59FE18),
    (0x000B7F9B, "488b0d767e4e0c", 0x0C59FE18),
    (0x000B81EC, "488b15157c4e0c", 0x0C59FE08),
    (0x000B822F, "488b15da7b4e0c", 0x0C59FE10),
    (0x000B826B, "488b15a67b4e0c", 0x0C59FE18),
    (0x000B82EE, "488b153b7b4e0c", 0x0C59FE30),
    (0x000B832A, "488b15ff7a4e0c", 0x0C59FE30),
    (0x002572F4, "488b0dfd8a340c", 0x0C59FDF8),
    (0x00257342, "488b0daf8a340c", 0x0C59FDF8),
    (0x002573C6, "488b05338a340c", 0x0C59FE00),
    (0x00257401, "488b05f889340c", 0x0C59FE00),
    (0x00257490, "488b159989340c", 0x0C59FE30),
    (0x0025750A, "488b151f89340c", 0x0C59FE30),
    (0x0035563D, "488b15b4a7240c", 0x0C59FDF8),
    (0x0035565B, "488b159ea7240c", 0x0C59FE00),
    (0x0091D19F, "488b158a2cc80b", 0x0C59FE30),
    (0x0091D1E4, "488b15452cc80b", 0x0C59FE30),
    (0x0092C79E, "46488b0d6236c70b", 0x0C59FE08),
    (0x0092C7F0, "46488b0d1836c70b", 0x0C59FE10),
    (0x0092C842, "46488b0dce35c70b", 0x0C59FE18),
    (0x0092EFFE, "488b152b0ec70b", 0x0C59FE30),
    (0x0092F03D, "488b15ec0dc70b", 0x0C59FE30),
    (0x00932E77, "488b15a23da40b", 0x0C376C20),
    (0x00932EBA, "488b155f3da40b", 0x0C376C20),
    (0x011F2B0A, "488b05f71dc90a", 0x0BE84908),
    (0x011F2C09, "488b15f81cc90a", 0x0BE84908),
    (0x011F3F70, "4c8b259109c90a", 0x0BE84908),
    (0x011F3F77, "4c8b358209c90a", 0x0BE84900),
    (0x01368A18, "2e488b0dd0e4a70b", 0x0CDE6EF0),
    (0x01368A6C, "2e488b0d84e4a70b", 0x0CDE6EF8),
    (0x01368AC0, "2e488b0d38e4a70b", 0x0CDE6F00),
    (0x01368B14, "40488b0dece3a70b", 0x0CDE6F08),
    (0x01368B82, "488b0d87e3a70b", 0x0CDE6F10),
    (0x013691D3, "488b0516dda70b", 0x0CDE6EF0),
    (0x01369226, "488b05cbdca70b", 0x0CDE6EF8),
    (0x0136948A, "488b055fdaa70b", 0x0CDE6EF0),
    (0x013696EE, "488b15e3d7a70b", 0x0CDE6ED8),
    (0x0136975E, "488b05a3d7a70b", 0x0CDE6F08),
    (0x0136994E, "488b3583d5a70b", 0x0CDE6ED8),
    (0x01369D25, "488b35acd1a70b", 0x0CDE6ED8),
    (0x0136CAFD, "488b05eca3a70b", 0x0CDE6EF0),
    (0x0136CB57, "488b059aa3a70b", 0x0CDE6EF8),
    (0x0136CDBB, "488b052ea1a70b", 0x0CDE6EF0),
    (0x0136D029, "488b15a89ea70b", 0x0CDE6ED8),
    (0x0136D099, "488b05689ea70b", 0x0CDE6F08),
    (0x0136D364, "488b356d9ba70b", 0x0CDE6ED8),
    (0x013715AF, "488b053a59a70b", 0x0CDE6EF0),
    (0x01371602, "488b05ef58a70b", 0x0CDE6EF8),
    (0x01371866, "488b058356a70b", 0x0CDE6EF0),
    (0x01371AE2, "488b051f54a70b", 0x0CDE6F08),
    (0x01371B4D, "488b158453a70b", 0x0CDE6ED8),
    (0x01371D29, "488b35a851a70b", 0x0CDE6ED8),
    (0x01372627, "488b05c248a70b", 0x0CDE6EF0),
    (0x01372675, "488b057c48a70b", 0x0CDE6EF8),
    (0x013726D3, "488b052648a70b", 0x0CDE6F00),
    (0x01372928, "488b05c145a70b", 0x0CDE6EF0),
    (0x01372D0D, "488b05f441a70b", 0x0CDE6F08),
    (0x01372D8B, "488b057e41a70b", 0x0CDE6F10),
    (0x01372DF1, "488b15e040a70b", 0x0CDE6ED8),
    (0x01372FC4, "488b350d3fa70b", 0x0CDE6ED8),
    (0x0137332C, "488b35a53ba70b", 0x0CDE6ED8),
    (0x0167085A, "488b0d97f5f20a", 0x0C59FDF8),
    (0x016708A9, "488b0d48f5f20a", 0x0C59FDF8),
    (0x0167092D, "488b05ccf4f20a", 0x0C59FE00),
    (0x01670969, "488b0590f4f20a", 0x0C59FE00),
    (0x016709F6, "488b1533f4f20a", 0x0C59FE30),
    (0x01670A73, "488b15b6f3f20a", 0x0C59FE30),
    (0x031868C9, "488b0d80c7d708", 0x0BF03050),
    (0x03186917, "488b0d3ac7d708", 0x0BF03058),
    (0x0318695E, "488b0dfbc6d708", 0x0BF03060),
    (0x031869A5, "488b0dbcc6d708", 0x0BF03068),
    (0x031869EC, "488b0d7dc6d708", 0x0BF03070),
    (0x03186A33, "488b0d3ec6d708", 0x0BF03078),
    (0x03186A7E, "43488b0dcac5d708", 0x0BF03050),
    (0x03186ACD, "43488b0d83c5d708", 0x0BF03058),
    (0x03186B1C, "43488b0d3cc5d708", 0x0BF03060),
    (0x03186B6B, "43488b0df5c4d708", 0x0BF03068),
    (0x03186BBA, "43488b0daec4d708", 0x0BF03070),
    (0x03186C09, "43488b0d67c4d708", 0x0BF03078),
    (0x0318D795, "488b1584941e09", 0x0C376C20),
    (0x0318D7E9, "488b1530941e09", 0x0C376C20),
    (0x06405BB7, "488b3562ff8506", 0x0CC65B20),
    (0x06449516, "488b05ebb3a305", 0x0BE84908),
)

# Stock teardown loads: retire the cell's native resources, then replay the
# load (which reads the null the guest always held, so the stock release is
# skipped by its own null test; 00C95770 and 01BCDF60 also test RDI).
_TEARDOWN = (
    (0x06480A03, "488b3d4626a805", 0x0BF03050),
    (0x06480A34, "488b3d1d26a805", 0x0BF03058),
    (0x06480A50, "488b3d0926a805", 0x0BF03060),
    (0x06480A6C, "488b3df525a805", 0x0BF03068),
    (0x06480A88, "488b3de125a805", 0x0BF03070),
    (0x06480AA4, "488b3dcd25a805", 0x0BF03078),
    (0x064DAC46, "488b3dd3bfe905", 0x0C376C20),
    (0x064DBC7E, "4c8b35cb9df104", 0x0B3F5A50),
    (0x064DBCD1, "488b3d389df104", 0x0B3F5A10),
    (0x064DBCDD, "4c8b35dc9cf104", 0x0B3F59C0),
    (0x064DBD40, "488b3db99cf104", 0x0B3F5A00),
    (0x064DBD4F, "488b3d2a9cf104", 0x0B3F5980),
    (0x064DBD6B, "4c8b35e69cf104", 0x0B3F5A58),
    (0x064DBDC5, "488b3d4c9cf104", 0x0B3F5A18),
    (0x064DBDD1, "4c8b35f09bf104", 0x0B3F59C8),
    (0x064DBE34, "488b3dcd9bf104", 0x0B3F5A08),
    (0x064DBE40, "488b3d419bf104", 0x0B3F5988),
    (0x064DC651, "488b3da0370c06", 0x0C59FDF8),
    (0x064DCC0A, "4c8b35dfa29006", 0x0CDE6EF0),
    (0x064DCC6F, "4c8b3582a29006", 0x0CDE6EF8),
    (0x064DCCCD, "4c8b352ca29006", 0x0CDE6F00),
    (0x064DCD2B, "488b3dd6a19006", 0x0CDE6F08),
    (0x064DCD47, "488b3dc2a19006", 0x0CDE6F10),
    (0x064DCD63, "488b3d6ea19006", 0x0CDE6ED8),
    (0x064DCD7F, "488b3d5aa19006", 0x0CDE6EE0),
    (0x064DCD9B, "488b3d46a19006", 0x0CDE6EE8),
    (0x064E134F, "488b3daaea0b06", 0x0C59FE00),
    (0x064E13D3, "488b1d46ea0b06", 0x0C59FE20),
    (0x064E1431, "488b1df0e90b06", 0x0C59FE28),
    (0x064E148F, "488b3d72e90b06", 0x0C59FE08),
    (0x064E14AB, "488b3d5ee90b06", 0x0C59FE10),
    (0x064E14C7, "488b3d4ae90b06", 0x0C59FE18),
    (0x064E14E3, "488b3d46e90b06", 0x0C59FE30),
    (0x064E418B, "488b3d6e079a05", 0x0BE84900),
    (0x064E41A7, "488b3d5a079a05", 0x0BE84908),
    (0x064E8874, "488b3da5d27706", 0x0CC65B20),
    (0x064E8890, "488b3d99d27706", 0x0CC65B30),
)

# Check-only windows: callee prologues, the enclosing call sites that define
# the admitted return words, and the stock failure arms.
_ANCHORS = (
    (0x025D58D0, "554889e541574156"),
    (0x014C9990, "554889e541574156"),
    (0x0135DB40, "554889e541574156"),
    (0x014CCAA0, "554889e541574156"),
    (0x0386A690, "554889e541574156"),
    (0x0386A650, "554889e50fb6420d"),
    (0x025D3360, "554889e541574156"),
    (0x0637DDB0, "554889e541574156"),
    (0x014CCE00, "554889e5bf9dafd9"),
    (0x064801E0, "554889e541574156"),
    (0x025D4490, "554889e541574156"),
    (0x064D2A90, "554889e541574156"),
    (0x0386AB80, "554889e541574156"),
    (0x064D740A, "e8a169eaff"),  # -> 0637DDB0, return word 064D740F
    (0x064D7FC6, "e8354efffa"),  # -> 014CCE00, return word 064D7FCB
    (0x064D8299, "e8427ffaff"),  # -> 064801E0, return word 064D829E
    (0x066FF1D1, "e8ba52edfb"),  # -> 025D4490, return word 066FF1D6
    (0x02523D6A, "e8f1f50a00"),  # -> 025D3360, return word 02523D6F
    (0x064806E1, "e87a2c15fc"),  # -> 025D3360, return word 064806E6
    (0x02996430, "554889e541574156"),  # C16 cascade-lighting owner builder
    (0x02996A72, "e8e9c8c3ff"),  # -> 025D3360, return word 02996A77 (r17 survey 1)
    (0x02523CE1, "e89a6e3401"),  # -> 0386AB80, return word 02523CE6
    (0x0386ABE5, "e866faffff"),  # -> 0386A650, return word 0386ABEA
    (0x064E8D28, "e8639dfeff"),  # -> 064D2A90, return word 064E8D2D (row completion)
    (0x04090E33, "e828030000"),  # -> 04091160, return word 04090E38
    (0x04090E96, "e8c5020000"),  # -> 04091160, return word 04090E9B
    (0x04091160, "554889e541574156"),
    (0x01BCBCD0, "554889e541574156"),
    (0x0135E038, "cd41"),  # null-root raw view diagnostic (original failure path)
    (0x0135E49C, "cd414531e4e949fdffff"),  # raw view pool diagnostic
    (0x014C9CC9, "cd41"),  # structured root view failure
)

# The three inner roots of 025D3360 are also cut by the row 189 template
# installer (attach_ps5_row189_resources, other return words). When a JMP is
# already installed there (staged PEs), the G5 detour chains: its stock arm
# restores the frame and jumps to that existing thunk instead of replaying the
# call. Install this module AFTER install_row189_resources.
_CHAINABLE = frozenset((0x025D3426, 0x025D3458, 0x025D3483))

# Corruption-test samples (tests/preflight).
_SHELL_DESTROY = (0x053B9DD0, "554889e55350")  # rbp frame; push rbx; push rax
_SAMPLES = (0x0637EE24, 0x064E14E3, 0x064DCD63, 0x01368A18, _SHELL_DESTROY[0])


def detour_count():
    return len(_CUTS) + len(_READS) + len(_TEARDOWN) + 1


def sample_windows():
    return _SAMPLES


def install_row180_ph_g5(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append byte-checked detours using the SysV image/site/frame ABI."""
    base = scene_code_rva + len(scene_code)
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 G5 bytes at ELF {site:#010x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def by_cell(t, cell, name):
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", cell))
        t.call(name)

    for site, original in _ANCHORS:
        check(site, original)

    chained = []
    for site, original in _CUTS:
        chain = None
        if site in _CHAINABLE:
            current = read_bytes(_pe(site), 5)
            if current[0] == 0xE9:
                original = current.hex()
                chain = _pe(site) + 5 + struct.unpack_from("<i", current, 1)[0]
                chained.append((site, chain))
        t = begin(site, original)
        # RDX = saved-register frame (spill pointer), then the SysV arguments:
        # RDI image, ESI site, RCX = original RBP, R8 = RBX (shell), R9 = R13 (index).
        t.emit("488b942400020000")
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.emit("4889e9")
        t.emit("4989d8")
        t.emit("4d89e9")
        t.call("cut")
        t.emit("83f801")
        t.rel("0f84", "native")
        t.emit("83f803")
        t.rel("0f84", "native")
        t.emit("83f804")
        t.rel("0f84", "record")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        if chain is not None:
            t.rel("e9", chain)  # existing detour owns the stock continuation
        else:
            # Original return word and stack arguments, not a call from the thunk.
            stock = _StockCall(t.base + len(t.code))
            stock.stock_call(site, t.original)
            t.emit(stock.code)
        t.at("native")
        t.restore()
        t.emit("b800000000")  # the stock store publishes a null guest object
        t.resume()
        # 4: the shared grid-root owner wrote a native engine root record into the
        # saved RAX (spill + 0x40); the stock store and its views keep that record.
        t.at("record")
        t.restore()
        t.resume()
        fragment.extend(t.finish())

    for site, original, cell in _TEARDOWN:
        t = begin(site, original)
        by_cell(t, cell, "retire")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(len(t.original) - 4, len(t.original))
        fragment.extend(t.finish())

    for site, original, cell in _READS:
        t = begin(site, original)
        by_cell(t, cell, "status")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(len(t.original) - 4, len(t.original))
        fragment.extend(t.finish())

    t = begin(*_SHELL_DESTROY)
    t.emit("4889fe")  # RSI = original RDI (shell), before RDI gets the image base.
    t.image()
    t.call("retire_shell")
    t.restore()
    t.replay()
    fragment.extend(t.finish())

    sites = sorted((site, len(bytes.fromhex(original))) for site, original, *_ in patches)
    sites = [(s - 0x10000, n) for s, n in sites]
    for (a, size), (b, _) in zip(sites, sites[1:]):
        if a + size > b:
            raise ValueError(f"Overlapping row 180 G5 detours at ELF {a:#010x}")
    if len({site for site, _ in sites}) != len(patches):
        raise ValueError("Duplicate row 180 G5 detour site")

    # Complete all byte/branch checks before changing either output.
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    install_row180_ph_g5.chained = chained
    return len(patches)


def _preflight():
    import argparse
    import hashlib
    import json
    from pathlib import Path

    parser = argparse.ArgumentParser(description="Byte-check the row 180 G5 installer.")
    parser.add_argument("input", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    data = bytearray(args.input.read_bytes())
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8)
                for i in range(count)]

    def file_offset(rva, size):
        for _, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + raw_size:
                return raw + rva - va
        raise ValueError(f"No file-backed section for {rva:#x}")

    def read_bytes(rva, size):
        at = file_offset(rva, size)
        return bytes(data[at:at + size])

    retargets = []

    def app_retarget(site, original, target, opcode):
        expected = bytes.fromhex(original)
        at = file_offset(site, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected app instructions at {site:#x}")
        data[at:at + len(expected)] = (opcode + struct.pack("<i", target - site - 5)).ljust(
            len(expected), b"\x90")
        retargets.append({"pe_rva": f"{site:#x}", "elf": f"{site - 0x10000:#010x}",
                          "original": original, "thunk_rva": f"{target:#x}"})

    scene_rva = 0x20000000
    names = list(EXPORTS)
    scene_code = bytearray()
    patched = install_row180_ph_g5(
        scene_code, scene_rva, lambda name: 0x30000000 + 8 * names.index(name),
        app_retarget, read_bytes)
    report = {
        "input": str(args.input),
        "input_sha256": hashlib.sha256(args.input.read_bytes()).hexdigest(),
        "anchors": len(_ANCHORS),
        "cuts": len(_CUTS),
        "teardown_loads": len(_TEARDOWN),
        "reader_guards": len(_READS),
        "detours": patched,
        "chained_to_existing_detours": [
            {"elf": f"{site:#010x}", "existing_thunk_rva": f"{rva:#x}"}
            for site, rva in install_row180_ph_g5.chained],
        "fragment_bytes": len(scene_code),
        "fragment_sha256": hashlib.sha256(scene_code).hexdigest(),
        "exports": [name.decode() for name in EXPORTS],
        "retargets": retargets,
    }
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(f"verified {len(_ANCHORS)} anchors and {patched} detours "
          f"({len(_CUTS)} cuts, {len(_TEARDOWN)} teardown, {len(_READS)} readers); "
          f"fragment {len(scene_code)} bytes")


if __name__ == "__main__":
    _preflight()
