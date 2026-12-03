"""Hair B2 offline preflight and real Vulkan bridge fixture; never runs retail."""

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

import installers.sched.attach_ps5_row180_hair_key_banks as hooks

ROOT = _SV_ROOT
OUT = ROOT / "target/wk-hairB2"
DEPS = ROOT / "target/arena-host/release/deps"
RUST = r'''
use anyhow::{Context, Result};
use ash::{Entry, Device, Instance, vk};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
static FAIL: AtomicBool = AtomicBool::new(false);
static VK: OnceLock<(Entry, Instance, vk::PhysicalDevice, Device)> = OnceLock::new();
mod renderer_memory {
    use super::*;
    pub(crate) fn with_startup_device<T>(f: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>) -> Result<T> {
        anyhow::ensure!(!FAIL.load(Ordering::Relaxed), "injected renderer failure");
        let (_, i, p, d) = VK.get().context("missing device")?;
        f(i, *p, d)
    }
}
#[path = "{module}"]
mod key;
use key::*;

fn initialize() -> Result<()> {
    unsafe {
        let e = Entry::load()?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let i = e.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?;
        let mut available = i.enumerate_physical_devices()?;
        available.sort_by_key(|&p| i.get_physical_device_properties(p).device_type != vk::PhysicalDeviceType::DISCRETE_GPU);
        let (p, q) = available.into_iter().find_map(|p| {
            i.get_physical_device_queue_family_properties(p).iter().position(|q| q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)).map(|q| (p, q as u32))
        }).context("no Vulkan graphics queue")?;
        let name = std::ffi::CStr::from_ptr(i.get_physical_device_properties(p).device_name.as_ptr()).to_string_lossy().into_owned();
        let q = [vk::DeviceQueueCreateInfo::default().queue_family_index(q).queue_priorities(&[1.0])];
        let d = i.create_device(p, &vk::DeviceCreateInfo::default().queue_create_infos(&q), None)?;
        assert!(VK.set((e,i,p,d)).is_ok());
        println!("Vulkan device: {name}");
    }
    Ok(())
}

unsafe fn put<T>(addr: usize, offset: usize, data: T) { unsafe { ((addr + offset) as *mut T).write_unaligned(data); } }
unsafe fn get<T>(addr: usize, offset: usize) -> T { unsafe { ((addr + offset) as *const T).read_unaligned() } }

fn main() -> Result<()> {
    let mut guest = vec![0u8; 0x10140];
    let first = guest.as_mut_ptr() as usize + 0x10000;
    let image = first - 0x0e686418;
    let recipes = [(150u16, 0x1d, 0x08b89618, 0x0626e8ac, 0x06f6a05d, 0x064debd8),
                   (128, 0x1c, 0x08b8962e, 0x0626e7e1, 0x06f6a04e, 0x064dec38),
                   (320, 0x29, 0x08b89644, 0x0626e977, 0x06f6a06c, 0x064dec98)];
    initialize()?;
    unsafe {
        for (i, (height, format, caller, map, copy, release)) in recipes.into_iter().enumerate() {
            let owner = first + i * 0x68;
            let [lo, hi] = height.to_le_bytes();
            let desc = [64u8, 0, lo, hi, 1, 0, 1, format, 0, 0, 1, 0, 0, 0];
            let caller = image + 0x10000 + caller;
            let desc = desc.as_ptr() as usize;
            put(owner - 0x10000, 0, 0xDEADC0DEusize);
            put(owner, 0x10, 0x0123456789usize);
            put(owner, 0x60, 0x100u32);
            assert_eq!(skylinevice_hair_key_create(image, 0x08b893fd, owner, caller+1, 0, 0), 1);
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x19), 3);
            assert_eq!(skylinevice_hair_key_guard(image, copy, owner), 0);
            if i == 0 {
                // Prior stock state: both calls replay, even when the first stock return was NULL.
                put(owner, 0, 0x1111usize);
                assert_eq!(skylinevice_hair_key_create(image, 0x08b893fd, owner, caller, desc, 0x1111), 1);
                put(owner, 0, 0usize);
                assert_eq!(skylinevice_hair_key_create(image, 0x08b89432, owner, caller, desc, 0), 1);
                FAIL.store(true, Ordering::Relaxed);
                assert_eq!(skylinevice_hair_key_create(image, 0x08b893fd, owner, caller, desc, 0), 0);
                assert_eq!(skylinevice_hair_key_create(image, 0x08b89432, owner, caller, desc, 0), 0);
                assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 0);
                FAIL.store(false, Ordering::Relaxed);
            }
            let dst = skylinevice_hair_key_create(image, 0x08b893fd, owner, caller, desc, 0);
            assert!(dst > 2);
            put(owner, 0, dst);
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 2);
            let src = skylinevice_hair_key_create(image, 0x08b89432, owner, caller, desc, 0);
            assert!(src > 2 && dst != src);
            put(owner, 8, src);
            let view = get::<usize>(dst, 0x28);
            assert_eq!(get::<usize>(view, 8), dst);
            assert_eq!(get::<usize>(src, 0x28), 0);
            assert_eq!(get::<u16>(src, 0x10) & 0x1f80, 0x0980);
            assert_eq!(get::<u8>(dst, 0x3f), format);
            assert_eq!(skylinevice_hair_key_guard(image, copy, owner), 2);
            assert_eq!(skylinevice_hair_key_guard(image, release, dst), 2);
            put(owner, 0x48, src);
            put(owner, 0x54, 2u8);
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 1);
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 2);
            let mapped = get::<usize>(owner, 0x18);
            let pitch = get::<u32>(owner, 0x20);
            let size = (usize::from(height)-1) * pitch as usize;
            assert_eq!(mapped, get::<usize>(src, 0x18));
            assert!(pitch >= 256 && pitch % 4 == 0);
            assert_eq!(get::<u32>(owner, 0x24), u32::from(height)*pitch);
            assert_eq!(get::<u32>(owner, 0x30), u32::from(height)*pitch);
            put(mapped, size + 252, 0xCAFEDEADu32);
            assert_eq!(skylinevice_hair_key_create(image, 0x08b893fd, owner, caller, desc, dst), 2);
            assert_eq!(skylinevice_hair_key_close(image, 0x06288274), 1);
            assert_eq!(get::<usize>(owner, 0x18), 0);
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 1);
            assert_eq!(get::<usize>(owner, 0x18), mapped);
            assert_eq!(get::<u32>(mapped, size + 252), 0xCAFEDEAD);
            assert_eq!(get::<u32>(mapped, 0), 0);
            assert_eq!(skylinevice_hair_key_close(image, 0x06288274), 1);
            let new_dst = skylinevice_hair_key_create(image, 0x08b893fd, owner, caller, desc, dst);
            assert!(new_dst > 2 && new_dst != dst);
            put(owner, 0, new_dst);
            let new_src = skylinevice_hair_key_create(image, 0x08b89432, owner, caller, desc, src);
            assert!(new_src > 2 && new_src != src);
            put(owner, 8, new_src);
            assert_eq!(get::<usize>(view, 8), dst);
            assert_eq!(get::<u32>(mapped, size + 252), 0xCAFEDEAD);
            assert_eq!(get::<u32>(owner, 0x60), 0x100);
            assert_eq!(get::<usize>(owner, 0x10), 0x0123456789);
            assert_eq!(get::<usize>(owner - 0x10000, 0), 0xDEADC0DE);
            println!("{height}-row bank: pitch={pitch}, map/close/reopen/recreation passed");
        }
    }
    Ok(())
}
'''


def pe_read(path):
    with path.open("rb") as fd, mmap.mmap(fd.fileno(), 0, access=mmap.ACCESS_READ) as pe:
        nt, = struct.unpack_from("<I", pe, 0x3C)
        assert pe[nt:nt+4] == b"PE\0\0"
        n, = struct.unpack_from("<H", pe, nt + 6)
        opt, = struct.unpack_from("<H", pe, nt + 20)
        secs = [struct.unpack_from("<4I", pe, nt+24+opt+40*i+8) for i in range(n)]

        def read(rva, size):
            for _, start, raw_size, file_offset in secs:
                if start <= rva and rva + size <= start + raw_size:
                    offset = file_offset + rva - start
                    return pe[offset:offset+size]
            raise AssertionError(f"not backed by PE file: {rva:#x}")

        return generate(read)


def generate(read, corrupt=None):
    code = bytearray()
    patch = []
    iats = {name: 0xE08 + i*8 for i, name in enumerate(hooks.EXPORTS)}
    def read_stock(rva, size):
        data = read(rva, size)
        return b"\xcc" + data[1:] if rva == corrupt else data
    hooks.install_row180_hair_key_banks(code, 0x2000, iats.__getitem__,
                                      lambda *args: patch.append(args), read_stock)
    assert len(patch) == len(hooks.SPECS)
    for (rva, old, target, opcode), (next_rva, _, _, _) in zip(sorted(patch), sorted(patch)[1:]):
        assert rva + len(bytes.fromhex(old)) <= next_rva
        assert opcode == b"\xe9" and 0x2000 <= target < 0x2000 + len(code)
    return code, patch, iats


def elf_read(path):
    with path.open("rb") as fd, mmap.mmap(fd.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        assert elf[:6] == b"\x7fELF\x02\x01"
        assert hashlib.sha256(elf).hexdigest() == "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
        phoff, = struct.unpack_from("<Q", elf, 0x20)
        size, count = struct.unpack_from("<HH", elf, 0x36)
        loads = [struct.unpack_from("<II6Q", elf, phoff + size*i) for i in range(count)]

        def read(rva, length):
            va = rva - hooks._pe(0)
            for kind, flags, offset, start, _, filesz, _, _ in loads:
                if kind == 1 and flags & 1 and start <= va and va + length <= start + filesz:
                    p = offset + va - start
                    return elf[p:p+length]
            raise AssertionError(f"not backed by an executable ELF segment: {va:#x}")

        return generate(read)


def preflight(paths):
    stock = {hooks._pe(a): bytes.fromhex(b) for a,b,*_ in (*hooks.SPECS, *hooks.WITNESSES)}
    for rva in stock:
        try:
            generate(lambda at, n: stock[at][:n], corrupt=rva)
        except ValueError as exc:
            assert f"{rva:#x}" in str(exc)
        else:
            raise AssertionError(f"failed to detect corrupted witness {rva:#x}")
    elf = ROOT / "_decomp/ps5-retail/eboot.elf"
    baseline = elf_read(elf)
    lines = []
    for path in [elf, *paths]:
        if path != elf:
            assert pe_read(path) == baseline
        code, windows, _ = baseline
        line = f"{path}: {len(windows)} patch sites + {len(hooks.WITNESSES)} stock witnesses; thunk SHA256 {hashlib.sha256(code).hexdigest()}"
        print(line)
        lines.append(line)
    for addr, original, target, _ in baseline[1]:
        lines.append(f"PE {addr:08X}: {original} -> thunk fixture RVA {target:08X}")
    (OUT / "preflight.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (OUT / "hair-key-bank-thunks.bin").write_bytes(baseline[0])
    return baseline


def execute_thunks(code, patches, iats):
    """Use sparse Windows pages; SysV stub asserts live-ins after real thunk entry."""
    k32 = C.WinDLL("kernel32", use_last_error=True)
    alloc = k32.VirtualAlloc
    alloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    alloc.restype = C.c_void_p
    free = k32.VirtualFree
    free.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    base = alloc(None, 0x0E700000, 0x2000, 0x01)
    assert base
    pages = set()
    def write(rva, data):
        for p in range(rva & -0x1000, (rva+len(data)+0xFFF) & -0x1000, 0x1000):
            if p not in pages:
                assert alloc(base + p, 0x1000, 0x1000, 0x40) == base + p
                pages.add(p)
        C.memmove(base + rva, bytes(data), len(data))
    def rel(op, site, target):
        return bytes.fromhex(op) + struct.pack("<i", target - site - len(bytes.fromhex(op)) - 4)
    def imm(op, val):
        return bytes.fromhex(op) + struct.pack("<Q", val)
    try:
        write(0x2000, code)
        site, old, thunk, _ = patches[0]
        write(site, rel("e9", site, thunk))
        for rva in iats.values():
            write(rva, struct.pack("<Q", base+0x5000))
        # Win64 wrapper: save RBX/RDI/RSI, synthesize RBP+8, plant distinct
        # SysV descriptors and stack arguments, and enter the actual patch.
        frame = C.create_string_buffer(16)
        struct.pack_into("<Q", frame, 8, 0x1223344556677889)
        wrapper = bytes.fromhex("535756554889e5") + imm("48b8", C.addressof(frame))
        # Temporarily install the synthetic RBP frame; first continuation
        # restores the real RBP with pop instead of leave.
        published = C.c_uint64()
        write(site+5, bytes.fromhex("4883c4104889035d5e5f5bc3"))
        wrapper += bytes.fromhex("4889c5") + imm("48bb", C.addressof(published)) + imm("48be", 0xABC1234567)
        wrapper += imm("48b8", 0xFEDCBA9876) + bytes.fromhex("50") + imm("48b8", 0x22446688) + bytes.fromhex("50")
        wrapper += rel("e9", 0x1000+len(wrapper), site)
        write(0x1000, wrapper)
        fn = C.WINFUNCTYPE(C.c_uint64)(base+0x1000)
        out = (C.c_uint64 * 8)()
        stub = imm("49ba", C.addressof(out)) + bytes.fromhex("49893a498972084989521049894a184d8942204d894a28")
        write(0x5000, stub + imm("48b8", 0xA1000) + b"\xc3")
        assert fn() == published.value == 0xA1000
        assert list(out)[:6] == [base, hooks.CREATE[0], C.addressof(published), 0x1223344556677889, 0xABC1234567, 0xFEDCBA9876]
        # Factory failure feeds zero into the same stock continuation.
        write(0x5000, bytes.fromhex("31c0c3"))
        assert fn() == published.value == 0
        # Unrelated ancestry must enter the stock helper with exact return
        # word and both original stack args, not a trampoline return.
        write(0x5000, bytes.fromhex("b801000000c3"))
        probe = imm("49ba", C.addressof(out)) + bytes.fromhex(
            "488b0424498902488b44240849894208488b4424104989421049897218")
        write(hooks._pe(0x01BCBCD0), probe + imm("48b8", 0xB2000) + b"\xc3")
        assert fn() == 0xB2000
        assert list(out)[:4] == [base+site+5, 0x22446688, 0xFEDCBA9876, 0xABC1234567]
        # Mapper true/false changes AL only, and the stock replay preserves RDI.
        msite, _, mt, _ = patches[2]
        write(msite, rel("e9", msite, mt) + bytes.fromhex("5fc3"))
        mw = b"\x57" + imm("48bf", 0xAABBCCDD) + imm("48b8", 0x9966)
        write(0x1000, mw + rel("e9", 0x1000+len(mw), msite))
        for result in (0, 1, 3):
            write(0x5000, stub + imm("48b8", result) + b"\xc3")
            write(hooks._pe(0x0133D230), bytes.fromhex("4889f8c3"))
            assert fn() == (0xAABBCCDD if result == 3 else 0x9900+result)
            assert list(out)[:3] == [base, hooks.MAP[0], 0xAABBCCDD]
        # Stock close replays all three RIP stores; native route skips them.
        csite, close_bytes, ct, _ = patches[-1]
        write(csite, rel("e9", csite, ct) + b"\x90"*(len(bytes.fromhex(close_bytes))-5) + b"\xc3")
        write(0x1000, bytes.fromhex("31c0") + rel("e9", 0x1002, csite))
        maps = [hooks._pe(owner+0x18) for owner in (0x0E676418, 0x0E676480, 0x0E6764E8)]
        for addr in maps:
            write(addr, b"\xab"*8)
        write(0x5000, bytes.fromhex("b801000000c3"))
        fn()
        assert all(C.c_uint64.from_address(base+addr).value == 0xabababababababab for addr in maps)
        write(0x5000, bytes.fromhex("31c0c3"))
        fn()
        assert all(C.c_uint64.from_address(base+addr).value == 0 for addr in maps)
        # Exercise the actual UD2 with a scoped handler. The guard has no
        # guest unwind metadata, so resume only the exact expected address.
        copy, _, cp, _ = patches[5]
        write(copy, rel("e9", copy, cp) + b"\xc3")
        write(0x1000, rel("e9", 0x1000, copy))
        next_thunk = patches[6][2]
        assert code[next_thunk-0x2000-2:next_thunk-0x2000] == b"\x0f\x0b"
        trap = base + next_thunk - 2
        seen = []

        class ExceptionPointers(C.Structure):
            _fields_ = [("record", C.c_void_p), ("context", C.c_void_p)]

        handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(ExceptionPointers))
        @handler_type
        def handler(exc):
            e = exc.contents
            code = C.c_uint32.from_address(e.record).value
            address = C.c_uint64.from_address(e.record + 16).value
            if code != 0xc000001d or address != trap:
                return 0
            seen.append(address)
            C.c_uint64.from_address(e.context + 248).value = base + copy + 5
            return -1

        add = k32.AddVectoredExceptionHandler
        add.argtypes = [C.c_ulong, handler_type]
        add.restype = C.c_void_p
        remove = k32.RemoveVectoredExceptionHandler
        remove.argtypes = [C.c_void_p]
        handle = add(1, handler)
        assert handle
        try:
            write(0x5000, bytes.fromhex("b802000000c3"))
            fn()
            assert seen == [trap]
        finally:
            assert remove(handle)
        write(0x5000, bytes.fromhex("31c0c3"))
        write(hooks._pe(0x0026A660), imm("48b8", 0xD3000) + b"\xc3")
        assert fn() == 0xD3000
    finally:
        assert free(base, 0, 0x8000)
    print("Windows thunk fixture passed: create/NULL/stock, map true/false/stock, close native/stock, copy UD2/stock")


def rust_fixture():
    src = OUT / "hair_key_fixture.rs"
    module = ROOT / "crates/skylinevice-arena-host/src/sched/startup_row180_hair_key_banks.rs"
    src.write_text(RUST.replace("{module}", module.as_posix()), encoding="utf-8")
    exe = OUT / "hair_key_fixture.exe"
    subprocess.run(["rustc", "--edition=2024", "-L", f"dependency={DEPS}",
                    "--extern", f"ash={DEPS / 'libash-1a73d902eb6b27d5.rlib'}",
                    "--extern", f"anyhow={DEPS / 'libanyhow-f75d33db06c286de.rlib'}",
                    str(src), "-o", str(exe)], check=True, timeout=90)
    env = dict(os.environ, VK_LOADER_LAYERS_DISABLE="~implicit~")
    subprocess.run([str(exe)], env=env, check=True, timeout=45)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preflight-only", action="store_true")
    parser.add_argument("--pe", type=Path, action="append")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    images = args.pe or [ROOT / f"target/{stage}/retail.exe" for stage in (
        "ps5-boot-current", "ps5-boot-native-menu-regular-ui-post-depth")]
    result = preflight(images)
    if not args.preflight_only:
        execute_thunks(*result)
        rust_fixture()


if __name__ == "__main__":
    main()
