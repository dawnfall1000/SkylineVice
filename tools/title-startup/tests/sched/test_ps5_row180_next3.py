"""Row 180 next3: preflight, ELF proofs, x64 thunk fixture, scratch attach, cargo.

  py -3.12 tools/title-startup/tests/sched/test_ps5_row180_next3.py [--attach] [--cargo]

Nothing here creates Vulkan objects (CPU identities and declarations only), so there is no RTX 5080 test.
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

import installers.sched.attach_ps5_row180_next3 as n3
from installers.sched.attach_ps5_row188_189 import _pe
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = ROOT / "target/wk-row180-next3"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BASELINE = ROOT / "target/ps5-boot-current/retail.exe"
R5 = ROOT / "target/ps5-boot-current/retail.exe"
BUILDER, BUILDER_END = 0x0252B590, 0x0252BC7C
HASH_FN, HASH_END = 0x0252EB20, 0x0252EEAD
LAYOUT_INIT = 0x0252B240


def sweep(read, lo, hi):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    return list(md.disasm(read(lo, hi - lo), lo))


def all_checks():
    checks = [(elf, raw) for elf, raw in n3.WINDOWS.items()]
    checks += [(lea, bytes.fromhex(raw)) for _, _, raw, lea in n3.SITES]
    checks += [(xor, b"\x31\xf6") for xor in n3.FLAGS_ZERO.values()]
    checks += [(elf, bytes.fromhex(raw)) for elf, raw in n3.ANCHORS.items()]
    return checks


def preflight():
    elf = ELF.read_bytes()
    for image in (BASELINE, R5):
        read_elf, read_pe = readers(elf, image.read_bytes())
        for site, raw in all_checks():
            assert read_elf(_pe(site), len(raw)) == raw == read_pe(_pe(site), len(raw)), (hex(site), image.name)
        scene, patches = bytearray(), []
        n3.install_row180_next3(scene, 0x10000000, lambda name: 0x10001000, lambda *p: patches.append(p), read_pe)
        assert len(patches) == len(n3.WINDOWS) == 3 and scene
        spans = sorted((p[0], p[0] + len(bytes.fromhex(p[1]))) for p in patches)
        assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "patch windows overlap"
        for bad, raw in all_checks():
            def damaged(rva, n, read=read_pe, target=_pe(bad), size=len(raw)):
                data = bytearray(read(rva, n))
                lo, hi = rva, rva + n
                if lo <= target < hi:
                    data[target - lo] ^= 1
                return bytes(data)
            try:
                n3.install_row180_next3(bytearray(), 0, lambda n: 0, lambda *a: (_ for _ in ()).throw(AssertionError), damaged)
            except ValueError as error:
                covering = {f"{a:#010x}" for a, r in all_checks() if a <= bad < a + len(r)}
                assert any(a in str(error) for a in covering), (hex(bad), error)
            else:
                raise AssertionError(f"damaged byte accepted at {bad:#x}")
        print(f"{image.name}: 3 declaration calls + {len(n3.ANCHORS)} semantic anchors identical in ELF and PE, "
              f"3 disjoint patches, {len(scene)} thunk bytes; damaged byte rejected for every check", flush=True)


def proof():
    elf = ELF.read_bytes()
    read_elf, _ = readers(elf, BASELINE.read_bytes())
    rd = lambda a, n: read_elf(_pe(a), n)  # noqa: E731
    # (1) the layout record: only InternRetailImBufferRecipeWords writes vtable/+0x55/+0x60.
    fn = sweep(rd, BUILDER, BUILDER_END)
    flags = sorted(i.address for i in fn if i.mnemonic == "mov" and re.fullmatch(r"byte ptr \[r13 \+ 0x55\], al", i.op_str))
    hashes = [i.address for i in fn if i.mnemonic == "mov" and i.op_str == "qword ptr [r13 + 0x60], rcx"]
    vtables = [i.address for i in fn if i.mnemonic == "lea" and i.op_str.startswith("rax, [rip")
               and i.address + i.size + i.disp == 0x0A295D80]
    assert flags == [0x0252BA9B, 0x0252BAF4] and hashes == [0x0252B88B] and vtables == [0x0252B801, 0x0252BAA1], (
        [hex(x) for x in flags], [hex(x) for x in hashes], [hex(x) for x in vtables])
    # (2) the stock hash reads key+8 once and only the record's +0x55 / +0x60 after the pair has a fragment stage.
    hf = sweep(rd, HASH_FN, HASH_END)
    key8 = [i.address for i in hf if i.mnemonic == "mov" and i.op_str == "rsi, qword ptr [rdi + 8]"]
    assert key8 == [0x0252EB2D], [hex(x) for x in key8]
    uses = [(i.address, i.op_str) for i in hf if re.search(r"\[rsi \+ 0x(55|60)\]", i.op_str)]
    assert (0x0252ED49, "byte ptr [rsi + 0x55], 0") in uses and (0x0252ED4F, "rsi, qword ptr [rsi + 0x60]") in uses, uses
    other = [u for u in uses if u[0] not in (0x0252ED49, 0x0252ED4F)]
    assert all("rsi + 0x60" in op for _, op in other), other
    # (3) every startup layout recipe is built with option a4 = 0 (ecx), so +0x55 bit 7 is clear.
    init = sweep(rd, LAYOUT_INIT, 0x0252B3A4)
    builds = [k for k, i in enumerate(init) if i.mnemonic == "call" and i.op_str == "0x252b590"]
    assert len(builds) == 4
    for k in builds:
        window = [(i.mnemonic, i.op_str) for i in init[k - 2:k]]
        assert window == [("xor", "edx, edx"), ("xor", "ecx, ecx")], window
    # (4) declarations: post-call code reads only +CF8/+C80 (+C68/+C78 for the late `im` recipes).
    text = (SRC / "sched/startup_row180_next3.rs").read_text(encoding="utf-8")
    rust = re.findall(r"call: (0x[0-9A-Fa-f_]+),\s*effect: \"(\w+)\"", text)
    assert [(int(a.replace("_", ""), 16), b) for a, b in rust] == [(s, e) for s, e, *_ in n3.SITES], rust
    allowed = {"rtdirectionalshadows": {0xCF8, 0xC80}, "cascadeshadows_processing": {0xCF8, 0xC80},
               "cascadeshadows_rendering": {0xCF8, 0xC80}, "im": {0xCF8, 0xC80, 0xC68, 0xC78}}
    for site, effect, lea_bytes, lea in n3.SITES:
        name = elf_cstring(read_elf, lea + 7 + struct.unpack_from("<i", bytes.fromhex(lea_bytes), 3)[0])
        assert name == effect, (hex(site), name)
        seen = set()
        for i in sweep(lambda a, n: rd(a, n), site + 5, site + 5 + 0x1C0):
            for match in re.finditer(r"\+ (0xc[0-9a-f]{2})\]", i.op_str):
                seen.add(int(match.group(1), 16))
        assert {0xCF8, 0xC80} <= seen <= allowed[effect], (hex(site), effect, {hex(x) for x in seen})
        # first dereference is the null-object AV the stock failure would take
        first = next(i for i in sweep(rd, site + 5, site + 40) if "+ 0xcf8" in i.op_str)
        assert first.address - site <= 0x10, hex(first.address)
    # (5) the engine's selector hashes (cmp dword [hashes+i*4], imm32 after each declaration) == Rust SELECTORS.
    spans = {"cascadeshadows_processing": (0x02F2FBEE + 5, 0x02F2FE54),
             "cascadeshadows_rendering": (0x02F2FE64 + 5, 0x02F2FE64 + 5 + 0x300),
             "im": (0x02F319F3 + 5, 0x02F319F3 + 5 + 0x100)}
    block = text[text.index("pub(crate) const SELECTORS"):]
    for effect, (lo, hi) in spans.items():
        derived = [int(i.op_str.rsplit(", ", 1)[1], 16) % (1 << 32) for i in sweep(rd, lo, hi)
                   if i.mnemonic == "cmp" and re.fullmatch(r"dword ptr \[r\w+ \+ r\w+\*4\], -?0x[0-9a-f]+", i.op_str)]
        part = block[block.index('"%s"' % effect):]
        part = part[:part.index("]")] if effect != "im" else part[:part.index("),")]
        rust_hashes = [int(x.replace("_", ""), 16) for x in re.findall(r"0x[0-9a-f_]{8,}", part)]
        assert derived == rust_hashes, (effect, [hex(x) for x in derived], [hex(x) for x in rust_hashes])
    print("ELF proof: layout record = vtable 0A295D80 / flags +0x55 / hash +0x60 written only by 0252B590; "
          "0252EB20 reads key+8 once and [rec+0x55]/[rec+0x60] only; 4 startup layout recipes use a4=0; "
          "3 declaration sites read only +CF8/+C80 (+C68/+C78 for im) right after the call", flush=True)


def elf_cstring(read, va):
    data = read(_pe(va), 40)
    return data.split(b"\0")[0].decode()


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

    scene_rva, iat_rva, mock_rva, data_rva, wrap_rva, stock_rva = (
        0x0EE00000, 0x0EE10000, 0x0EE20000, 0x0EE30000, 0x0EE40000, 0x0EE50000)
    spy, result = data_rva, data_rva + 0x100
    scene, patches = bytearray(), []
    installed = {elf: raw for elf, raw in all_checks()}
    n3.install_row180_next3(scene, scene_rva, lambda name: iat_rva, lambda *p: patches.append(p),
                            lambda rva, n: installed[rva - 0x10000][:n])
    emit(scene_rva, scene)
    emit(iat_rva, struct.pack("<Q", image + mock_rva), 0x04)
    emit(data_rva, b"\0" * 0x400, 0x04)
    # mock declare(rdi=image, rsi=name, rdx=flags, rcx=ret): spy[0..4] = args, returns spy[4]
    emit(mock_rva, b"\x48\xb8" + struct.pack("<Q", image + spy)
         + bytes.fromhex("488938" "48897008" "48895010" "48894818" "488b4020" "c3"))
    # stock entry stub (03948FC0 with the guest return word on the stack): spy2 = (rdi, rsi, [rsp])
    spy2 = spy + 0x80
    emit(stock_rva, b"\x49\xbb" + struct.pack("<Q", image + spy2)
         + bytes.fromhex("49893b" "49897308" "488b0424" "49894310" "48b8") + struct.pack("<Q", 0x7777) + b"\xc3")
    emit(_pe(n3.ENTRY), bytes.fromhex("e9") + struct.pack("<i", stock_rva - _pe(n3.ENTRY) - 5))
    for site, raw_hex, base, opcode in patches:
        emit(site, opcode + struct.pack("<i", base - site - 5) + b"\x90" * (len(bytes.fromhex(raw_hex)) - 5))
        emit(site + 5, b"\xc3")           # the guest continuation: return to the harness

    name_rva = data_rva + 0x200
    sentinel = {"r8": 0x1111111111111111, "r9": 0x4444444444444444, "r10": 0x5555555555555555}

    def wrapper(site, flags):
        w = bytearray(bytes.fromhex("53565741544155"))                 # push rbx rsi rdi r12 r13
        w += bytes.fromhex("49b8") + struct.pack("<Q", sentinel["r8"])
        w += bytes.fromhex("49b9") + struct.pack("<Q", sentinel["r9"])
        w += bytes.fromhex("49ba") + struct.pack("<Q", sentinel["r10"])
        w += bytes.fromhex("48bf") + struct.pack("<Q", image + name_rva)   # RDI = guest name
        w += bytes.fromhex("48be") + struct.pack("<Q", flags)              # RSI = flags
        w += b"\xe8" + struct.pack("<i", _pe(site) - (wrap_rva + len(w) + 5))
        w += bytes.fromhex("49bb") + struct.pack("<Q", image + result)
        w += bytes.fromhex("49894300" "49897b08" "49897310" "4d894318" "4d894b20" "4d895328")
        w += bytes.fromhex("415d415c5f5e5b" "c3")
        emit(wrap_rva, w)
        return c.WINFUNCTYPE(c.c_uint64)(image + wrap_rva)

    def qword(rva, k=0):
        return c.c_uint64.from_address(image + rva + 8 * k).value

    def regs():
        return dict(zip(("rax", "rdi", "rsi", "r8", "r9", "r10"), (qword(result, i) for i in range(6))))

    native = 0x00007FF600002000
    try:
        for site, effect, _, _ in n3.SITES:
            emit(name_rva, effect.encode() + b"\0", 0x04)
            ret_word = image + _pe(site) + 5
            # (a) bridge admits: RAX = native object, registers preserved, continuation reached
            for k in range(8):
                c.c_uint64.from_address(image + spy + 8 * k).value = 0xDEAD
            c.c_uint64.from_address(image + spy + 0x20).value = native
            c.c_uint64.from_address(image + spy2).value = 0
            wrapper(site, 0)()
            got = regs()
            assert got["rax"] == native, (hex(site), got)
            assert [qword(spy, i) for i in range(4)] == [image, image + name_rva, 0, ret_word], (
                hex(site), [hex(qword(spy, i)) for i in range(4)])
            assert qword(spy2) == 0, "the stock entry must not run on success"
            assert (got["rdi"], got["rsi"]) == (image + name_rva, 0), got
            assert all(got[r] == v for r, v in sentinel.items()), got
            # (b) bridge declines: the stock entry runs with the original args and guest return word
            c.c_uint64.from_address(image + spy + 0x20).value = 0
            wrapper(site, 0)()
            got = regs()
            assert got["rax"] == 0x7777 and qword(spy2, 0) == image + name_rva and qword(spy2, 1) == 0, got
            assert qword(spy2, 2) == ret_word, "stock entry sees the original guest return word"
            assert all(got[r] == v for r, v in sentinel.items()), got
            # (c) flags travel to the bridge unchanged
            c.c_uint64.from_address(image + spy + 0x20).value = native
            wrapper(site, 1)()
            assert qword(spy, 2) == 1
    finally:
        k32.VirtualFree(image, 0, 0x8000)
    assert bytes(scene).count(b"\x0f\x0b") >= len(patches), "reject arms are focused UD2s"
    print("x64: 3 declaration thunks pass (image, name, flags, return word) to the bridge, hand its object back in RAX "
          "and continue at the guest return; a 0 answer reaches the stock entry with the original RDI/RSI/return word; "
          "unrelated registers preserved", flush=True)


def scratch_attach():
    source = (ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")

    def replace_one(before, after):
        nonlocal source
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)

    at = "from installers.sched.attach_ps5_row180_passtables import EXPORTS as ROW180_PASSTABLES, install_row180_passtables, passtables_recipe_iat"
    replace_one(at, at + "\nfrom attach_ps5_row180_next3 import EXPORTS as ROW180_NEXT3, install_row180_next3")
    replace_one("+ ROW180_PASSTABLES", "+ ROW180_PASSTABLES + ROW180_NEXT3")
    call = "    install_row180_passtables(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)"
    replace_one(call, call + "\n    install_row180_next3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)")
    script = OUT / "attach_ps5_arena_next3.py"
    script.write_text(source, encoding="utf-8")
    staged = OUT / "retail-next3.exe"
    staged.unlink(missing_ok=True)
    subprocess.run(["py", "-3.12", str(script), str(BASELINE), str(staged)], cwd=ROOT, check=True,
                   env={**os.environ, "PYTHONPATH": str(ROOT / "tools/title-startup")})
    _, read_pe = readers(ELF.read_bytes(), staged.read_bytes())
    for site, *_ in n3.SITES:
        assert read_pe(_pe(site), 1) == b"\xe8" and read_pe(_pe(site) + 1, 4) != n3.WINDOWS[site][1:], hex(site)
        assert read_pe(_pe(site) + 1, 4) != struct.pack("<i", n3.ENTRY - site - 5)
    print("full integrated scratch attach (+ installer after passtables, export added): exit 0; "
          "3 declaration calls retargeted to thunks, no overlap with any other installer", flush=True)


def cargo_tests():
    snapshot = OUT / "snapshot/crates/skylinevice-arena-host"
    assert (snapshot / "src/sched/startup_row180_next3.rs").exists(), "build the snapshot first (see the handoff)"
    shutil.copyfile(SRC / "sched/startup_row180_next3.rs", snapshot / "src/sched/startup_row180_next3.rs")
    env = {**os.environ, "CARGO_BUILD_JOBS": "2", "CMAKE_BUILD_PARALLEL_LEVEL": "1"}
    run = subprocess.run(["cargo", "test", "--locked", "--release", "--lib", "--target-dir", str(OUT / "cargo"),
                          "startup_row180_", "--", "--nocapture"], cwd=snapshot, env=env, capture_output=True, text=True)
    (OUT / "cargo-test-final.log").write_text(run.stdout + run.stderr, encoding="utf-8")
    assert run.returncode == 0 and "test result: ok." in run.stdout, (run.stdout + run.stderr)[-1500:]
    ours = [l for l in run.stdout.splitlines() if "startup_row180_next3::tests" in l and l.startswith("test ")]
    assert len(ours) == 4 and all(l.endswith("ok") for l in ours), ours
    print("cargo test startup_row180_ (snapshot crate with the two diffs, own target dir): ok;",
          next(l for l in run.stdout.splitlines() if l.startswith("test result")), flush=True)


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
