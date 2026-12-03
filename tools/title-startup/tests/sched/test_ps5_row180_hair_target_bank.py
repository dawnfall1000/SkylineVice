"""Verify hair extent bank patch bytes, Windows thunks, and Vulkan allocations."""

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
import ctypes as C
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import tempfile

import installers.sched.attach_ps5_row180_hair_extent_bank as hooks

ROOT = _SV_ROOT
OUT = ROOT / "target/wk-hairA2"
SCENE, WRAPPER, CLEANUP, STUB = 0x2000, 0x1000, 0x1200, 0x8000
IAT = {name: 0x7000 + i*8 for i, name in enumerate(hooks.EXPORTS)}


def relative(op, site, target):
    return op + struct.pack("<i", target - site - len(op) - 4)


def preflight():
    files = {
        "elf": ROOT / "_decomp/ps5-retail/eboot.elf",
        "baseline": ROOT / "target/ps5-boot-current/retail.exe",
        "staged": ROOT / "target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe",
    }
    reports = {profile: hooks.inspect_image(path, profile) for profile, path in files.items()}
    for profile, report in reports.items():
        print(f"{profile}: {len(report)} byte-checked windows")
        for suspect in report:
            def read_dirty(rva, size):
                ident = f"{rva-0x10000:08X}"
                return bytes(size) if ident == suspect else bytes.fromhex(report[ident])
            try:
                hooks.check_windows(read_dirty, profile)
            except ValueError as exc:
                assert suspect in str(exc)
            else:
                raise AssertionError(f"preflight admitted modified {profile} ELF {suspect}")

    windows = {hooks._pe(int(site, 16)): bytes.fromhex(raw) for site, raw in reports["baseline"].items()}
    fences = [hooks._pe(site) for site in hooks.FENCES]
    # The historical staged receipt proves the concrete dependencies. The
    # fixture supplies synthetic already-installed fences at relocated RVAs.
    scene = bytearray()
    for site in fences:
        raw = windows[site]
        windows[site] = relative(b"\xe9", site, SCENE+len(scene)).ljust(len(raw), b"\x90")
        scene.extend(hooks._SAVE + b"\x0f\x0b")
    initial = bytes(scene)
    patches = []

    def retarget(site, old, target, opcode):
        assert windows[site] == bytes.fromhex(old)
        patches.append((site, old, target, opcode))

    def install(read):
        hooks.install_row180_hair_extent_bank(scene, SCENE, IAT.__getitem__, retarget, read)

    for fence in fences:
        try:
            install(lambda site, size: b"\x90"*size if site == fence else windows[site][:size])
        except ValueError as exc:
            assert f"{fence-0x10000:08X}" in str(exc) and not patches and scene == initial
        else:
            raise AssertionError(f"installer admitted absent dependency PE {fence:08X}")
    install(lambda site, size: windows[site][:size])
    spans = sorted((site, site + len(bytes.fromhex(old))) for site, old, *_ in patches)
    combined = sorted(spans + [(site, site+len(windows[site])) for site in fences])
    assert all(prev[1] <= curr[0] for prev, curr in zip(combined, combined[1:]))
    (OUT / "preflight.json").write_text(json.dumps({
        "windows": reports, "scene_sha256": hashlib.sha256(scene).hexdigest(),
        "patches": [{"rva": f"{rva:08X}", "stock": old, "thunk_rva": f"{thunk:08X}",
                     "opcode": op.hex()} for rva, old, thunk, op in patches],
    }, indent=2) + "\n")
    (OUT / "hair-extent-bank-thunks.bin").write_bytes(scene[len(initial):])
    print(f"{len(patches)} nonoverlapping patches; {len(fences)} dependency checks")
    return scene, patches


def execute_thunks(scene, patches):
    """Run actual installer output on sparse Windows pages; never boot retail."""
    k32 = C.WinDLL("kernel32", use_last_error=True)
    alloc, free = k32.VirtualAlloc, k32.VirtualFree
    alloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    alloc.restype = C.c_void_p
    free.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    base = alloc(None, 0x0C100000, 0x2000, 0x01)
    assert base
    pages = set()

    def write(rva, data):
        data = bytes(data)
        for p in range(rva & -0x1000, (rva+len(data)+0xFFF) & -0x1000, 0x1000):
            if p not in pages:
                assert alloc(base+p, 0x1000, 0x1000, 0x40) == base+p
                pages.add(p)
        C.memmove(base+rva, data, len(data))

    def imm(reg, val):
        return bytes((0x48 | (reg >> 3), 0xB8 | (reg & 7))) + struct.pack("<Q", val)

    def capture(buf, regs):
        # MOV [r11+disp8], GPR; r11 is deliberately caller-clobbered.
        code = imm(11, C.addressof(buf))
        for i, reg in enumerate(regs):
            code += bytes((0x49 | ((reg >> 3) << 2), 0x89, 0x43 | ((reg & 7) << 3), i*8))
        return code

    def read_stack(buf, start, count, offset):
        code = imm(11, C.addressof(buf)+start*8)
        for i in range(count):
            code += bytes.fromhex("4c8b5424") + bytes((offset+i*8,))  # mov r10,[rsp+offset]
            code += bytes.fromhex("4d8953") + bytes((i*8,))
        return code

    observed = (C.c_uint64 * 12)()
    incoming = (C.c_uint64 * 12)()
    original = (C.c_uint64 * 12)()
    rec = (C.c_uint64 * 12)()
    # First qword contains a single-byte mode and nonzero neighbours. Two
    # further qwords make any erroneous POP/RSP advance observable.
    args = (0x123456789ABCDE01, 0xFFEEDDCCBBAA8877, 0x1020304050607080)
    cleanup = bytes.fromhex("4883c420415e415c5e5f5bc3")
    input_regs = [7, 6, 2, 1, 8, 9]
    live_regs = [7, 6, 2, 1, 0, 3, 12, 4, 10]
    shell_rva = hooks._pe(hooks.SHELL)
    shell = base+shell_rva
    owner_b = 0x1234560077889900
    regs = {7: shell, 6: 0xF123456700000781, 2: 0xE987654300000439,
            1: 0xCEAC012300000020, 8: 0x899988880000002C, 9: 0x9888777700000094,
            3: owner_b, 12: 0x314159, 14: shell, 0: 0x76543210}
    specs = {site-0x10000: (site, old, target, op) for site, old, target, op in patches}
    limits = [patch[2] for patch in patches[1:]] + [SCENE+len(scene)]
    traps = {site-0x10000: base+end-2 for (site, *_), end in zip(patches, limits)}
    by_trap = {addr: elf for elf, addr in traps.items()}
    wanted, seen = [], []

    class ExceptionPointers(C.Structure):
        _fields_ = [("record", C.c_void_p), ("context", C.c_void_p)]

    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(ExceptionPointers))
    @handler_type
    def handler(exc):
        ep = exc.contents
        address = C.c_uint64.from_address(ep.record + 16).value
        if C.c_uint32.from_address(ep.record).value != 0xC000001D or wanted != [address]:
            return 0
        seen.append(address)
        # Reject paths of CALL detours retain the real return PC. The fixture
        # discards that word, then resumes only its own cleanup trampoline.
        if specs[by_trap[address]][3] == b"\xe8":
            rsp = C.c_uint64.from_address(ep.context + 152)
            if C.c_uint64.from_address(rsp.value).value != base + specs[by_trap[address]][0] + 5:
                return 0
            rsp.value += 8
        C.c_uint64.from_address(ep.context + 248).value = base+CLEANUP
        return -1

    def stub(key, result, *, stack=False):
        at = STUB + 0x200*list(hooks.EXPORTS).index(hooks._SYMBOLS[key])
        write(IAT[hooks._SYMBOLS[key]], struct.pack("<Q", base+at))
        code = capture(incoming, input_regs+[4])
        if stack:
            code += read_stack(incoming, 7, 3, 8)
        # Exercise GPR, flags and vector restoration rather than relying on
        # an accidentally transparent C-style stub.
        code += bytes.fromhex("31ff31f631d231c94531c04531c9c5fc77")
        write(at, code+imm(0, result)+b"\xc3")

    def stock_probe(elf):
        code = capture(original, input_regs) + read_stack(original, 6, 4, 0)
        write(hooks._pe(elf), code + b"\xc3")

    def call(elf, override=None, trap=False):
        rva, old, _, _ = specs[elf]
        at = rva + len(bytes.fromhex(old))
        registers = regs | (override or {})
        C.memset(C.addressof(observed), 0, C.sizeof(observed))
        C.memset(C.addressof(incoming), 0, C.sizeof(incoming))
        C.memset(C.addressof(original), 0, C.sizeof(original))
        # Capture flags before any continuation code alters them. The real
        # 0647E37B instruction then loads Tail B's argument from RBX.
        tail = bytes.fromhex("9c415a") + capture(observed, live_regs)
        if elf == hooks.INITIAL:
            tail += bytes.fromhex("4889df") + capture(rec, [7])
        tail += read_stack(observed, 9, 3, 0)
        write(at, tail + cleanup)
        code = bytes.fromhex("535756415441564883ec20")
        for i, val in enumerate(args):
            code += imm(0, val) + bytes.fromhex("48894424") + bytes((i*8,))
        for reg, val in registers.items():
            code += imm(reg, val)
        code += bytes.fromhex("f9")  # STC, and no intervening flag writes.
        write(WRAPPER, code + relative(b"\xe9", WRAPPER+len(code), rva))
        wanted[:] = [traps[elf]] if trap else []
        seen.clear()
        C.WINFUNCTYPE(None)(base+WRAPPER)()
        assert seen == wanted
        if not trap:
            assert list(observed)[9:12] == list(args)
            assert observed[8] & 1 == (0 if elf == 0x011E986C else 1)
        return registers, at

    add = k32.AddVectoredExceptionHandler
    add.argtypes = [C.c_ulong, handler_type]
    add.restype = C.c_void_p
    remove = k32.RemoveVectoredExceptionHandler
    remove.argtypes = [C.c_void_p]
    try:
        write(SCENE, scene)
        write(CLEANUP, cleanup)
        for site, old, thunk, op in patches:
            write(site, relative(op, site, thunk).ljust(len(bytes.fromhex(old)), b"\x90"))
        stock_probe(0x040B98F0)
        stock_probe(0x0647E4A0)
        stock_probe(0x0647AF00)
        token = add(1, handler)
        assert token
        try:
            for site in (hooks.INITIAL, hooks.RECREATE):
                for status in (0, 1, 2, 3):
                    stub("prepare", status, stack=True)
                    initial, rejoin = call(site, trap=status == 3)
                    assert list(incoming)[:6] == [base, base+rejoin, shell, 1921, 1081, 0x20]
                    assert incoming[6] & 15 == 8
                    assert [word & 0xFFFFFFFF for word in incoming[7:10]] == [0x2C, 0x94, 1]
                    if status == 0:
                        assert list(original)[:6] == [initial[r] for r in input_regs]
                        assert list(original)[6:10] == [base+rejoin, *args]
                    else:
                        assert not any(original)
                    if status != 3:
                        rdi = owner_b if site == hooks.INITIAL and status != 0 else shell
                        assert observed[0] == rdi
                        assert observed[7] & 15 == 0
                        if site == hooks.INITIAL:
                            assert rec[0] == owner_b

            root, backing, tls = base+0x9000, base+0xA000, base+0xB028
            write(0x9008, struct.pack("<Q", backing))
            write(0x9012, b"\x2c")
            write(0xA038, struct.pack("<HH", 503, 271))
            for status, expected in ((0, (503, 271, 0x2C)), (0x104390781, (1921, 1081, 0)), (1, None)):
                stub("extent", status)
                call(hooks.EXTENT, {0: root if status == 0 else 0}, trap=expected is None)
                assert list(incoming)[:2] == [base, shell]
                if expected:
                    assert (observed[1], observed[2], observed[0] & 255) == expected
                    assert observed[0] & ~255 == shell & ~255

            context, stock_r12, stock_alias = 0x111222333444555, 0x55AA55AA, 0xABCD9876
            write(0xB000, struct.pack("<Q", context))
            write(shell_rva+0x08, struct.pack("<Q", stock_alias))
            write(shell_rva+0x30, struct.pack("<Q", stock_r12))
            write(shell_rva+0x130, struct.pack("<Q", stock_r12+1))
            for status in (0, 1, 2):
                stub("attach", status)
                call(hooks.ATTACH, {0: tls}, trap=status == 2)
                assert list(incoming)[:3] == [base, shell, context]
                if status < 2:
                    assert observed[5:7] == [context, stock_r12 if status == 0 else 0]
            call(hooks.ATTACH, {0: tls, 14: shell+0x100})
            assert not any(incoming) and observed[5:7] == [context, stock_r12+1]

            for status in (0, 1, 2):
                stub("retire", status)
                _, rejoin = call(hooks.RETIRE, trap=status == 2)
                assert list(incoming)[:2] == [base, shell]
                if status < 2:
                    assert original[0] == shell and original[6] == base+rejoin
                else:
                    assert not any(original)

            for elf in hooks.READS:
                stub("guard", 1)
                call(elf, trap=True)
                assert list(incoming)[:3] == [base, shell, elf]
                stub("guard", 0)
                _, rejoin = call(elf, {7: shell+0x100} if elf == hooks.TEMPORAL else None)
                if elf == hooks.TEMPORAL:
                    assert incoming[1] == original[0] == shell+0x100 and original[6] == base+rejoin
                elif elf == 0x011E986C:
                    assert observed[1] == 0x4F and observed[2] == 0
                else:
                    expected = stock_alias if elf in (0x06453E52, 0x029C3E23) else stock_r12
                    assert observed[3 if elf == 0x0643BB28 else 4] == expected
        finally:
            assert remove(token)
    finally:
        assert free(base, 0, 0x8000)
    print("Windows thunk fixture passed: both producer returns, extent/attach, stock teardown, all seven reader UD2s")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    deps = ROOT / "target/arena-host/release/deps"
    parser.add_argument("--ash", type=Path, default=deps / "libash-1a73d902eb6b27d5.rlib")
    parser.add_argument("--anyhow", type=Path, default=deps / "libanyhow-f75d33db06c286de.rlib")
    parser.add_argument("--vulkan", action="store_true", help="also run the real-device test")
    parser.add_argument("--preflight-only", action="store_true")
    parser.add_argument("--thunks-only", action="store_true")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    if args.preflight_only:
        preflight()
        return
    execute_thunks(*preflight())
    if args.thunks_only:
        return
    arena = _SV_ROOT / "crates/skylinevice-arena-host" / "src"
    parent = (arena / "vkcore/startup_targets.rs").read_text(encoding="utf-8")
    # Omit only the unrelated child declarations at the end of startup_targets.
    # Keep all actual implementation code, including private allocation types.
    body, sep, children = parent.partition('#[path = "frame/startup_regular_targets.rs"]')
    declaration = r'(?:#\[allow\(dead_code\)\][^\n]*\n)?#\[path = "[^"]+"\]\n(?:pub\(crate\) )?mod \w+;\s*'
    if not sep or not re.fullmatch(f'(?:{declaration})+', sep + children):
        raise RuntimeError("startup_targets no longer has a declarations-only suffix")
    path = lambda name: json.dumps((arena / name).as_posix())
    root = f'''#![allow(dead_code)]
mod renderer_memory {{
    use ash::{{Device, Instance, vk}};
    use anyhow::Result;
    pub(crate) fn with_startup_device<T>(
        _: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>,
    ) -> Result<T> {{
        anyhow::bail!("fixture: missing renderer device")
    }}
}}
#[path = {path('ui/startup_font_atlas.rs')}]
mod startup_font_atlas;
mod startup_targets {{
{body}
    #[path = {path('sched/startup_row180_hair_target_bank.rs')}]
    mod hair_target_bank;
}}
'''
    with tempfile.TemporaryDirectory(prefix="row180-hair-bank-") as temp:
        source = Path(temp) / "fixture.rs"
        binary = Path(temp) / "fixture.exe"
        source.write_text(root, encoding="utf-8")
        args_by_crate = {"ash": args.ash.resolve(), "anyhow": args.anyhow.resolve()}
        command = ["rustc", "--edition=2024", "--test", str(source), "-o", str(binary)]
        for crate, rlib in args_by_crate.items():
            command += ["-L", f"dependency={rlib.parent}", "--extern", f"{crate}={rlib}"]
        subprocess.run(command, check=True)
        runner = [str(binary), "--nocapture", "startup_targets::hair_target_bank::"]
        if args.vulkan:
            runner.append("--include-ignored")
        subprocess.run(runner, check=True, timeout=30)


if __name__ == "__main__":
    main()