"""Byte-check and execute emitted G2 thunks without launching the title."""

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
import mmap
import os
from pathlib import Path
import struct
import subprocess
import sys

import installers.sched.attach_ps5_row180_ph_g2 as installer
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _SAVE
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
WK = ROOT / "target/wk-g2b"
PRIOR_SHA256 = "fbcddd161b9f6d0134444bb084d790845bc4bea1cc047b4d154bf883e5649f88"
PE = installer._pe


def checked_detour(read_pe, rva, size):
    stub = read_pe(rva, size)
    site = rva - 0x10000
    assert stub[0] == 0xe9 and stub[5:] == b"\x90" * (size - 5), (hex(site), stub.hex())
    target = rva + 5 + struct.unpack_from("<i", stub, 1)[0]
    entry = bytes(_SAVE) + bytes.fromhex("488d3d")
    body = read_pe(target, len(entry) + 9)
    assert body.startswith(entry) and body[-5:] == b"\xbe" + struct.pack("<I", site), (hex(site), body.hex())
    return target


def stage(elf, current, previous):
    scene, iat = 0x10100000, 0x10110000
    code, patches, checked = bytearray(), {}, []
    read_elf, read_current = readers(elf, current)
    _, read_previous = readers(elf, previous)
    assert hashlib.sha256(previous).hexdigest() == PRIOR_SHA256
    prior_detours = set()
    replaced = {0x0634a261, 0x0634a27b, 0x0634a284, 0x0634a29d, 0x064013d0}
    new_sites = {r[0] for r in installer.INLINE} - {0x06349176}
    new_sites |= {r[0] for r in installer.BILLBOARD_CALLS}
    new_sites |= {0x0699e6db} | {r[0] for r in installer.PRODUCERS if 0x0386a19b < r[0] < 0x0386a690}
    anchors = {r[0] for r in installer.ANCHORS}

    def read(rva, size):
        data = bytes(read_elf(rva, size))
        assert data == read_current(rva, size), f"baseline mismatch at ELF {rva - 0x10000:#x}"
        prior = read_previous(rva, size)
        site = rva - 0x10000
        if site in replaced:
            checked_detour(read_previous, rva, size)
            prior_detours.add(site)
        elif site in new_sites or site in anchors:
            assert data == prior, f"prior is not pristine at new cut or anchor {site:#x}"
        else:
            checked_detour(read_previous, rva, size)
            prior_detours.add(site)
        checked.append((rva, size))
        return data

    def record(rva, original, target, opcode):
        assert rva not in patches and opcode == b"\xe9"
        patches[rva] = target, bytes.fromhex(original)

    installer.install_row180_ph_g2(code, scene, lambda symbol: iat, record, read)
    spans = sorted((rva, rva + len(raw)) for rva, (_, raw) in patches.items())
    assert all(end <= nxt for (_, end), (nxt, _) in zip(spans, spans[1:]))
    for bad, _ in checked:
        writes = []
        def damaged(rva, size):
            good = bytes(read_elf(rva, size))
            return bytes((good[0] ^ 1,)) + good[1:] if rva == bad else good
        try:
            installer.install_row180_ph_g2(bytearray(), scene, lambda symbol: iat,
                                           lambda *entry: writes.append(entry), damaged)
        except ValueError:
            assert not writes
        else:
            raise AssertionError(f"accepted damaged patch/anchor at {bad:#x}")
    (WK / "ranges.tsv").write_text("ELF start\tELF end exclusive\tPE RVA start\tPE RVA end exclusive\tstock\n" + "".join(
        f"{rva-0x10000:08x}\t{rva-0x10000+len(raw):08x}\t{rva:08x}\t{rva+len(raw):08x}\t{raw.hex()}\n"
        for rva, (_, raw) in sorted(patches.items())))
    (WK / "scene.bin").write_bytes(code)
    assert len(prior_detours) == 91
    print(f"{len(checked)} original ELF/baseline windows match; prior PE has {len(prior_detours)} exact-site G2 entries, all new cuts/anchors pristine; {len(patches)} disjoint patch ranges; all single-window corruptions refused")
    return scene, iat, code, patches


def execute(scene, iat, code, patches):
    k = C.WinDLL("kernel32", use_last_error=True)
    alloc, free = k.VirtualAlloc, k.VirtualFree
    alloc.argtypes, alloc.restype = (C.c_void_p, C.c_size_t, C.c_uint, C.c_uint), C.c_void_p
    free.argtypes, free.restype = (C.c_void_p, C.c_size_t, C.c_uint), C.c_int
    base = alloc(None, 0x10200000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())
    def put(rva, data):
        blob = bytes.fromhex(data) if isinstance(data, str) else bytes(data)
        for page in range(rva & -0x1000, (rva + len(blob) + 0xfff) & -0x1000, 0x1000):
            if not alloc(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, blob, len(blob))
    data, bridge, entry = 0x10130000, 0x10120000, 0x10121000
    args, stack = (0x11, 0x22, 0x33, 0x44, 0x55, 0x66), (0x77, 0x88, 0x99)
    trap_epilogue = entry + 0x300
    expected_trap = 0
    epilogue = "4c8b7c24204883c4285f5e5b5dc3"
    hits = []
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @handler_type
    def handler(pointers):
        record, context = pointers[:2]
        rip = C.c_uint64.from_address(context + 0xf8)
        if C.c_uint32.from_address(record).value != 0xc000001d or rip.value != expected_trap:
            return 0
        hits.append(rip.value)
        rip.value = base + trap_epilogue
        return -1

    add, remove = k.AddVectoredExceptionHandler, k.RemoveVectoredExceptionHandler
    add.argtypes, add.restype = (C.c_ulong, handler_type), C.c_void_p
    remove.argtypes, remove.restype = (C.c_void_p,), C.c_ulong
    token = add(1, handler)
    assert token
    def u64(n):
        return struct.pack("<Q", n)
    try:
        put(scene, code)
        put(trap_epilogue, "b8adde0000" + epilogue)
        put(iat, u64(base + bridge))
        guarded_calls = {site for site, _, _ in installer.BILLBOARD_CALLS}
        for site in (0x02c22a0a, 0x02c21182, 0x0386a19b, *sorted(guarded_calls)):
            target, original = patches[PE(site)]
            stock = PE(site) + 5 + struct.unpack_from("<i", original, 1)[0]
            put(PE(site), b"\xe9" + struct.pack("<i", target - PE(site) - 5))
            # Original return goes through a real store or stack cleanup;
            # synthetic epilogue directly captures RAX without calling title.
            put(PE(site + 5), epilogue)
            t = _Thunk(stock)
            t.rel("4c8d15", data + 0x100)
            t.raw("49893a498972084989521049894a184d8942204d894a28")
            t.raw("488b042449894230488b44240849894238488b44241049894240488b44241849894248")
            t.raw("b844332211c3")
            put(stock, t.code)
            t = _Thunk(bridge)
            t.rel("4c8d15", data)
            t.raw("49893a498972084989521049894a184d894220")
            offsets = (32, 40, 48, 56, 24, 16, 0xd0, 0xd8, 0xe0)
            for i, off in enumerate(offsets):
                t.raw("488b81" + struct.pack("<I", off).hex())
                t.raw("498942" + bytes([0x28 + i * 8]).hex())
            t.raw("4d894a70" "48c7414078563412")
            t.rel("8b05", data + 0x200)
            t.raw("c3")
            put(bridge, t.code)
            t = _Thunk(entry)
            t.raw("555356574883ec28" "488d6c2418" "4c897c2420" "49bf")
            t.code.extend(u64(0xf15)), 
            for opcode, value in zip(("48bf", "48be", "48ba", "48b9", "49b8", "49b9", "48bb"), (*args, 0xabc), strict=True):
                t.raw(opcode)
                t.code.extend(u64(value))
            for off, value in enumerate(stack):
                t.raw("48b8")
                t.code.extend(u64(value))
                t.raw("48894424" + bytes([off * 8]).hex())
            t.rel("e9", PE(site))
            put(entry, t.code)
            fn = C.CFUNCTYPE(C.c_uint64)(base + entry)
            end = min((n for n, _ in patches.values() if n > target), default=scene + len(code))
            assert code[end - scene - 2:end - scene] == b"\x0f\x0b"
            expected_trap = base + end - 2
            native = 0x12345678 if site == 0x0386a19b else int(site == 0x02c21182)
            for status, value in ((0, 0x11223344), (1, native), (2, 0), (3, 0xdead)):
                if site in guarded_calls and status != 0:
                    value = 0xdead
                put(data + 0x200, struct.pack("<I", status))
                assert fn() == value
                cap = struct.unpack("<14Q", C.string_at(base + data, 14 * 8))
                assert cap[:2] == (base, site) and cap[4:] == (0xabc, *args, *stack), cap
                assert cap[2] - cap[3] == 0xd0 + 0x18
                assert C.c_uint64.from_address(base + data + 0x70).value == 0xf15
                if status == 0:
                    assert struct.unpack("<10Q", C.string_at(base + data + 0x100, 80)) == (*args, base + PE(site + 5), *stack)
            assert hits[-1] == expected_trap

        # Execute both branch-local bank cuts, including original instruction
        # side effects on the stock arm (not just the eventual return value).
        shell = data + 0x300
        exit_inline = "4489e8" "4883c428415d415c5f5e5b5dc3"
        for site, write_off, native_rejoin in ((0x025d33de, 0x54, 0x025d3490),
                                                (0x025d34e9, 0x58, 0x025d356b)):
            target, original = patches[PE(site)]
            put(PE(site), b"\xe9" + struct.pack("<i", target - PE(site) - 5))
            put(PE(site + len(original)), exit_inline)
            put(PE(native_rejoin), exit_inline)
            t = _Thunk(entry)
            t.raw("55535657415441554883ec28" "488d6c2418" "41bc34120000" "41bd5a000000")
            t.rel("488d1d", shell)
            t.rel("e9", PE(site))
            put(entry, t.code)
            load = C.c_uint32.from_address(base + shell + write_off)
            load.value = 0xfeed
            put(data + 0x200, struct.pack("<I", 1))
            assert fn() == 0x5a and load.value == 0xfeed
            put(data + 0x200, struct.pack("<I", 0))
            assert fn() == (0xda if write_off == 0x54 else 0x5a)
            assert load.value == (0x1234 if write_off == 0x54 else 0)
    finally:
        assert remove(token)
        assert free(base, 0, 0x8000)
    assert len(hits) == 3 + 3 * len(guarded_calls)
    print("Windows emitted x64: image/frame/spill/RBX/R15; stock/AL/RAX/null/UD2 paths; both TLS bank cuts replay original writes or rejoin natively")


def vulkan():
    src = ROOT / "crates/skylinevice-arena-host/src"
    deps = ROOT / "target/arena-host/release/deps"
    unit = WK / "fixture.rs"
    # Use the real shared image allocator and transient registry, without the
    # unrelated frame/swapchain setup required to run the retail title.
    attach = (src / "vkcore/startup_targets.rs").read_text(encoding="utf-8")
    start = attach.index("#[derive(Clone, Copy, Debug, PartialEq)]\npub(crate) enum StartupClear")
    end = attach.index("#[derive(Clone, Copy)]\nstruct AttachmentSpec")
    clear_source = attach[start:end]
    transient = (src / "post/startup_transient_transition.rs").read_text(encoding="utf-8")
    registry = transient[transient.index("const MODE:"):transient.index("impl TransientTexture {")] + transient[
        transient.index("static TEXTURES:"):transient.index("const HALF_PAIR_FIRST_ROOT:")
    ]
    unit.write_text(f'''#![allow(dead_code, unused_imports)]
mod startup_targets {{
    use ash::vk;
    {clear_source}
}}
#[path = "{(src / '../../sv-vkcore/src/startup_default_textures.rs').as_posix()}"] mod startup_default_textures;
#[path = "{(src / 'ui/startup_font_atlas.rs').as_posix()}"] mod startup_font_atlas;
#[path = "{(src / 'sched/startup_row180_ph_g2.rs').as_posix()}"] mod startup_row180_ph_g2;
mod startup_output {{
    pub(crate) mod startup_transient_transition {{
        use anyhow::{{Context, Result, ensure}};
        use ash::vk;
        use std::collections::BTreeMap;
        use std::sync::{{Arc, Mutex}};
        {registry}
    }}
    pub(crate) fn effect_bridge_result<T>(_: &str, f: impl FnOnce() -> anyhow::Result<T> + std::panic::UnwindSafe) -> Option<T> {{
        std::panic::catch_unwind(f).ok()?.ok()
    }}
}}
mod renderer_memory {{
    use ash::{{Instance, Device, vk}};
    use super::startup_row180_ph_g2::G2Owners;
    pub(crate) fn with_startup_row180_ph_g2<T>(_: impl FnOnce(&Instance, vk::PhysicalDevice, &Device, u32, &mut G2Owners) -> anyhow::Result<T>) -> anyhow::Result<Option<T>> {{
        Ok(None)
    }}
}}
''')
    exe = WK / "g2-vulkan.exe"
    subprocess.run(["rustc", "--edition=2024", "--test", str(unit), "-L", f"dependency={deps}",
                    "--extern", f"ash={deps / 'libash-1a73d902eb6b27d5.rlib'}",
                    "--extern", f"anyhow={deps / 'libanyhow-f75d33db06c286de.rlib'}", "-o", str(exe)], check=True)
    subprocess.run([str(exe), "--nocapture", "startup_row180_ph_g2::tests"], check=True, timeout=60,
                   env={**os.environ, "VK_LOADER_LAYERS_DISABLE": "~implicit~"})


def full_preflight(elf, patches):
    source = ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"
    out = WK / "retail.exe"
    out.unlink(missing_ok=True)
    subprocess.run([sys.executable, str(source), str(ROOT / "target/ps5-boot-current/retail.exe"), str(out)],
                   check=True, timeout=180, cwd=ROOT)
    with out.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    with out.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
        _, read_pe = readers(elf, pe)
        targets = {checked_detour(read_pe, rva, len(raw)) for rva, (_, raw) in patches.items()}
        assert len(targets) == len(patches), "integrated stage aliased G2 detours"
    print(f"combined installer preflight {out}: {len(targets)} intact G2 detours, sha256 {digest}")

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--vulkan", action="store_true")
    p.add_argument("--full-preflight", action="store_true")
    args = p.parse_args()
    WK.mkdir(parents=True, exist_ok=True)
    paths = ("_decomp/ps5-retail/eboot.elf", "target/ps5-boot-current/retail.exe",
             "target/wk-g2i/retail.exe")
    files = [(ROOT / path).open("rb") for path in paths]
    try:
        maps = [mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) for f in files]
        try:
            staged = stage(*maps)
            execute(*staged)
            if args.full_preflight:
                full_preflight(maps[0], staged[-1])
        finally:
            for m in maps:
                m.close()
    finally:
        for f in files:
            f.close()
    if args.vulkan:
        vulkan()


if __name__ == "__main__":
    main()
