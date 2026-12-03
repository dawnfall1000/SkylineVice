"""Row-180 C26 planner follow-up fixtures: byte preflight on the ELF and both PEs, executed x64.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c26_planner.py            # preflight + x64 thunks
    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c26_planner.py --cargo    # + real RTX 5080 tests

The x64 fixture drives the emitted thunks with ABI-checking bridge stubs. It is not a title run.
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
import mmap
import os
from pathlib import Path
import struct
import subprocess
import sys

import installers.sched.attach_ps5_row180_c26 as base
import installers.sched.attach_ps5_row180_c26_planner as plan
from tests.sched.test_ps5_row180_ph_g1 import elf_reader, pe_reader

REPO = Path(os.environ.get("SKYLINEVICE_FIXTURE_REPO", _SV_ROOT))
PE = 0x10000
SCENE = 0x10000000
IAT = SCENE + 0x8000
SINK = SCENE + 0x9000
BRIDGE = {"slice": SCENE + 0xA000, "settexture": SCENE + 0xA100}
VCALL = SCENE + 0xB000
WITNESS = SCENE + 0xC000
FILES = (
    (REPO / "_decomp/ps5-retail/eboot.elf", elf_reader),
    (REPO / "target/ps5-boot-current/retail.exe", pe_reader),
    (REPO / "target/ps5-boot-native-menu-graph-g345/retail.exe", pe_reader),
)


def iat(symbol):
    return IAT + 8 * plan.EXPORTS.index(symbol)


def install(read, *, enable=True, reader=None):
    code, patches = bytearray(), []
    n = plan.install_row180_c26_planner(code, SCENE, iat, lambda *p: patches.append(p), reader or read, enable=enable)
    return n, bytes(code), tuple(patches)


def preflight():
    built = []
    for path, factory in FILES:
        with path.open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as blob:
            read = factory(blob)
            assert install(read, enable=False) == (0, b"", ())
            n, code, patches = install(read)
            assert n == len(patches) == 5, n
            built.append((code, patches))
            # The catalog retains provenance; the emitted base windows must already
            # exclude the planner and readers3 replacements. Do not mask an overlap
            # by filtering the actual output or merging duplicate starts into a dict.
            from installers.sched import attach_ps5_row180_c26_readers3 as readers3
            replaced = plan.REPLACED_GUARDS | readers3.REPLACED_GUARDS
            assert replaced <= {site for site, _, _ in base.GUARDS}
            base_patches, _ = base._build(SCENE + 0x100000, lambda s: IAT, read)
            assert not ({rva - PE for rva, *_ in base_patches} & replaced)
            third = []
            readers3.install_row180_c26_readers3(bytearray(), SCENE, lambda _: IAT,
                lambda *p: third.append(p), read, enable=True)
            ranges = sorted((rva, rva + len(bytes.fromhex(orig)))
                for rva, orig, *_ in [*base_patches, *patches, *third])
            assert all(a[1] <= b[0] for a, b in zip(ranges, ranges[1:])), "overlapping windows"
            # Corrupting any byte class of any window (first, middle, last, rejoin anchor) refuses
            # atomically.
            for rva, original, _, _ in patches:
                site, length = rva - PE, len(bytes.fromhex(original))
                for offset in {0, 3, length // 2, length - 1, length}:
                    def corrupt(at_rva, count, site=site, offset=offset):
                        seq = bytearray(read(at_rva, count))
                        at = site + PE + offset - at_rva
                        if 0 <= at < count:
                            seq[at] ^= 0xFF
                        return bytes(seq)
                    try:
                        install(read, reader=corrupt)
                    except ValueError as error:
                        assert "C26" in str(error) or "Unexpected" in str(error), error
                    else:
                        raise AssertionError(f"corrupt byte {offset} of {site:08X} accepted")
            print(f"{path.parent.name}/{path.name}: 5 windows, anchors and corruption refusals verified", flush=True)
    assert built[0] == built[1] == built[2]
    return built[0]


def asm_bridge(image, checks, result):
    """SysV bridge stub: increments WITNESS and returns `result` only if every register matches."""
    out = bytearray()
    fixups = []
    regs = {"rdi": "4c39df", "rsi": "4c39de", "rdx": "4c39da", "rcx": "4c39d9"}
    for reg, value in checks:
        out += b"\x49\xbb" + struct.pack("<Q", value)
        out += bytes.fromhex(regs[reg])
        out += b"\x0f\x85"
        fixups.append(len(out))
        out += b"\0\0\0\0"
    out += b"\x49\xbb" + struct.pack("<Q", image + WITNESS) + b"\x49\xff\x03"
    out += b"\xb8" + struct.pack("<I", result) + b"\xc3"
    for at in fixups:
        struct.pack_into("<i", out, at, len(out) - at - 4)
    out += b"\xb8\x07\x00\x00\x00\xc3"  # mismatch: neither stock, native nor refusal
    return bytes(out)


def execute(code, patches):
    k = c.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32, c.c_uint32]
    k.VirtualAlloc.restype = c.c_void_p
    k.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32]
    image = k.VirtualAlloc(None, SCENE + 0x10000, 0x2000, 4)
    assert image
    q = lambda n: struct.pack("<Q", n)

    def put(rva, data):
        page = rva & -4096
        assert k.VirtualAlloc(image + page, rva - page + len(data), 0x1000, 0x40)
        c.memmove(image + rva, bytes(data), len(data))

    def jmp(at, target):
        return b"\xe9" + struct.pack("<i", target - at - 5)

    try:
        put(SCENE, code)
        for rva, original, entry, op in patches:
            assert op == b"\xe9"
            put(rva, jmp(rva, entry).ljust(len(bytes.fromhex(original)), b"\x90"))
        put(IAT, q(image + BRIDGE["slice"]) + q(image + BRIDGE["settexture"]))
        put(WITNESS, q(0))
        witness = c.c_uint64.from_address(image + WITNESS)
        invoke = c.CFUNCTYPE(c.c_uint64)(image + SINK)

        def bridge(name, checks, result):
            put(BRIDGE[name], asm_bridge(image, checks, result))

        popall = bytes.fromhex("5b415d415cc3")  # pop rbx; pop r13; pop r12; ret
        save = bytes.fromhex("41544155" "53")  # push r12; push r13; push rbx

        # ---- slice loops -------------------------------------------------------------------
        table = (c.c_uint64 * 8)()
        backed = (c.c_uint64 * 8)(0, 0x1111_0000, 0)  # [x+8] != 0: a stock console backing
        unbacked = (c.c_uint64 * 8)()
        for site, rejoin, fall in ((0x06476991, 0x064769DC, 0x0647699E), (0x06476DE9, 0x06476E4D, 0x06476DF1)):
            index = 5
            tbl = c.addressof(table)
            # Native continuation: R12 + R13 + RAX + 0x1000; stock fallthrough also adds RCX + RDX.
            put(rejoin + PE, bytes.fromhex("4c01e0" "4c01e8") + b"\x48\x05" + struct.pack("<i", 0x1000) + popall)
            put(fall + PE, bytes.fromhex("4c01e0" "4c01e8" "4801c8" "4801d0") + b"\x48\x05" + struct.pack("<i", 0x2000) + popall)

            def run():
                prefix = (save + b"\x48\xb8" + q(tbl) + b"\xb9" + struct.pack("<I", index)
                          + b"\x49\xbc" + q(0x120000) + b"\x49\xbd" + q(0x130000))
                put(SINK, prefix + jmp(SINK + len(prefix), site + PE))
                before = witness.value
                got = invoke()
                return got, witness.value - before

            base_value = tbl + 0x120000 + 0x130000
            checks = [("rdi", image), ("rsi", site), ("rdx", index), ("rcx", tbl)]
            # Native: the stock null arm continuation, registers preserved, the console backing
            # never dereferenced (the entry is not even mapped here).
            table[index] = 0
            bridge("slice", checks, 1)
            got, hits = run()
            assert (got, hits) == (base_value + 0x1000, 1), (hex(got), hits)
            # Stock, entry with a backing: original instructions execute and fall through.
            table[index] = c.addressof(backed)
            bridge("slice", checks, 0)
            got, hits = run()
            assert (got, hits) == (base_value + c.addressof(backed) + backed[1] + 0x2000, 1), (hex(got), hits)
            if site == 0x06476991:
                # Stock, entry without a backing: the re-encoded rel32 JE reaches the null target.
                table[index] = c.addressof(unbacked)
                got, hits = run()
                assert (got, hits) == (base_value + 0x1000, 1), (hex(got), hits)
            # Refusal lands on the focused UD2 that follows the thunk.
            trap = []
            handler_type = c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
            bridge("slice", checks, 2)
            # The reject label is the final 0F 0B of this thunk; find it from the emitted code.
            entry = next(e for r, _, e, _ in patches if r == site + PE)
            end = next((e for r, _, e, _ in sorted(patches, key=lambda p: p[2]) if e > entry), SCENE + len(code))
            body = bytes(code[entry - SCENE:end - SCENE])
            trap_ip = image + entry + body.rindex(b"\x0f\x0b")

            @handler_type
            def on_exception(p, trap_ip=trap_ip, trap=trap):
                record, context = p[0], p[1]
                if c.c_uint32.from_address(record).value != 0xC000001D or c.c_uint64.from_address(record + 16).value != trap_ip:
                    return 0
                trap.append(trap_ip)
                # Resume at the native continuation, which has a clean return path.
                c.c_uint64.from_address(context + 0xF8).value = image + rejoin + PE
                return -1

            k.AddVectoredExceptionHandler.argtypes = [c.c_ulong, handler_type]
            k.AddVectoredExceptionHandler.restype = c.c_void_p
            k.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
            handle = k.AddVectoredExceptionHandler(1, on_exception)
            try:
                run()
            finally:
                assert k.RemoveVectoredExceptionHandler(handle)
            assert trap == [trap_ip], trap
        print("x64: slice loops: native arm, stock fallthrough, stock null target, refusal UD2", flush=True)

        # ---- LUT +D8 setters ------------------------------------------------------------------
        lut_obj = (c.c_uint64 * 4)()
        backing = (c.c_uint64 * 8)()
        backing[5] = 0x5151  # [[LUT+8]+28h]
        lut_obj[1] = c.addressof(backing)
        put(plan.LUT + PE, q(c.addressof(lut_obj)))
        put(plan.SLOT_WORD + PE, struct.pack("<H", 0x2A4))
        vtable = (c.c_uint64 * 40)()
        vtable[0xD8 // 8] = image + VCALL
        iface = (c.c_uint64 * 4)(c.addressof(vtable))
        put(VCALL, bytes.fromhex("4889d0" "4831f0" "4831f8c3"))  # rax = rdx ^ rsi ^ rdi
        for site in plan.SET_TEXTURE:
            put(site + 34 + PE, b"\x5b\xc3")  # continuation: pop rbx; ret (RAX is what the setter left)
            prefix = b"\x53" + b"\x48\xbb" + q(c.addressof(iface)) + b"\x48\xb8" + q(0x77)
            put(SINK, prefix + jmp(SINK + len(prefix), site + PE))
            checks = [("rdi", image), ("rsi", site), ("rdx", 0x2A4), ("rcx", c.addressof(iface))]
            bridge("settexture", checks, 1)
            before = witness.value
            assert invoke() == 0x77 and witness.value - before == 1  # call skipped, RAX untouched
            bridge("settexture", checks, 0)
            before = witness.value
            # Stock: the original eight instructions run, including the real indirect call.
            assert invoke() == (0x5151 ^ 0x2A4 ^ c.addressof(iface)) and witness.value - before == 1
        print("x64: LUT setters: native skip with exact (image, site, slot, ctx), stock vcall replay", flush=True)
    finally:
        assert k.VirtualFree(image, 0, 0x8000)


def run_cargo():
    import shutil

    work = REPO / "target/wk-c26plan"
    crate = work / "arena-host"
    source = REPO / "crates/skylinevice-arena-host"
    if crate.exists():
        shutil.rmtree(crate)
    crate.mkdir(parents=True)
    shutil.copytree(source / "src", crate / "src")
    shutil.copytree(source / "tests", crate / "tests")
    shutil.copy2(_SV_ROOT / "Cargo.lock", crate / "Cargo.lock")
    manifest = (source / "Cargo.toml").read_text()
    for dependency in ("native-streaming", "render-capture"):
        manifest = manifest.replace(f"../../{dependency}", (REPO / "tools" / dependency).as_posix())
    (crate / "Cargo.toml").write_text(manifest)

    def replace(file, before, after):
        text = file.read_text(encoding="utf-8")
        assert text.count(before) == 1, (file, before)
        file.write_text(text.replace(before, after), encoding="utf-8")

    replace(crate / "src/lib.rs", "mod startup_row180_c26;", "mod startup_row180_c26;\nmod startup_row180_c26_planner;")
    owner = crate / "src/sched/startup_row180_c26.rs"
    patch = (work / "c26-owner-test-hooks.diff.rs").read_text(encoding="utf-8")
    replace(owner, "#[cfg(test)]\nmod tests {", patch + "\n#[cfg(test)]\nmod tests {")
    env = {**os.environ, "VK_LOADER_LAYERS_DISABLE": "~implicit~", "CARGO_BUILD_JOBS": "2", "CMAKE_BUILD_PARALLEL_LEVEL": "1"}
    common = ["--locked", "--release", "--manifest-path", str(crate / "Cargo.toml"), "--target-dir", str(work / "build")]
    subprocess.run(["cargo", "test", *common, "--lib", "startup_row180_c26_planner", "--", "--nocapture"],
                   cwd=REPO, check=True, timeout=3600, env=env)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cargo", action="store_true")
    args = parser.parse_args()
    execute(*preflight())
    if args.cargo:
        run_cargo()


if __name__ == "__main__":
    sys.path.insert(0, str(_SV_START))
    main()
