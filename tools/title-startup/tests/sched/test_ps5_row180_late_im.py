"""Late `im` effect owner: preflight, ELF proof, x64 thunk fixture, scratch attach, cargo.

  py -3.12 tools/title-startup/tests/sched/test_ps5_row180_late_im.py [--attach] [--cargo]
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

import argparse
import ctypes as c
import os
import re
import shutil
import struct
import subprocess
from pathlib import Path

import capstone

import installers.sched.attach_ps5_row180_late_im as im
from installers.sched.attach_ps5_row188_189 import _pe
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = ROOT / "target/wk-stops2"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BASELINE = ROOT / "target/ps5-boot-current/retail.exe"
R4 = ROOT / "target/wk-integ-r4/retail.exe"
WRITER, WRITER_FN, WRITER_END = 0x03946325, 0x03946310, 0x03946942
CALLER = 0x06F6525F
CAVE = 0x06F64EE0        # integrated post-present bridge cave (ELF-space address of the PE patch)


def preflight():
    elf = ELF.read_bytes()
    for image in (BASELINE, R4):
        read_elf, read_pe = readers(elf, image.read_bytes())
        for site, raw in im.WINDOWS.items():
            assert read_elf(_pe(site), len(raw)) == raw == read_pe(_pe(site), len(raw)), (hex(site), image.name)
        scene, patches = bytearray(), []
        im.install_row180_late_im(scene, 0x10000000, lambda name: 0x10001000 + 8 * im.EXPORTS.index(name),
                                  lambda *p: patches.append(p), read_pe)
        assert len(patches) == len(im.WINDOWS) == 14 and scene
        spans = sorted((p[0], p[0] + len(bytes.fromhex(p[1]))) for p in patches)
        assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "patch windows overlap"
        for bad in im.WINDOWS:
            def damaged(rva, n, read=read_pe, target=_pe(bad)):
                raw = bytearray(read(rva, n))
                if rva == target:
                    raw[-1] ^= 1
                return bytes(raw)
            try:
                im.install_row180_late_im(bytearray(), 0, lambda n: 0, lambda *a: (_ for _ in ()).throw(AssertionError), damaged)
            except ValueError as error:
                assert f"{bad:#010x}" in str(error)
            else:
                raise AssertionError(f"damaged byte accepted at {bad:#x}")
        print(f"{image.name}: 7 loads + 7 intern calls stock, 14 disjoint patches, {len(scene)} thunk bytes; "
              "damaged byte rejected for every window", flush=True)


def sweep(read, lo, hi):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    return list(md.disasm(read(lo, hi - lo), lo))


def proof():
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, BASELINE.read_bytes())
    _, read_r4 = readers(elf, R4.read_bytes())
    fn = sweep(lambda a, n: read_elf(_pe(a), n), WRITER_FN, WRITER_END)
    # (1) the stock writer: the only store to the cell in sub_3946310.
    stores = [i for i in fn if i.mnemonic == "mov" and "rip" in i.op_str and i.op_str.endswith(", rax")
              and i.address + i.size + i.disp == im.CELL]
    assert [i.address for i in stores] == [WRITER], stores
    # (2) its selector tables: hash -> cell pairs (technique scans) re-derived from the bytes.
    pairs, pending, cells = [], None, []
    for i in fn:
        if i.mnemonic == "cmp" and re.fullmatch(r"dword ptr \[rbx \+ r\w+\*4\], 0x[0-9a-f]+", i.op_str):
            pending = int(i.op_str.rsplit(",", 1)[1], 16)
        elif i.mnemonic == "mov" and i.op_str.endswith("], al") and "rip" in i.op_str and pending is not None:
            cell = i.address + i.size + i.disp
            pairs.append((cell, pending))
    scans = {}
    for cell, h in pairs:
        scans.setdefault(cell, h)
    ordered = sorted(scans.items())
    assert [cell for cell, _ in ordered] == list(range(0x0BF1B110, 0x0BF1B12E)) + [0x0BF1B12E], [hex(c) for c, _ in ordered]
    text = (SRC / "sched/startup_row180_late_im.rs").read_text()
    body = text[text.index("SELECTOR_TECHNIQUES: [u32; 31] = ["):]
    body = body[:body.index("];")]
    rust = [int(x.replace("_", ""), 16) for x in re.findall(r"0x[0-9a-f_]+", body)]
    assert len(rust) == 31 and rust == [h for _, h in ordered], "Rust selector table != ELF scan order"
    print(f"ELF proof: 03946325 is the only store of 0BF1B100 in sub_3946310; its 31 technique scans fill "
          f"0BF1B110..0BF1B12E in the Rust SELECTOR_TECHNIQUES order", flush=True)
    # (3) caller and replacement: stock calls 03946310 at 06F6525F; the integrated PE routes it
    # through a Rust bridge that stores neither the cell nor the selector bytes, and traps the body.
    stock = read_elf(_pe(CALLER), 5)
    assert stock[0] == 0xE8 and CALLER + 5 + struct.unpack_from("<i", stock, 1)[0] == WRITER_FN
    patched = read_r4(_pe(CALLER), 5)
    assert patched[0] == 0xE8 and CALLER + 5 + struct.unpack_from("<i", patched, 1)[0] == CAVE, patched.hex()
    cave = read_r4(_pe(CAVE), 23)
    assert cave[:4] == bytes.fromhex("4883ec08") and cave[4:6] == bytes.fromhex("ff15")
    assert cave[10:] == bytes.fromhex("84c07504cd410f0b4883c408c3"), cave.hex()
    assert read_r4(_pe(WRITER_FN), 8) == bytes.fromhex("0f0b909090909048"), "03946310 entry no longer trapped"
    cell_writes = [i for i in sweep(lambda a, n: read_r4(_pe(a), n), CAVE, CAVE + 23)
                   if "rip" in i.op_str and i.address + i.size + i.disp == im.CELL]
    assert not cell_writes
    print("integrated PE: 06F6525F -> cave 06F64EE0 (call Rust bind; INT41/UD2 on failure); sub_3946310 entry is UD2; "
          "nothing writes 0BF1B100 or the selector bytes => the cell stays null on the normal path", flush=True)


# ------------------------------------------------------------------ x64 fixture
def fixture():
    k32 = c.WinDLL("kernel32", use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    image = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 0x04)
    assert image

    def emit(rva, data, prot=0x40):
        start = rva & ~0xFFF
        assert k32.VirtualAlloc(image + start, ((rva + len(data) + 0xFFF) & ~0xFFF) - start, 0x1000, prot)
        c.memmove(image + rva, bytes(data), len(data))

    def q(rva):
        return c.c_uint64.from_address(image + rva).value

    scene_rva, iat_rva, mock_load, mock_guard, intern_stub, data_rva, wrap_rva = (
        0x0EE00000, 0x0EE10000, 0x0EE20000, 0x0EE21000, 0x0EE22000, 0x0EE30000, 0x0EE40000)
    spy, result = data_rva, data_rva + 0x100
    iat = {im.EXPORTS[0]: iat_rva, im.EXPORTS[1]: iat_rva + 8}
    scene, patches = bytearray(), []
    installed = dict(im.WINDOWS)
    im.install_row180_late_im(scene, scene_rva, lambda name: iat[name], lambda *p: patches.append(p),
                              lambda rva, n: installed[rva - 0x10000][:n])
    emit(scene_rva, scene)
    emit(iat_rva, struct.pack("<QQ", image + mock_load, image + mock_guard), 0x04)
    emit(data_rva, b"\0" * 0x400, 0x04)
    emit(_pe(im.CELL), b"\0" * 64, 0x04)
    # mock(rdi, rsi) records both args at spy+off and returns qword [spy+off+16]
    def mock(off):
        return (b"\x48\xb8" + struct.pack("<Q", image + spy + off)
                + bytes.fromhex("488938" "48897008" "488b4010" "c3"))
    emit(mock_load, mock(0))
    emit(mock_guard, mock(0x40))
    emit(intern_stub, bytes.fromhex("48b8") + struct.pack("<Q", 0x7777) + b"\xc3")
    emit(_pe(im.INTERN), bytes.fromhex("e9") + struct.pack("<i", intern_stub - _pe(im.INTERN) - 5))
    for site, raw_hex, base, opcode in patches:
        length = len(bytes.fromhex(raw_hex))
        emit(site, opcode + struct.pack("<i", base - site - 5) + b"\x90" * (length - 5))

    sentinel = {"r8": 0x1111111111111111, "rsi": 0x2222222222222222, "rdi": 0x3333333333333333,
                "r9": 0x4444444444444444, "r10": 0x5555555555555555}

    def wrapper(site):
        w = bytearray(bytes.fromhex("53565741544155"))   # push rbx rsi rdi r12 r13 (Win64 nonvolatiles)
        w += bytes.fromhex("5741544155")[:0]
        w += bytes.fromhex("49b8") + struct.pack("<Q", sentinel["r8"])
        w += bytes.fromhex("48be") + struct.pack("<Q", sentinel["rsi"])
        w += bytes.fromhex("48bf") + struct.pack("<Q", sentinel["rdi"])
        w += bytes.fromhex("49b9") + struct.pack("<Q", sentinel["r9"])
        w += bytes.fromhex("49ba") + struct.pack("<Q", sentinel["r10"])
        w += b"\xe8" + struct.pack("<i", _pe(site) - (wrap_rva + len(w) + 5))
        w += bytes.fromhex("49bb") + struct.pack("<Q", image + result)
        w += bytes.fromhex("4d8903" "49897308" "49897b10" "4d894b18" "4d895320" "49894328")
        w += bytes.fromhex("415d415c5f5e5b" "c3")
        emit(wrap_rva, w)
        return c.WINFUNCTYPE(c.c_uint64)(image + wrap_rva)

    def run_with_tail(site, run):
        """Temporarily put `ret` at the continuation (neighbouring sites share bytes)."""
        win = len(im.WINDOWS[site])
        where = image + _pe(site) + win
        saved = c.string_at(where, 1)
        c.memmove(where, b"\xc3", 1)
        try:
            return run()
        finally:
            c.memmove(where, saved, 1)

    def regs():
        return dict(zip(("r8", "rsi", "rdi", "r9", "r10", "rax"), (c.c_uint64.from_address(image + result + 8 * i).value for i in range(6))))

    def setmock(base_off, ret):
        c.c_uint64.from_address(image + spy + base_off).value = 0xDEAD
        c.c_uint64.from_address(image + spy + base_off + 8).value = 0xDEAD
        c.c_uint64.from_address(image + spy + base_off + 16).value = ret

    def spied(base_off):
        return tuple(c.c_uint64.from_address(image + spy + base_off + 8 * i).value for i in range(2))

    native_effect = 0x00007FF600001000
    try:
        for site, reg in im.LOADS:
            run = wrapper(site)
            # null cell, bridge returns the effect pointer: destination register = pointer, rest preserved
            setmock(0, native_effect)
            run_with_tail(site, run)
            got = regs()
            assert got[reg] == native_effect, (hex(site), reg, got, [hex(v) for v in spied(0)], hex(q(_pe(im.CELL))))
            assert spied(0)[0] == image, "bridge receives the image base in RDI"
            for other, value in sentinel.items():
                if other != reg:
                    assert got[other] == value, (hex(site), other)
            # bridge answers 0 (no FXDB yet): the original load replays, null cell
            setmock(0, 0)
            run_with_tail(site, run)
            got = regs()
            assert got[reg] == 0 and spied(0)[0] == image, (hex(site), got)
            # an existing stock effect wins without asking the bridge
            c.c_uint64.from_address(image + _pe(im.CELL)).value = 0xABCD0000
            setmock(0, native_effect)
            run_with_tail(site, run)
            got = regs()
            assert got[reg] == 0xABCD0000 and spied(0)[0] == 0xDEAD, (hex(site), got)
            c.c_uint64.from_address(image + _pe(im.CELL)).value = 0
        for site in im.CALLS:
            run = wrapper(site)
            setmock(0x40, 0)                             # guard says "not native": stock intern runs
            run_with_tail(site, run)
            got = regs()
            assert got["rax"] == 0x7777, (hex(site), got)
            assert spied(0x40) == (image, sentinel["rdi"]), (hex(site), spied(0x40))
            for other, value in sentinel.items():
                assert got[other] == value, (hex(site), other)
    finally:
        k32.VirtualFree(image, 0, 0x8000)
    # The reject arm of every thunk is a focused UD2 (guard/bridge answered 1).
    assert bytes(scene).count(b"\x0f\x0b") >= len(patches)
    print(f"x64: 7 loads deliver the bridge pointer in the right register (R8/RSI), replay stock on 0, honour an existing "
          f"effect; 7 intern calls pass (image, descriptor) and reach the stock intern on 0; unrelated registers preserved",
          flush=True)


def scratch_attach():
    source = (ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")

    def replace_one(before, after):
        nonlocal source
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)

    at = "from installers.sched.attach_ps5_row180_late_effects import EXPORTS as ROW180_LATE_EFFECTS, install_row180_late_effects"
    replace_one(at, at + "\nfrom attach_ps5_row180_late_im import EXPORTS as ROW180_LATE_IM, install_row180_late_im")
    replace_one("+ ROW180_LATE_EFFECTS +", "+ ROW180_LATE_EFFECTS + ROW180_LATE_IM +")
    call = "    install_row180_late_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget)"
    replace_one(call, call + "\n    install_row180_late_im(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)")
    script = OUT / "attach_ps5_arena_late_im.py"
    script.write_text(source, encoding="utf-8")
    staged = OUT / "retail-late-im.exe"
    staged.unlink(missing_ok=True)
    subprocess.run(["py", "-3.12", str(script), str(BASELINE), str(staged)], cwd=ROOT, check=True,
                   env={**os.environ, "PYTHONPATH": str(ROOT / "tools/title-startup")})
    _, read_pe = readers(ELF.read_bytes(), staged.read_bytes())
    for site, reg in im.LOADS:
        assert read_pe(_pe(site), 1) == b"\xe9", hex(site)
    for site in im.CALLS:
        assert read_pe(_pe(site), 1) == b"\xe8" and read_pe(_pe(site) + 1, 4) != struct.pack("<i", im.INTERN - site - 5)
    print("full integrated scratch attach (+ installer after late_effects, export names added): exit 0; "
          "7 loads JMP-patched, 7 intern calls retargeted to guard thunks", flush=True)


def cargo_tests():
    crate = OUT / "arena-host"
    shutil.rmtree(crate / "src", ignore_errors=True)
    shutil.copytree(SRC, crate / "src")
    out = crate / "src/startup_output.rs"
    text = out.read_text(encoding="utf-8").replace("\r\n", "\n")
    anchor = '#[path = "sched/startup_row180_recipe_effects.rs"]\npub(crate) mod startup_row180_recipe_effects;'
    assert anchor in text
    module = '#[path = "sched/startup_row180_late_im.rs"]\npub(crate) mod startup_row180_late_im;'
    out.write_text(text.replace(anchor, anchor + "\n" + module, 1), encoding="utf-8")
    env = {**os.environ, "CARGO_BUILD_JOBS": "2", "CMAKE_BUILD_PARALLEL_LEVEL": "1"}
    run = subprocess.run(["cargo", "test", "--locked", "--release", "--lib", "--target-dir", str(OUT / "cargo"),
                          "startup_row180_late_im", "--", "--nocapture"], cwd=crate, env=env, capture_output=True, text=True)
    (OUT / "cargo-late-im-test.log").write_text(run.stdout + run.stderr, encoding="utf-8")
    assert run.returncode == 0 and "test result: ok. 3 passed" in run.stdout, (run.stdout + run.stderr)[-1500:]
    line = next((l for l in (run.stdout + run.stderr).splitlines() if l.startswith("mounted im:")), "mounted FXDB skipped")
    print("cargo test startup_row180_late_im (snapshot crate, own target dir): 3 passed;", line, flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--attach", action="store_true")
    parser.add_argument("--cargo", action="store_true")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    proof()
    fixture()
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
    print("OK", flush=True)


if __name__ == "__main__":
    main()
