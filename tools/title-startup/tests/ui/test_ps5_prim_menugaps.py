"""Offline preflight + native x64 fixture for the menu-path gap owner. No title execution.

1. Byte-check the 00512C2A window, every admitted return word's call, and every CDB
   breakpoint site against the ELF and both staged PEs.
2. Execute the real widened viewport thunk on x64 from synthetic guest frame chains
   (slideshow, ordinary direct, ordinary wrapped, alternates, negatives).
3. Optionally (--integrate) run a scratch copy of attach_ps5_arena.py with the old block
   replaced, proving no overlap with the full integrated installer set.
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

import ctypes as C
import os
import re
import struct
import subprocess
import sys
from pathlib import Path

HERE = _SV_START
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import installers.ui.attach_ps5_prim_menugaps as mg  # noqa: E402

ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
# Worktrees have no target/: SKYLINEVICE_BASELINE_PE points at the read-only baseline conversion.
PES = {name: Path(os.environ.get("SKYLINEVICE_BASELINE_PE", ROOT / "target" / name / "retail.exe"))
       for name in ("ps5-boot-current",)}
SHIFT = 0x10000


def elf_reader():
    data = ELF.read_bytes()
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    phes, phn = struct.unpack_from("<HH", data, 0x36)
    loads = [struct.unpack_from("<IIQQQQQQ", data, phoff + i * phes) for i in range(phn)]
    loads = [(va, off, fs) for t, fl, off, va, pa, fs, ms, al in loads if t == 1]

    def read(va, n):
        for v, o, fs in loads:
            if v <= va and va + n <= v + fs:
                return data[o + va - v:o + va - v + n]
        raise ValueError(hex(va))
    return read


def pe_reader(path):
    pe = path.read_bytes()
    nt = struct.unpack_from("<I", pe, 60)[0]
    n = struct.unpack_from("<H", pe, nt + 6)[0]
    size = struct.unpack_from("<H", pe, nt + 20)[0]
    sections = [struct.unpack_from("<III", pe, nt + 24 + size + 40 * i + 12) for i in range(n)]

    def read(elf_va, length):
        rva = elf_va + SHIFT
        for start, raw, off in sections:
            if start <= rva and rva + length <= start + raw:
                return pe[off + rva - start:off + rva - start + length]
        raise ValueError(hex(rva))
    return read


CDB_SITES = {
    # file -> list of (ELF VA, expected bytes prefix)
    "ps5-row183-camera-gate.cdb": [(0x0196A726, "4885db"), (0x0196A71C, "488b98d8ffffff"), (0x0196A730, "7420")],
    "ps5-scaleform-store-load.cdb": [(0x08CF3FF0, "554889e5"), (0x08CF40FB, "41807e1400")],
    "ps5-row180-loader-gate.cdb": [
        (0x0226D8B0, "554889e5"), (0x0226D9AD, "488b053cc54f0c"), (0x0226D9C8, "e8537fcb04"),
        (0x011C2FC3, None), (0x03005990, None), (0x064D7DD3, "e8188da5fc"),
    ],
}


def preflight():
    readers = {"eboot.elf": elf_reader(), **{k: pe_reader(v) for k, v in PES.items()}}
    for name, read in readers.items():
        window = read(mg.SITE - SHIFT, 15)
        if name == "ps5-boot-current":
            # The last staged PE already carries the previous guard: a 5-byte jmp over the original window.
            assert window[0] == 0xE9 or window == bytes.fromhex(mg.ORIGINAL), name
        else:
            assert window == bytes.fromhex(mg.ORIGINAL), name
        for ret, opcode, callee in mg.CALL_EVIDENCE:
            if opcode is None:
                continue
            raw = bytes.fromhex(opcode)
            assert read(ret - len(raw), len(raw)) == raw, (name, hex(ret))
            if callee is not None and raw[0] == 0xE8:
                assert ret + struct.unpack_from("<i", raw, 1)[0] == callee, (name, hex(ret))
        for fname, sites in CDB_SITES.items():
            for va, prefix in sites:
                got = read(va, 8)
                assert prefix is None or got.startswith(bytes.fromhex(prefix)), (name, fname, hex(va), got.hex())
        # The two row 180 producers are direct calls to the named sinks at their listed sites.
        for site, sink in ((0x011C2FC3, 0x014C9990), (0x03005990, 0x01BCBCD0)):
            op = read(site, 5)
            assert op[0] == 0xE8 and site + 5 + struct.unpack_from("<i", op, 1)[0] == sink, (name, hex(site))
    # The CDB files must reference exactly the sites checked above.
    for fname, sites in CDB_SITES.items():
        text = (ROOT / 'tools/boot' / fname).read_text()
        found = {int(m, 16) - SHIFT for m in re.findall(r"retail\+0x([0-9a-f]+)", text)}
        listed = {va for va, _ in sites}
        data_cells = {0x0C161A18, 0x0C161A1C}  # table C161A00 entry 1 fields read by the loader gate
        informational = {0x0196A71C, 0x0196A730}  # checked bytes only; the one armed site is 0196A726
        assert found - data_cells == listed - informational, (fname, sorted(hex(x) for x in found ^ listed))
    print(f"byte preflight: window + {len(mg.CALL_EVIDENCE)} admitted returns + CDB sites on ELF and {len(PES)} PEs passed")


# ------------------------------------------------------------------ x64 fixture
def run_thunk_fixture():
    k = C.WinDLL("kernel32")
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    size = 0x01B00000
    base = k.VirtualAlloc(None, size, 0x3000, 0x40)
    assert base
    scene = 0x01A00000          # thunk fragment RVA
    iat = scene - 0x100         # export cell
    data = scene + 0x8000       # guest registers + frames
    stub = scene + 0x7000       # harness entry / spy / landing
    spy = stub + 0x200
    land = mg.SITE + 15

    def put(rva, b):
        b = bytes.fromhex(b) if isinstance(b, str) else bytes(b)
        C.memmove(base + rva, b, len(b))

    def q(rva):
        return C.c_uint64.from_address(base + rva).value

    def rel(rva_next, target):
        return struct.pack("<i", target - rva_next)

    try:
        thunk = mg.build_ordered_viewport_thunk(scene, iat)
        code = thunk.finish()
        put(scene, code)
        put(iat, struct.pack("<Q", base + spy))
        # Guest register block: rbx, rbp, rcx, rsi, ymm0(32), status, calls, args(4)
        R = {"rbx": data, "rbp": data + 8, "rcx": data + 16, "rsi": data + 24, "ymm": data + 32,
             "status": data + 64, "calls": data + 72, "a0": data + 80, "a1": data + 88, "a2": data + 96,
             "a3": data + 104, "xmm_seen": data + 112, "marker": data + 128}
        # Harness entry: save win64 nonvolatiles used by the guest, load guest registers, jump to thunk.
        e = bytearray(bytes.fromhex("53555657"))  # push rbx,rbp,rsi,rdi

        def load(opcode, field):  # mov reg,[rip+field]
            at = stub + len(e) + len(opcode) // 2 + 4
            e.extend(bytes.fromhex(opcode) + rel(at, R[field]))
        load("488b1d", "rbx")
        load("488b2d", "rbp")
        load("488b0d", "rcx")
        load("488b35", "rsi")
        at = stub + len(e) + 4 + 4
        e.extend(bytes.fromhex("c5fa6f05") + rel(at, R["ymm"]))  # vmovdqu xmm0,[ymm]
        e.extend(b"\xe9" + rel(stub + len(e) + 5, scene))
        put(stub, e)
        # Spy: SysV (rdi=image, rsi=receiver, rdx=descriptor, rcx=normalized*) -> eax=status.
        s = bytearray()

        for field, op in (("a0", "48893d"), ("a1", "488935"), ("a2", "488915"), ("a3", "48890d")):
            at = spy + len(s) + 3 + 4
            s.extend(bytes.fromhex(op) + rel(at, R[field]))
        s.extend(bytes.fromhex("c5fa6f01"))  # vmovdqu xmm0,[rcx]
        at = spy + len(s) + 4 + 4
        s.extend(bytes.fromhex("c5fa7f05") + rel(at, R["xmm_seen"]))
        s.extend(bytes.fromhex("ff05") + rel(spy + len(s) + 6, R["calls"]))  # inc dword [calls]
        at = spy + len(s) + 2 + 4
        s.extend(bytes.fromhex("8b05") + rel(at, R["status"]))  # mov eax,[status]
        s.extend(b"\xc3")
        put(spy, s)
        # Landing at the stock continuation: mark, then unwind the harness pushes.
        lnd = bytearray(bytes.fromhex("c705"))
        lnd.extend(rel(land + 2 + 4 + 4, R["marker"]))
        lnd.extend(struct.pack("<I", 0x55))
        lnd.extend(bytes.fromhex("5f5e5d5bc3"))
        put(land, lnd)

        traps = []
        handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

        @handler_type
        def handler(p):
            rip = C.c_uint64.from_address(p[1] + 0xF8)
            if C.c_uint32.from_address(p[0]).value != 0xC000001D or not (base + scene <= rip.value < base + scene + len(code)):
                return 0
            if C.string_at(rip.value, 2) != b"\x0f\x0b":
                return 0
            traps.append(rip.value)
            rip.value = base + land
            return -1
        k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, handler_type]
        k.AddVectoredExceptionHandler.restype = C.c_void_p
        k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
        veh = k.AddVectoredExceptionHandler(1, handler)
        assert veh

        frames_rva = data + 0x1000
        receiver = data + 0x400        # RBX target (opaque)
        legacy = data + 0x500          # stock RCX target for the replay case
        descriptor = data + 0x600
        ymm = bytes(range(0x10, 0x20))

        def va(rva):
            return base + rva

        def ret_word(elf):
            return va(mg._pe(elf))

        def build(chain, rcx=0):
            """chain: return words (ELF VA or raw int) stored at [frame_i+8]; frame i links to i+1."""
            put(data + 0x400, bytes(0x300))
            put(legacy, bytes(0x400))
            put(R["rbx"], struct.pack("<Q", va(receiver)))
            put(R["rbp"], struct.pack("<Q", va(frames_rva)))
            put(R["rcx"], struct.pack("<Q", va(legacy) if rcx else 0))
            put(R["rsi"], struct.pack("<Q", va(descriptor)))
            put(R["ymm"], ymm + bytes(16))
            put(R["calls"], struct.pack("<Q", 0))
            put(R["marker"], struct.pack("<Q", 0))
            put(R["xmm_seen"], bytes(16))
            for i, elf in enumerate(chain):
                f = frames_rva + 0x20 * i
                put(f, struct.pack("<Q", va(frames_rva + 0x20 * (i + 1))))
                put(f + 8, struct.pack("<Q", ret_word(elf) if elf is not None else 0x1234))

        def run(chain, status=1, rcx=0):
            build(chain, rcx)
            put(R["status"], struct.pack("<Q", status))
            before = len(traps)
            C.CFUNCTYPE(C.c_uint64)(base + stub)()
            trapped = len(traps) - before
            calls = q(R["calls"]) & 0xFFFFFFFF
            assert (trapped == 0) == (q(R["marker"]) == 0x55) or trapped, "landing"
            return calls, trapped

        B = mg.RET_00512B40
        A = mg.RET_018E4A50
        S = mg.SLIDESHOW_RANGE_RETURNS
        O = mg.ORDERED_RECORD_RETURNS
        W = mg.WRAPPER_RETURN
        K = mg.RECORD_WALKER_RETURN
        Rt = mg.ROOT_RETURN
        admitted = []
        for a in A:
            for sv in S:
                admitted.append(("slideshow direct", [B, a, sv, Rt]))
                admitted.append(("slideshow wrapped", [B, a, W, sv, Rt]))
            for o in O:
                admitted.append(("ordinary direct", [B, a, o, K, Rt]))
                admitted.append(("ordinary wrapped", [B, a, W, o, K, Rt]))
        for label, chain in admitted:
            calls, trapped = run(chain)
            assert (calls, trapped) == (1, 0), (label, chain)
            assert q(R["marker"]) == 0x55
            assert q(R["a0"]) == base and q(R["a1"]) == va(receiver) and q(R["a2"]) == va(descriptor), label
            assert C.string_at(base + R["xmm_seen"], 16) == ymm, label
            assert C.string_at(base + legacy, 16) == bytes(16), "admitted native arm must not store the viewport"

        rejected = {
            "wrong frame0": [mg.RET_00512B40 + 1, A[0], S[0], Rt],
            "wrong frame1": [B, 0x018E4961, S[0], Rt],
            "unknown frame2": [B, A[0], None, Rt],
            "ordinary missing walker": [B, A[0], O[0], None, Rt],
            "ordinary other 018E4600 caller": [B, A[0], O[0], 0x02DA785C, Rt],
            "ordinary wrong root": [B, A[0], O[0], K, None],
            "wrapped wrong inner": [B, A[0], W, None, K, Rt],
            "wrapped missing walker": [B, A[0], W, O[1], 0x02DA785C, Rt],
            "slideshow wrong root": [B, A[0], S[1], None],
            "wrapped slideshow wrong root": [B, A[0], W, S[2], 0x0113D11E],
        }
        for label, chain in rejected.items():
            calls, trapped = run(chain)
            assert (calls, trapped) == (0, 1), (label, calls, trapped)
        # Native publication refusal (status 0 or 2) takes the focused UD2 after the call.
        for status in (0, 2):
            calls, trapped = run([B, A[0], O[0], K, Rt], status=status)
            assert (calls, trapped) == (1, 1), status
        # Legacy receiver present: stock replay, never the native call, whatever the chain.
        for chain in ([B, A[0], O[0], K, Rt], [None, None]):
            calls, trapped = run(chain, rcx=1)
            assert (calls, trapped) == (0, 0)
            assert q(R["marker"]) == 0x55
            assert C.string_at(base + legacy + 0x1C0, 16) == ymm and C.string_at(base + legacy + 0x280, 1) == b"\x01"
        k.RemoveVectoredExceptionHandler(veh)
        print(f"x64 thunk fixture: {len(admitted)} admitted chains, {len(rejected)} negative chains, "
              "native-refusal UD2 x2, legacy-receiver stock replay x2 passed")
    finally:
        k.VirtualFree(base, 0, 0x8000)


# ------------------------------------------------------------------ integration
def integrate():
    """Run a scratch attach_ps5_arena.py with the old 00522C2A block replaced by this installer."""
    scratch = Path.home() / "AppData/Local/hermes/cache/scratch/mg-integrate"
    scratch.mkdir(parents=True, exist_ok=True)
    src = (HERE / "installers/abi/attach_ps5_arena.py").read_text()
    if "install_ordered_viewport_guard(scene_code," in src:
        # Already integrated: the real installer is the integration test.
        out = scratch / "integrated.exe"
        out.unlink(missing_ok=True)
        r = subprocess.run([sys.executable, str(HERE / "installers/abi/attach_ps5_arena.py"), str(PES["ps5-boot-current"]), str(out)],
                           capture_output=True, text=True, cwd=ROOT)
        assert r.returncode == 0, r.stderr[-2000:]
        print("integrated attach_ps5_arena.py already installs the widened guard: exit 0")
        out.unlink()
        return
    start = src.index("    site = 0x00522C2A\n")
    end = src.index("    # Guard the selected content and target operations before they enter the\n")
    new = src[:start] + ("    from installers.ui.attach_ps5_prim_menugaps import install_ordered_viewport_guard\n"
                         "    install_ordered_viewport_guard(scene_code, scene_code_rva, export_iat_rva, app_retarget)\n\n") + src[end:]
    script = scratch / "attach_ps5_arena_scratch.py"
    script.write_text(new)
    for stage in ("ps5-boot-current",):  # attach() accepts only the verified baseline conversion
        out = scratch / f"{stage}.exe"
        for stale in (out, scratch / f"{stage}-stock.exe"):
            stale.unlink(missing_ok=True)
        env = {**__import__("os").environ, "PYTHONPATH": str(HERE)}
        r = subprocess.run([sys.executable, str(script), str(PES[stage]), str(out)], env=env, capture_output=True, text=True, cwd=ROOT)
        print(stage, "exit", r.returncode, (r.stdout + r.stderr).strip().splitlines()[-3:])
        assert r.returncode == 0, r.stderr[-2000:]
        stock = subprocess.run([sys.executable, str(HERE / "installers/abi/attach_ps5_arena.py"), str(PES[stage]), str(scratch / f"{stage}-stock.exe")],
                               capture_output=True, text=True, cwd=ROOT)
        assert stock.returncode == 0, stock.stderr[-2000:]
        a, b = out.read_bytes(), (scratch / f"{stage}-stock.exe").read_bytes()
        assert len(a) == len(b)
        diff = [i for i in range(0, len(a), 4096) if a[i:i + 4096] != b[i:i + 4096]]
        print(stage, "integrated with widened guard:", len(a), "bytes, installer ran with every other arm; differing 4 KiB pages:", len(diff))
        out.unlink()
        (scratch / f"{stage}-stock.exe").unlink()


if __name__ == "__main__":
    preflight()
    run_thunk_fixture()
    if "--integrate" in sys.argv:
        integrate()
