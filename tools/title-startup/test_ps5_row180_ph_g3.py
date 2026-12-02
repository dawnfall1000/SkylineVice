"""G3 ELF+two-PE preflight, executable thunk witness, and real-device fixture."""

import argparse
import ctypes as C
import hashlib
import json
from pathlib import Path
import struct
import subprocess

import attach_ps5_row180_ph_g3 as g3

ROOT = Path(__file__).resolve().parents[2]
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BASELINE = ROOT / "target/ps5-boot-current/retail.exe"
PREVIOUS = ROOT / "target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe"
OUT = ROOT / "target/wk-ph-g3"
DEPS = ROOT / "target/arena-host/release/deps"


def pe_reader(data):
    pe, = struct.unpack_from("<I", data, 0x3c)
    count, = struct.unpack_from("<H", data, pe + 6)
    optional, = struct.unpack_from("<H", data, pe + 20)
    start = pe + 24 + optional
    sections = [struct.unpack_from("<IIII", data, start + i * 40 + 8) for i in range(count)]

    def read(rva, size):
        for _, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + raw_size:
                where = raw + rva - va
                return data[where:where + size]
        raise ValueError(f"not file-backed: RVA {rva:08x}")
    return read


def emit():
    checks = {g3._pe(va): bytes.fromhex(s) for va, s in g3.WINDOWS.items()}
    iats = {name: 0x0F100000 + 8 * i for i, name in enumerate(g3.EXPORTS)}
    patches = []
    shim_rva = 0x0F110000
    code = bytearray()
    g3.install_row180_ph_g3(code, shim_rva, iats.__getitem__, lambda *r: patches.append(r),
                            lambda rva, size: checks[rva][:size])
    spans = sorted((site, site + len(bytes.fromhex(orig))) for site, orig, _, _ in patches)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:]))
    for corrupt in checks:
        out = bytearray()
        try:
            g3.install_row180_ph_g3(out, shim_rva, iats.__getitem__, lambda *_: None,
                                    lambda rva, size: bytes(size) if corrupt == rva else checks[rva])
        except ValueError:
            assert not out
        else:
            raise AssertionError(f"corruption admitted: {corrupt:#x}")
    return code, shim_rva, patches, iats


def preflight(stage):
    elf = ELF.read_bytes()
    assert hashlib.sha256(elf).hexdigest() == "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
    for va, original in g3.WINDOWS.items():
        expected = bytes.fromhex(original)
        assert elf[va + 0x4000:va + 0x4000 + len(expected)] == expected, hex(va)
    del elf
    for path in (BASELINE, PREVIOUS):
        read = pe_reader(path.read_bytes())
        for va, original in g3.WINDOWS.items():
            expected = bytes.fromhex(original)
            assert read(g3._pe(va), len(expected)) == expected, (path, hex(va))
        del read
    _, _, patches, _ = emit()
    print(f"{len(g3.WINDOWS)} byte windows match original ELF and both PEs; {len(patches)} distinct patch ranges", flush=True)
    if not stage:
        return
    import attach_ps5_arena as arena
    original_install = arena.install_indirect_lighting
    actual = []

    def wrapped(code, rva, imports, retarget, read):
        original_install(code, rva, imports, retarget, read)

        def tracked(*args):
            actual.append(args)
            retarget(*args)
        g3.install_row180_ph_g3(code, rva, imports, tracked, read)

    original_exports = arena.INDIRECT_LIGHTING
    arena.INDIRECT_LIGHTING += g3.EXPORTS
    arena.install_indirect_lighting = wrapped
    try:
        image = arena.attach(bytearray(BASELINE.read_bytes()))
    finally:
        arena.INDIRECT_LIGHTING = original_exports
        arena.install_indirect_lighting = original_install
    assert len(actual) == len(patches)
    read = pe_reader(image)
    for site, original, dest, opcode in actual:
        n = len(bytes.fromhex(original))
        assert read(site, n) == (opcode + struct.pack("<i", dest - site - 5)).ljust(n, b"\x90")
        assert read(dest, 1) != bytes(1)
    for name in g3.EXPORTS:
        assert name + b"\0" in image
    path = OUT / "retail-g3-preflight.exe"
    path.write_bytes(image)
    (OUT / "patches.json").write_text(json.dumps([
        dict(elf_first=site-0x10000, elf_end=site-0x10000+len(bytes.fromhex(s)), original=s, thunk=dest)
        for site, s, dest, _ in actual], indent=2), encoding="utf-8")
    print(f"staged and verified {path}", flush=True)


def machine_test():
    code, rva, patches, iats = emit()
    k32 = C.WinDLL("kernel32", use_last_error=True)
    va = k32.VirtualAlloc
    va.argtypes, va.restype = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong], C.c_void_p
    free = k32.VirtualFree
    free.argtypes, free.restype = [C.c_void_p, C.c_size_t, C.c_ulong], C.c_int
    image = va(None, 0x0F200000, 0x2000, 4)
    assert image
    def put(off, payload):
        aligned = off & ~0xFFF
        assert va(image + aligned, off - aligned + len(payload), 0x1000, 0x40)
        C.memmove(image + off, payload, len(payload))

    def branch(at, target, opcode=b"\xe9"):
        return opcode + struct.pack("<i", target - at - 5)

    try:
        put(rva, bytes(code))
        for site, _, t, _ in patches:
            put(site, branch(site, t))
        site, stock, caller = map(g3._pe, (0x02992E58, 0x014C9990, 0x064D68C7))
        # Synthetic Windows caller → SysV title frame with distinct saved RBX/R14
        # and a stock-shaped stack. Preserve the Win64 RBP/RBX/R14 nonvolatiles.
        test = 0x0F180000
        addr = lambda r: struct.pack("<Q", image + r)
        frame = bytes.fromhex("535641564883ec08") + b"\x48\xb8" + addr(caller)
        frame += bytes.fromhex("50554889e548bb887766554433221149be1122334455667788")
        frame += bytes.fromhex("6a006a006a006a2d")
        frame += branch(test + len(frame), site)
        put(test, frame)
        unwind = bytes.fromhex("5d4883c410415e5e5bc3")
        put(site + 5, bytes.fromhex("4883c42085c07505b803000000") + unwind)
        put(g3._pe(0x02992E81), bytes.fromhex("85c074020f0bb801000000") + unwind)
        # Stock factory verifies return PC, all three argument slots and original
        # RBX/R14; returns 42 on match, or 255 on mismatch.
        calc = b"\x48\xb8" + addr(site + 5)
        checks = ["48390424", "48837c24082d", "48837c241000", "48837c241800"]
        checks += ["48b888776655443322114839d8", "48b811223344556677884c39f0"]
        for n, check in enumerate(checks):
            calc += bytes.fromhex(check) + b"\x74\x06\xb8" + struct.pack("<I", 250+n) + b"\xc3"
        put(stock, calc + bytes.fromhex("b82a000000c3"))
        bridge = test + 0x100
        put(iats[g3.EXPORTS[0]], addr(bridge))
        # Assert argument order before leaving the emitting thunk. Pass through
        # all supported statuses, with an independent sentinel for ABI errors.
        abi = ["81fe582e9902", "48b811223344556677884839c1", "48b888776655443322114939c0", "4c39cd", "4883bad00000002d"]
        for status, expected in ((0, 42), (1, 1), (3, 3)):
            stub = b""
            for n, check in enumerate(abi):
                stub += bytes.fromhex(check) + b"\x75" + bytes([6 + sum(len(bytes.fromhex(x)) + 2 for x in abi[n+1:])])
            put(bridge, stub + b"\xb8" + struct.pack("<I", status) + b"\xc3\x0f\x0b")
            observed = C.WINFUNCTYPE(C.c_uint)(image + test)()
            assert observed == expected, (status, observed, expected)
    finally:
        assert free(image, 0, 0x8000)
    print("actual x64: C10 stock call/stack, native rejoin and original null continuation passed", flush=True)


def vulkan_test():
    arena = Path(__file__).resolve().parent / "arena-host/src"
    source = OUT / "vulkan_fixture.rs"
    binary = OUT / "vulkan_fixture.exe"
    names = ("startup_font_atlas", "startup_frame_commands", "startup_row180_ph_g3")
    modules = "".join(f"#[path = {json.dumps((arena / (n + '.rs')).as_posix())}]\nmod {n};\n" for n in names)
    source.write_text("#![allow(dead_code)]\n" + modules + VULKAN_FIXTURE, encoding="utf-8")
    rustc = ["rustc", "--edition=2024", "-o", str(binary), str(source), "-L", f"dependency={DEPS}"]
    for name, suffix in (("ash", "1a73d902eb6b27d5"), ("anyhow", "f75d33db06c286de")):
        rustc += ["--extern", f"{name}={DEPS / f'lib{name}-{suffix}.rlib'}"]
    subprocess.run(rustc, check=True)
    import os
    subprocess.run([str(binary)], env={**os.environ, "VK_LOADER_LAYERS_DISABLE": "~implicit~"},
                   timeout=45, check=True)


VULKAN_FIXTURE = r'''
use anyhow::{Context, Result};
use ash::{Entry, Instance, Device, vk};
use startup_row180_ph_g3::{acquire, skylinevice_row180_ph_g3_produce as produce,
                         skylinevice_row180_ph_g3_edge as edge};

mod renderer_memory {
    use super::*;
    use std::sync::OnceLock;
    pub static DEVICE: OnceLock<(Instance, vk::PhysicalDevice, Device)> = OnceLock::new();
    pub fn with_startup_device<T>(f: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>) -> Result<T> {
        let (i, p, d) = DEVICE.get().context("missing device")?;
        f(i, *p, d)
    }
}

fn main() -> Result<()> { unsafe {
    let loader = Entry::load()?;
    let inst = loader.create_instance(&vk::InstanceCreateInfo::default(), None)?;
    let physical = inst.enumerate_physical_devices()?.into_iter().find(|&p| {
        inst.get_physical_device_properties(p).device_name_as_c_str().unwrap().to_string_lossy().contains("RTX 5080")
    }).context("RTX 5080 unavailable")?;
    let props = inst.get_physical_device_properties(physical);
    println!("device: {}", props.device_name_as_c_str()?.to_string_lossy());
    let q = inst.get_physical_device_queue_family_properties(physical).iter().position(|q|
        q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)).unwrap() as u32;
    let queue = [vk::DeviceQueueCreateInfo::default().queue_family_index(q).queue_priorities(&[1.0])];
    let dev = inst.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queue), None)?;
    assert!(renderer_memory::DEVICE.set((inst,physical,dev)).is_ok());
    let mut guest = vec![0_u8; 0x0E780000];
    let image = guest.as_mut_ptr().addr();
    let mut spill = [0_usize; 30];
    let addr = spill.as_ptr().addr();
    let mut frame = [0_usize, 0];
    let fp = frame.as_mut_ptr();
    fp.add(1).write_volatile(image + 0x10000 + 0x064D68C7);
    let fp = fp.addr();
    let root = 0x0BF0BFB0;
    guest[root] = 9; // Decoy at unshifted address must be ignored.
    spill[3] = 0x108; spill[4] = 1; spill[5] = 4; spill[6] = 1; spill[26] = 0x2d;
    assert_eq!(produce(image, 0x02992E58, addr, 0, 0, fp), 1);
    let handle = acquire(image, root)?.unwrap();
    assert_eq!(handle.binding().range, 4);
    assert_ne!(handle.binding().buffer, vk::Buffer::null());
    assert_eq!(guest[root + 0x10000], 0);
    assert!(!edge(image, 0x0384C037));
    assert_eq!(produce(image, 0x02992E58, addr, 0, 0, fp), 1);
    let next = acquire(image, root)?.unwrap();
    assert!(next.generation > handle.generation);
    assert_ne!(handle.binding().buffer, next.binding().buffer);
    assert!(edge(image, 0x064E0472));
    assert!(acquire(image, root)?.is_none() && edge(image, 0x08CF62E0));
    assert_ne!(handle.binding().buffer, vk::Buffer::null());
    let fp = frame.as_mut_ptr();
    fp.add(1).write_volatile(image + 0x10000 + 0x02998C3E);
    let fp = fp.addr();
    let mut local = [0_usize; 32];
    local[0x60/8] = 4096;
    local[0x90/8] = 0xffffffff00000000;
    let count = local.as_ptr().addr();
    spill[3] = 0x88; spill[4] = 0; spill[5] = 1; spill[6] = 1;
    spill[26] = 0xff; spill[27] = 0x3e;
    (local.as_mut_ptr().cast::<u8>().add(0x60) as *mut u32).write_volatile(0);
    assert_eq!(produce(image, 0x04249083, addr, 0, count, fp), 3);
    spill[4] = 4096;
    (local.as_mut_ptr().cast::<u8>().add(0x60) as *mut u32).write_volatile(4096);
    assert_eq!(produce(image, 0x04249083, addr, 0, count, fp), 1);
    let probe = acquire(image, 0x0B3F2480)?.unwrap();
    spill[4] = 0; spill[5] = count + 0x90; spill[6] = 0;
    assert_eq!(produce(image, 0x042490B2, addr, 0, count, fp), 1);
    let alias = acquire(image, 0x0B3F2490)?.unwrap();
    assert!(std::sync::Arc::ptr_eq(&probe, &alias));
    assert_eq!(alias.binding().range, 4096);
    assert!(!edge(image, 0x06312AE1));
    assert!(edge(image + 8, 0x06312AE1));
    assert!(edge(image, 0x0630E9BA));
    assert!(acquire(image, 0x0B3F2490)?.is_none() && acquire(image, 0x0B3F2480)?.is_none());
    assert_ne!(alias.binding().buffer, vk::Buffer::null());
    drop((alias, probe, next, handle));
    let (inst, _, dev) = renderer_memory::DEVICE.get().unwrap();
    dev.destroy_device(None);
    inst.destroy_instance(None);
    println!("real Vulkan: temporal initial/replacement/retire; probe zero-size null, same-generation alias, alias-before-root retirement");
    Ok(())
} }
'''


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--stage", action="store_true")
    p.add_argument("--vulkan", action="store_true")
    args = p.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    preflight(args.stage)
    machine_test()
    if args.vulkan:
        vulkan_test()


if __name__ == "__main__":
    main()
