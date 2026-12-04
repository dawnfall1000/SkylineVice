"""Row 180 GPU scratch owner: preflight, Rust tests and an x64 thunk fixture.

* preflight: the installer byte-checks every window against the original ELF
  and each PE given, refuses a corrupted window before patching, and installs
  exactly four detours.
* rust: compiles the real owner module against a fixture renderer device
  (the RTX 5080 when available) and runs its tests (`--vulkan` adds the
  ignored device test).
* x64: builds the same module as a cdylib, maps the original guest windows
  (063F02D2 block, 02E8557F tail, 02E97080, 04179B08, 063F5859/063F589E) into
  a synthetic image, applies the real detours and runs them from synthetic
  SysV callers through stock, created, present, retire, guard, exhausted,
  failure and mixed-state routes.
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
import ctypes as C
import json
import mmap
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = _SV_START
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))

import installers.sched.attach_ps5_row180_gpu_scratch as owner  # noqa: E402
from tests.sched.test_ps5_row180_nested_subsurface import readers  # noqa: E402

PE = owner._pe
ARENA = _SV_ROOT / "crates/skylinevice-arena-host" / "src"
DEPS = ROOT / "target" / "arena-host" / "release" / "deps"

FIXTURE = '''#![allow(dead_code)]
pub(crate) mod renderer_memory {
    use ash::{Device, Entry, Instance, vk};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// 0 real device, 1 out of device memory, 2 other failure.
    #[unsafe(no_mangle)]
    pub static SKYLINEVICE_FIXTURE_MODE: AtomicU32 = AtomicU32::new(0);

    struct Fixture {
        _entry: Entry,
        instance: Instance,
        physical: vk::PhysicalDevice,
        device: Device,
    }

    static FIXTURE: OnceLock<Result<Fixture, String>> = OnceLock::new();

    fn create() -> anyhow::Result<Fixture> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app), None)?;
            let physical = instance
                .enumerate_physical_devices()?
                .into_iter()
                .max_by_key(|&p| (instance.get_physical_device_properties(p).device_type
                    == vk::PhysicalDeviceType::DISCRETE_GPU) as u8)
                .ok_or_else(|| anyhow::anyhow!("no Vulkan device"))?;
            let name = instance.get_physical_device_properties(physical);
            eprintln!("fixture device {:?}", name.device_name_as_c_str()?);
            let mut v12 = vk::PhysicalDeviceVulkan12Features::default();
            let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut v12);
            instance.get_physical_device_features2(physical, &mut features);
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .ok_or_else(|| anyhow::anyhow!("no graphics queue"))? as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut enabled12 = vk::PhysicalDeviceVulkan12Features::default()
                .buffer_device_address(v12.buffer_device_address != 0);
            let device = instance.create_device(physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queues).push_next(&mut enabled12),
                None)?;
            Ok(Fixture { _entry: entry, instance, physical, device })
        }
    }

    pub(crate) fn with_startup_device<T>(
        work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        match SKYLINEVICE_FIXTURE_MODE.load(Ordering::SeqCst) {
            1 => return Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.into()),
            2 => anyhow::bail!("fixture device failure"),
            _ => {}
        }
        let fixture = FIXTURE
            .get_or_init(|| create().map_err(|error| format!("{error:#}")))
            .as_ref()
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        work(&fixture.instance, fixture.physical, &fixture.device)
    }
}

pub(crate) mod startup_frame_commands {
    use std::sync::Arc;
    pub(crate) struct FrameGeneration;
    pub(crate) struct FrameCommands;
    impl FrameCommands {
        pub(crate) fn retain(&mut self, _frame: FrameGeneration, _owner: Arc<dyn Send + Sync>)
            -> anyhow::Result<()> { Ok(()) }
    }
}

#[path = MODULE]
mod startup_row180_gpu_scratch;
'''


def compile_fixture(args, out, kind):
    source = out.with_suffix(".rs")
    source.write_text(FIXTURE.replace(
        "MODULE", json.dumps((ARENA / "sched/startup_row180_gpu_scratch.rs").as_posix())), encoding="utf-8")
    command = ["rustc", "--edition=2024", "-O", str(source), "-o", str(out)]
    command += ["--test"] if kind == "test" else ["--crate-type", "cdylib"]
    for crate, rlib in {"ash": args.ash.resolve(), "anyhow": args.anyhow.resolve()}.items():
        command += ["-L", f"dependency={rlib.parent}", "--extern", f"{crate}={rlib}"]
    subprocess.run(command, check=True)


def run_rust(args, temp):
    binary = temp / "gpu_scratch_tests.exe"
    compile_fixture(args, binary, "test")
    runner = [str(binary), "--nocapture", "--test-threads=1"]
    if args.vulkan:
        runner.append("--include-ignored")
    subprocess.run(runner, check=True, timeout=300)
    print("rust: owner tests passed" + (" (with RTX device test)" if args.vulkan else ""))


def install(read):
    names, patches, code = list(owner.EXPORTS), [], bytearray()
    count = owner.install_row180_gpu_scratch(
        code, 0x10100000, lambda name: 0x10110000 + 8 * names.index(name),
        lambda *patch: patches.append(patch), read)
    return count, patches, code


def run_preflight(elf_read, pes):
    images = [("ELF", elf_read)] + pes
    for label, read in images:
        count, patches, code = install(read)
        assert count == len(patches) == 4, (label, count)
        assert sorted(rva for rva, *_ in patches) == sorted(PE(site) for site, _ in owner.WINDOWS)
        assert all(opcode == b"\xe9" and len(bytes.fromhex(raw)) >= 5 for _, raw, _, opcode in patches)
        for site, raw in owner.WINDOWS + owner._CHECKS:
            for offset in (0, len(bytes.fromhex(raw)) - 1):
                target = PE(site) + offset

                def damaged(rva, size, target=target):
                    good = bytearray(read(rva, size))
                    if rva <= target < rva + size:
                        good[target - rva] ^= 0xFF
                    return bytes(good)
                applied = []
                try:
                    owner.install_row180_gpu_scratch(
                        bytearray(), 0x10100000, lambda name: 0x10110000, lambda *p: applied.append(p),
                        damaged)
                except ValueError:
                    assert not applied
                else:
                    raise AssertionError(f"{label}: accepted damaged byte at ELF {site + offset:#x}")
        print(f"preflight {label}: 4 detours, {len(code)} thunk bytes, all windows checked")


def run_x64(args, temp, stage):
    dll_path = temp / "gpu_scratch_fixture.dll"
    compile_fixture(args, dll_path, "cdylib")
    count, patches, code = install(stage)
    scene, iat, entry, data = 0x10100000, 0x10110000, 0x10120000, 0x10130000
    imports = {name: iat + 8 * i for i, name in enumerate(owner.EXPORTS)}

    dll = C.WinDLL(str(dll_path))
    mode = C.c_uint32.in_dll(dll, "SKYLINEVICE_FIXTURE_MODE")
    kernel = C.WinDLL("kernel32", use_last_error=True)
    va = kernel.VirtualAlloc
    va.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    va.restype = C.c_void_p
    base = va(None, 0x10200000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    def put(rva, body):
        body = bytes.fromhex(body) if isinstance(body, str) else bytes(body)
        for page in range(rva & -0x1000, (rva + len(body) + 0xfff) & -0x1000, 0x1000):
            if not va(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, body, len(body))

    def q(rva):
        return struct.unpack("<Q", C.string_at(base + rva, 8))[0]

    def setq(rva, value):
        put(rva, struct.pack("<Q", value))

    def copy(start, end):
        put(PE(start), stage(PE(start), end - start))

    def sentinel(elf, value):
        put(PE(elf), b"\xb8" + struct.pack("<I", value) + b"\xc3")

    # Guest code windows and sentinels.
    copy(0x063F02D2, 0x063F0317)
    sentinel(owner.CONTINUATION, 0x0317)
    sentinel(0x063F09CA, 0x09CA)
    copy(0x02E8557F, 0x02E85632)
    copy(0x02E97080, 0x02E970E0)
    copy(0x04179B08, 0x04179B23)
    sentinel(0x04179B23, 0x9B23)
    sentinel(0x04179EA6, 0x9EA6)
    for site in owner.READS:
        copy(site, site + 7)
        put(PE(site + 7), "4c89c8c3")  # mov rax, r9; ret
    put(PE(owner.TAIL_ENTRY), "48b8" + struct.pack("<Q", base + data + 0x3200).hex() + "488938c3")
    for rva, raw, target, opcode in patches:
        put(rva, opcode + struct.pack("<i", target - rva - 5) + b"\x90" * (len(bytes.fromhex(raw)) - 5))
    put(scene, code)
    for name, slot in imports.items():
        setq(slot, C.cast(getattr(dll, name.decode()), C.c_void_p).value)

    # Guest state: stack guard, two allocator objects, fake allocator code.
    setq(data, 0xC0FFEE)
    setq(PE(owner.STACK_GUARD_SLOT), base + data)
    bucket, storage, vtable = data + 0x1000, data + 0x1200, data + 0x1100
    alloc_code, free_code, counter, freed = data + 0x2000, data + 0x2100, data + 0x3000, data + 0x3100
    for obj in (bucket, storage):
        setq(obj, base + vtable)
        put(obj + 0x18, b"\0")
    setq(vtable, base + alloc_code)
    setq(vtable + 0x10, base + free_code)
    put(alloc_code, "48b8" + struct.pack("<Q", base + counter).hex()
        + "488b0848810000002000488970084889501048" + "89c8c3")
    put(free_code, "48b8" + struct.pack("<Q", base + freed).hex() + "488930c3")
    setq(counter, base + 0x10140000)
    setq(freed, 0)
    setq(PE(0x0E7911B0), base + bucket)
    setq(PE(owner.COMMAND_STORAGE_ALLOCATOR), base + storage)
    cell, table = PE(0x0BDCA9E0), PE(0x0E3BF128)
    blocks = [PE(0x0E384120), PE(0x0E384128)]
    counters = [PE(0x0E384130), PE(0x0E384138)]
    flag, toggle = PE(0x0E384140), PE(0x0E384144)
    for rva in [cell, table, *blocks, *counters, flag, toggle, PE(0x0BDB46C8)]:
        setq(rva, 0)

    def run_at(rva):
        stub = bytearray.fromhex("5657535541544155415641574883ec20")
        stub += b"\xe8" + struct.pack("<i", rva - (entry + len(stub) + 5))
        stub += bytes.fromhex("4883c420415f415e415d415c5d5b5f5ec3")
        put(entry, stub)
        return C.CFUNCTYPE(C.c_uint64)(base + entry)()

    ends = sorted(target for _, _, target, _ in patches)[1:] + [scene + len(code)]
    rejects = {rva: end - 2 for (rva, _, _, _), end in
               zip(sorted(patches, key=lambda p: p[2]), ends, strict=True)}
    trap_ty = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    add_handler = kernel.AddVectoredExceptionHandler
    add_handler.argtypes, add_handler.restype = (C.c_ulong, trap_ty), C.c_void_p
    remove_handler = kernel.RemoveVectoredExceptionHandler
    remove_handler.argtypes = (C.c_void_p,)
    expected, caught = None, []

    @trap_ty
    def handler(p):
        record, context = p[0], p[1]
        code = C.c_uint32.from_address(record).value
        pc = C.c_uint64.from_address(context + 0xF8)
        if expected is None or pc.value != base + expected or code not in (0xC000001D, 0xC0000005, 0xC0000096):
            if base <= pc.value < base + 0x10200000:
                print(f"unexpected exception {code:#x} at RVA {pc.value - base:#x}", flush=True)
            return 0
        caught.append((code, C.c_uint64.from_address(context + 0x78).value,
                       C.c_uint64.from_address(context + 0x90).value))
        pc.value = base + entry + 0x400
        return -1

    def trap(rva, at):
        nonlocal expected
        expected = at
        before = len(caught)
        assert run_at(rva) == 0xDEAD
        assert len(caught) == before + 1
        expected = None
        return caught[-1]

    token = add_handler(1, handler)
    assert token
    try:
        put(entry + 0x400, "b8adde0000c3")
        producer, retire = PE(owner.PRODUCER), PE(owner.RETIRE)

        # Stock: a console reservation already exists.
        setq(cell, 0x1234)
        assert run_at(producer) == 0x0317 and q(cell) == 0x1234 and q(flag) == 0
        assert run_at(PE(owner.READS[0])) == 0x1234 and run_at(PE(owner.READS[1])) == 0x1234
        assert run_at(retire) == 0x9EA6  # stock free branch with the stock pointer
        # Stock: the console global table exists, the original route runs unchanged.
        setq(cell, 0)
        setq(table, 0x5000)
        first = q(counter)
        assert run_at(producer) == 0x0317
        assert q(cell) == first and q(data + 0x3200) == first
        assert q(counter + 8) == 0x4000000
        assert q(counter + 16) == 0x100
        setq(cell, 0)
        setq(table, 0)
        setq(data + 0x3200, 0)

        # Created: native buffer, guest cell and table stay null, stock CPU tail runs.
        for rva in counters:
            setq(rva, 0x77)
        put(toggle, struct.pack("<I", 0x99))
        start = q(counter)
        assert run_at(producer) == 0x0317
        assert q(cell) == 0 and q(table) == 0 and q(data + 0x3200) == 0
        assert [q(rva) for rva in blocks] == [start, start + 0x200000]
        assert q(counter + 8) == 0x1EA000 and q(counter + 16) == 0x10
        assert C.string_at(base + flag, 1) == b"\x01"
        assert [q(rva) for rva in counters] == [0, 0]
        assert struct.unpack("<I", C.string_at(base + toggle, 4))[0] == 0
        assert q(freed) == 0
        # Present: the one-shot block is skipped.
        assert run_at(producer) == 0x0317 and q(counter) == start + 0x400000
        # Unlowered readers trap while the reservation is native.
        for site in owner.READS:
            trap(PE(site), rejects[PE(site)])
        # Retire, then the stock reader admits the null cell.
        assert run_at(retire) == 0x9B23
        assert run_at(PE(owner.READS[0])) == 0
        # Re-creation releases the previous CPU blocks through vtable +0x10.
        old = [q(rva) for rva in blocks]
        assert run_at(producer) == 0x0317
        assert q(freed) == old[1] and [q(rva) for rva in blocks] == [start + 0x400000, start + 0x600000]
        # Mixed state: a native reservation with a console pointer is refused.
        setq(cell, 0x1234)
        trap(producer, rejects[producer])
        trap(retire, rejects[retire])
        setq(cell, 0)
        assert run_at(retire) == 0x9B23

        # Exhausted: original allocator failure (INT 41 at 063F0304, RBX = allocator, EAX = 0).
        mode.value = 1
        code_, rax, rbx = trap(producer, PE(0x063F0304))
        assert rbx == base + storage and rax & 0xFFFFFFFF == 0, (hex(rax), hex(rbx))
        assert q(cell) == 0
        # Failure: focused UD2 in the producer thunk.
        mode.value = 2
        trap(producer, rejects[producer])
        mode.value = 0
    finally:
        remove_handler(token)
    print(f"x64: {count} detours exercised (stock, table-stock, created, present, guards, "
          "retire, re-create, mixed, exhausted, failure)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ash", type=Path, default=DEPS / "libash-1a73d902eb6b27d5.rlib")
    parser.add_argument("--anyhow", type=Path, default=DEPS / "libanyhow-f75d33db06c286de.rlib")
    parser.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    parser.add_argument("--pe", type=Path, action="append",
                        default=[ROOT / "target/ps5-boot-current/retail.exe",
                                 ROOT / "target/ps5-boot-current/retail.exe"])
    parser.add_argument("--vulkan", action="store_true", help="also run the ignored RTX device test")
    parser.add_argument("--skip-rust", action="store_true")
    parser.add_argument("--skip-x64", action="store_true")
    args = parser.parse_args()
    with args.elf.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        pes, handles = [], []
        for path in args.pe:
            h = path.open("rb")
            m = mmap.mmap(h.fileno(), 0, access=mmap.ACCESS_READ)
            handles.append((h, m))
            pes.append((path.as_posix(), readers(elf, m)[1]))
        elf_read = readers(elf, handles[0][1])[0]
        run_preflight(elf_read, pes)
        # The loaded fixture DLL cannot be deleted while this process runs.
        with tempfile.TemporaryDirectory(prefix="row180-gpu-scratch-", ignore_cleanup_errors=True) as temp:
            temp = Path(temp)
            if not args.skip_rust:
                run_rust(args, temp)
            if not args.skip_x64:
                run_x64(args, temp, pes[-1][1])
        for h, m in handles:
            m.close()
            h.close()
    print("row 180 GPU scratch: all checks passed")
