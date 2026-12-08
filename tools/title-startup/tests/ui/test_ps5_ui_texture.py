"""ui-texture checks: patch windows vs ELF and both PEs, emitted x64 thunks executed against the real
Rust owner (compiled against the real upload ring and texfamily crate) on a synthetic
mapping, uploaded pixels read back from the actual Vulkan device, and the full integrated attach on
a scratch copy of attach_ps5_arena.py. No boot.

    py -3.12 test_ps5_ui_texture.py <eboot.elf> <baseline retail.exe> [staged retail.exe ...] [--integrate]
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
import csv
import os
from pathlib import Path
import struct
import sys

import installers.ui.attach_ps5_ui_texture as edge
from tests.sched.test_ps5_row180_nested_subsurface import readers
from tests.prim.prim_fixture_cargo import build_code

ROOT = _SV_ROOT
HERE = _SV_START
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = ROOT / "target/wk-ui-texture"
pe = lambda elf: elf + 0x10000
SCENE, IAT = 0x10010000, 0x10020000
MARK = 0x57C0
DESC, MAPDESC, CTX = 0x0B00_0000, 0x0B00_0200, 0x0B00_0400


def seed_abort_guard(put, base):
    # Original RIP-relative load at 01A1C7D4; the relocated abort thunk reloads RDX.
    put(pe(edge.ABORT_EXIT) + 0x089CD7CD, struct.pack("<Q", base + MAPDESC))


def branch_targets(elf, start, end):
    """Direct branch targets of the ELF function [start, end) (capstone)."""
    import capstone
    phoff, = struct.unpack_from("<Q", elf, 32)
    entsize, count = struct.unpack_from("<HH", elf, 54)
    code = None
    for i in range(count):
        kind, _, offset, vstart, _, filesz = struct.unpack_from("<IIQQQQ", elf, phoff + entsize * i)
        if kind == 1 and vstart <= start and end <= vstart + filesz:
            code = elf[offset + start - vstart:offset + end - vstart]
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    out = []
    for i in md.disasm(code, start):
        if (i.mnemonic.startswith("j") or i.mnemonic == "call") and i.op_str.startswith("0x"):
            out.append(int(i.op_str, 16))
    return out


def preflight(elf_path, images):
    elf = Path(elf_path).read_bytes()
    spans = sorted((e, e + len(w) // 2) for e, w in edge.WINDOWS)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "overlapping windows"
    for image_path in images:
        read_elf, read_pe = readers(elf, Path(image_path).read_bytes())
        for e, w in edge.WINDOWS + edge._MAP_ANCHORS + edge.RAW_ANCHORS + edge.ABORT_ANCHORS + edge.RECT_ANCHORS + edge.ATLAS_ANCHORS:
            n = len(w) // 2
            assert read_elf(pe(e), n) == bytes.fromhex(w), hex(e)
            assert read_pe(pe(e), n) == bytes.fromhex(w), (hex(e), image_path)
        # call target really is MapHairKeyBankWriteSource (0133D230)
        rel, = struct.unpack("<i", bytes.fromhex(edge.MAP_BYTES)[1:])
        assert edge.MAP_SITE + 5 + rel == edge.MAP_TARGET
    scene, iats, patches = bytearray(), {}, {}

    def patch(site, stock, entry, opcode):
        assert site not in patches and opcode == b"\xe9"
        patches[site] = entry

    reader = readers(elf, Path(images[0]).read_bytes())[1]
    edge.install_ui_texture(scene, SCENE, lambda n: iats.setdefault(n, IAT + 8 * len(iats)), patch, reader)
    # r78: no branch target of 01A1C240 lies inside a patched window (the old 01A1C7DB cut
    # covered the success exit's target 01A1C7DD).
    targets = branch_targets(elf, 0x01A1C240, 0x01A1C8E2)
    for e, w in edge.WINDOWS:
        inside = [t for t in targets if e < t < e + len(w) // 2]
        assert not inside, (hex(e), [hex(t) for t in inside])
    assert len(patches) == len(edge.WINDOWS) and len(iats) == len(edge.EXPORTS)
    print(f"{len(patches)} patch windows match ELF and {len(images)} PE(s); no overlap; {len(scene)} thunk bytes", flush=True)
    return scene, iats, patches


FIXTURE = r"""
#![allow(dead_code, unused_imports)]
mod renderer_memory {
    use anyhow::{Context, Result};
    use ash::{Device, Entry, Instance, vk};
    use std::sync::{Mutex, OnceLock};
    use crate::stream_upload::{UploadLimits, UploadQueue};
    pub(crate) struct Vulkan { pub entry: Entry, pub inst: Instance, pub physical: vk::PhysicalDevice, pub dev: Device, pub family: u32, pub queue: vk::Queue, pub uploads: UploadQueue }
    pub(crate) static DEVICE: Mutex<Option<Vulkan>> = Mutex::new(None);
    static PRIM_DEVICE: OnceLock<(Instance, vk::PhysicalDevice, Device)> = OnceLock::new();
    pub(crate) fn with_eager_texture_upload<T>(f: impl FnOnce(&Instance, vk::PhysicalDevice, &Device, vk::PhysicalDeviceFeatures, &mut UploadQueue) -> Result<T>) -> Result<T> {
        let mut d = DEVICE.lock().unwrap();
        let v = d.as_mut().context("missing renderer device")?;
        f(&v.inst, v.physical, &v.dev, vk::PhysicalDeviceFeatures::default(), &mut v.uploads)
    }
    fn init(staging: u64) -> Result<()> {
        let entry = unsafe { Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let inst = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)? };
        let physical = unsafe { inst.enumerate_physical_devices()? }[0];
        let props = unsafe { inst.get_physical_device_properties(physical) };
        eprintln!("fixture device {:?}", props.device_name_as_c_str()?);
        let family = unsafe { inst.get_physical_device_queue_family_properties(physical) }.iter().position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS)).context("queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.])];
        let mut f13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
        let mut f12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
        let dev = unsafe { inst.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues).push_next(&mut f13).push_next(&mut f12), None)? };
        let queue = unsafe { dev.get_device_queue(family, 0) };
        let uploads = unsafe { UploadQueue::new(&inst, physical, &dev, queue, family, UploadLimits { bytes: staging, leases: 16, batches: 4, copies_per_batch: 4 })? };
        assert!(PRIM_DEVICE.set((inst.clone(), physical, dev.clone())).is_ok());
        sv_prim::register_fixture_device(|| {
            let (i, p, d) = PRIM_DEVICE.get().unwrap();
            (i, *p, d)
        });
        *DEVICE.lock().unwrap() = Some(Vulkan { entry, inst, physical, dev, family, queue, uploads });
        Ok(())
    }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_init(staging: u64) -> u32 { init(staging).map(|_| 1).unwrap_or_else(|e| { eprintln!("init: {e:#}"); 0 }) }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_shutdown() {
        if let Some(v) = DEVICE.lock().unwrap().take() { unsafe { v.dev.device_wait_idle().ok(); drop(v.uploads); v.dev.destroy_device(None); v.inst.destroy_instance(None); } }
    }
}
use sv_vkcore::vk_formats;
use sv_prim::{startup_prim_texfamily, startup_reader_chokes};
mod stream_upload {
    pub use sv_vkcore::vk_upload_ring::*;
    pub(crate) use crate::renderer_memory::with_eager_texture_upload;
}
#[path = "__OWNER__"]
mod startup_ui_texture;
use ash::vk;
use ash::vk::Handle;

static mut CURSOR: usize = 0;
static mut LIMIT: usize = 0;
#[unsafe(no_mangle)]
pub extern "system" fn fixture_set_heap(p: usize, n: usize) { unsafe { CURSOR = p; LIMIT = p + n; } }
extern "sysv64" fn bump(_this: usize, size: usize, align: usize) -> usize {
    unsafe {
        let a = CURSOR.next_multiple_of(align.max(1));
        if a + size > LIMIT { return 0; }
        CURSOR = a + size;
        a
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_allocator() -> usize { bump as usize }

/// Create a texfamily backing through the real owner (texture-backing arm, admitted retail return word).
#[unsafe(no_mangle)]
pub extern "system" fn fixture_make_backing(base: usize, desc: usize) -> usize {
    let mut frame = [0u64; 48];
    frame[4] = 0x0B00_0400;            // rdi tag
    frame[5] = desc as u64;            // rsi desc
    frame[6] = 1;                      // rdx
    frame[7] = 0;                      // rcx cfg
    frame[3] = 0x8;                    // r8 flags (inline sampled view)
    frame[29] = (base + 0x10000 + 0x0800_0000) as u64; // return word in ELF text, not an existing arm
    let st = unsafe { startup_prim_texfamily::skylinevice_prim_texfamily(base, frame.as_mut_ptr(), startup_prim_texfamily::WHICH_TEXTURE_BACKING) };
    if st == 1 { frame[8] as usize } else { 0 }
}

#[unsafe(no_mangle)]
pub extern "system" fn fixture_pure() -> u32 {
    let mut bad = 0u32;
    use startup_ui_texture::engine_row_bytes as e;
    if e(1, 64) != Some(256) || e(0x1002, 10) != Some(40) { bad |= 1; }
    if e(9, 33) != Some(33) || e(21, 7) != Some(14) || e(200, 5) != Some(5) { bad |= 2; }
    if e(3, 5) != Some(16) || e(4, 4) != Some(12) || e(10, 256) != Some(4096) { bad |= 4; }
    if e(0x32, 64).is_some() || e(0, 8).is_some() || e(0x40, 8).is_some() || e(150, 8).is_some() { bad |= 8; }
    bad
}

/// Read mip 0 of a backing back through a transfer (waits for all queue work).
#[unsafe(no_mangle)]
pub extern "system" fn fixture_readback(base: usize, backing: usize, mip: u32, out: *mut u8, len: usize) -> u32 {
    let Some(nb) = startup_prim_texfamily::resolve_backing(base, backing) else { return 0 };
    if !nb.image.usage.contains(vk::ImageUsageFlags::TRANSFER_SRC) { return 0 }
    let g = renderer_memory::DEVICE.lock().unwrap();
    let v = g.as_ref().unwrap();
    let d = &v.dev;
    unsafe {
        let buf = d.create_buffer(&vk::BufferCreateInfo::default().size(len as u64).usage(vk::BufferUsageFlags::TRANSFER_DST), None).unwrap();
        let req = d.get_buffer_memory_requirements(buf);
        let props = v.inst.get_physical_device_memory_properties(v.physical);
        let ty = (0..props.memory_type_count).find(|&i| req.memory_type_bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)).unwrap();
        let mem = d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(ty), None).unwrap();
        d.bind_buffer_memory(buf, mem, 0).unwrap();
        let pool = d.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(v.family), None).unwrap();
        let cb = d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1)).unwrap()[0];
        d.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).unwrap();
        let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).base_mip_level(mip).level_count(1).layer_count(1);
        let to_src = vk::ImageMemoryBarrier2::default().image(nb.image.image).subresource_range(range)
            .old_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL).new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS).src_access_mask(vk::AccessFlags2::NONE)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY).dst_access_mask(vk::AccessFlags2::TRANSFER_READ);
        d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(std::slice::from_ref(&to_src)));
        let ext = vk::Extent3D { width: (nb.image.extent.width >> mip).max(1), height: (nb.image.extent.height >> mip).max(1), depth: 1 };
        d.cmd_copy_image_to_buffer(cb, nb.image.image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, buf, &[vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).mip_level(mip).layer_count(1)).image_extent(ext)]);
        // back to the sampled layout so later uploads see the state the owner recorded
        let back = vk::ImageMemoryBarrier2::default().image(nb.image.image).subresource_range(range)
            .old_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL).new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_stage_mask(vk::PipelineStageFlags2::COPY).src_access_mask(vk::AccessFlags2::NONE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS).dst_access_mask(vk::AccessFlags2::NONE);
        d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(std::slice::from_ref(&back)));
        d.end_command_buffer(cb).unwrap();
        let fence = d.create_fence(&vk::FenceCreateInfo::default(), None).unwrap();
        let cbs = [vk::CommandBufferSubmitInfo::default().command_buffer(cb)];
        d.queue_submit2(v.queue, &[vk::SubmitInfo2::default().command_buffer_infos(&cbs)], fence).unwrap();
        d.wait_for_fences(&[fence], true, u64::MAX).unwrap();
        let p = d.map_memory(mem, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).unwrap() as *const u8;
        std::ptr::copy_nonoverlapping(p, out, len);
        d.unmap_memory(mem);
        d.destroy_fence(fence, None); d.destroy_command_pool(pool, None); d.destroy_buffer(buf, None); d.free_memory(mem, None);
    }
    1
}

#[unsafe(no_mangle)]
pub extern "system" fn fixture_upload_state(base: usize, backing: usize, out: *mut u64) -> u32 {
    match startup_ui_texture::upload_state(base, backing) {
        Some(s) => unsafe { *out = s.written.iter().enumerate().fold(0u64, |a, (i, w)| a | ((*w as u64) << i)); *out.add(1) = startup_ui_texture::upload_complete(s.point) as u64; 1 }
        None => 0,
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_pending(ctx: usize) -> u32 { startup_ui_texture::pending_count(ctx) as u32 }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_retire_backing(base: usize, backing: usize) { startup_ui_texture::retire_backing(base, backing); }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_retire_all(base: usize) {
    startup_ui_texture::retire_all(base);
    startup_prim_texfamily::retire_all(base);
}
"""


def compile_fixture():
    code = FIXTURE.replace("__OWNER__", (SRC / "ui/startup_ui_texture.rs").as_posix())
    return build_code(ROOT, OUT, "ui_texture_fixture", code)


def desc(w, h, fmt, mips=1):
    return struct.pack("<HHHBBBBBHB", w, h, 1, 1, fmt, 0, 0, mips, 0, 0)


def execute(scene, iats, patches, dll_path):
    # sv-prim as a dependency uses the production sidecar reader.
    symbols = OUT / "ui_texture_fixture.svsym"
    with (HERE / "installers/retail-1.0-symbols.tsv").open(encoding="utf-8", newline="") as table:
        rows = csv.DictReader(table, delimiter="\t")
        symbols.write_text("SVSYM1\n" + "".join(f"{row['name']}\t{row['va']}\n" for row in rows), encoding="utf-8")
    os.environ["SKYLINEVICE_RUNTIME_SYMBOLS"] = str(symbols.resolve())
    dll = C.WinDLL(str(dll_path))
    dll.fixture_allocator.restype = C.c_size_t
    dll.fixture_set_heap.argtypes = [C.c_size_t, C.c_size_t]
    dll.fixture_init.argtypes = [C.c_uint64]
    dll.fixture_make_backing.argtypes = [C.c_size_t, C.c_size_t]
    dll.fixture_make_backing.restype = C.c_size_t
    dll.fixture_readback.argtypes = [C.c_size_t, C.c_size_t, C.c_uint32, C.c_void_p, C.c_size_t]
    dll.fixture_upload_state.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    dll.fixture_pending.argtypes = [C.c_size_t]
    dll.fixture_retire_backing.argtypes = [C.c_size_t, C.c_size_t]
    dll.fixture_retire_all.argtypes = [C.c_size_t]
    bad = dll.fixture_pure()
    assert bad == 0, f"engine_row_bytes mismatches: {bad:#x}"
    print("engine_row_bytes (port of sub_8EDB780, uncompressed cases): pass", flush=True)
    STAGING = 8 << 20
    assert dll.fixture_init(STAGING) == 1, "no Vulkan device"
    k = C.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    k.VirtualAlloc.restype = C.c_void_p
    k.GetProcAddress.argtypes = C.c_void_p, C.c_char_p
    k.GetProcAddress.restype = C.c_void_p
    k.AddVectoredExceptionHandler.argtypes = C.c_ulong, C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    base = k.VirtualAlloc(None, 0x1400_0000, 0x3000, 0x40)
    assert base, "VirtualAlloc"
    G = lambda elf: pe(elf)

    def put(rva, data):
        C.memmove(base + rva, bytes(data), len(data))

    def q(rva, v): put(rva, struct.pack("<Q", v))
    def u32(rva): return C.c_uint32.from_address(base + rva).value
    def u64(rva): return C.c_uint64.from_address(base + rva).value
    heap = 0x0F00_0000
    dll.fixture_set_heap(base + heap, 0xF0_0000)
    ALLOC_OBJ, VT = 0x0A00_0000, 0x0A00_0100
    q(VT, dll.fixture_allocator()); q(ALLOC_OBJ, base + VT); q(G(0x0E7911A8), base + ALLOC_OBJ)
    bits = [128, 128, 128, 128, 96, 96, 96, 96, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 0, 64, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32]
    put(G(0x09E8DC40), struct.pack(f"<{len(bits)}I", *bits))
    put(G(0x09E80880), struct.pack("<16I", *range(16)))
    # thunks, IAT, patched windows, stock stubs
    k.VirtualAlloc(base + SCENE, 0x20000, 0x1000, 0x40)
    put(SCENE, scene)
    for name in edge.EXPORTS:
        a = k.GetProcAddress(dll._handle, name)
        assert a, name
        q(iats[name], a)
    # callsite: rejoin target `test al,al` -> `ret` back into the synthetic caller; stock callee returns a marker
    put(pe(edge.MAP_SITE), b"\xe9" + struct.pack("<i", patches[pe(edge.MAP_SITE)] - pe(edge.MAP_SITE) - 5))
    put(pe(edge.MAP_SITE + 5), b"\xc3")
    put(pe(edge.MAP_TARGET), b"\xb8" + struct.pack("<I", MARK | 1) + b"\xc3")
    for elf in (edge.RAW_SITE, edge.SIZE_SITE):
        rva = pe(elf)
        put(rva, b"\xe9" + struct.pack("<i", patches[rva] - rva - 5))
        put(rva + (6 if elf == edge.RAW_SITE else 5), b"\xc3")
    abort = pe(edge.ABORT_SITE)
    put(abort, b"\xe9" + struct.pack("<i", patches[abort] - abort - 5))
    assert abort + len(bytes.fromhex(edge.ABORT_BYTES)) == pe(edge.ABORT_EXIT)
    put(pe(edge.ABORT_EXIT), b"\xc3")          # shared false exit (01A1C7DB) -> back to the caller
    early = pe(edge.EARLY_SITE)
    put(early, b"\xe9" + struct.pack("<i", patches[early] - early - 5))
    put(pe(edge.EARLY_NEXT), b"\xc3")
    # The re-encoded `mov rdx,[stack guard slot]` reads ELF 0A3E9FA8.
    seed_abort_guard(put, base)  # reservation is already fully committed
    for elf, window, key, _ in edge.ENTRIES:
        rva = pe(elf)
        marker = MARK | (2 if key == "unmap" else 3)
        # stock body: window already patched over -> emulate the original six bytes, then marker
        put(rva, bytes.fromhex(window) + b"\xb8" + struct.pack("<I", marker) + b"\xc3")
        put(rva, b"\xe9" + struct.pack("<i", patches[rva] - rva - 5) + b"\x90")
        # the thunk replays the window and resumes at rva+6: put marker code there
        put(rva + 6, b"\xb8" + struct.pack("<I", marker) + b"\xc3")
        # `push rbp; mov rbp,rsp; push X` windows are replayed by the thunk, so the resume code must unwind
        # them: window 554889e55350 pushes rbx and rax; 554889e54157 pushes r15.
        unwind = {"554889e55350": "585b5d", "554889e54157": "415f5d"}[window]
        put(rva + 6, bytes.fromhex(unwind) + b"\xb8" + struct.pack("<I", marker) + b"\xc3")
    traps = []
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @handler_type
    def handler(pointers):
        record, context = pointers[0], pointers[1]
        code = C.c_uint32.from_address(record).value
        rip = C.c_uint64.from_address(context + 0xF8)
        if code == 0xC000001D and base + SCENE <= rip.value < base + SCENE + len(scene):
            traps.append(rip.value)
            rip.value = base + 0x10030000 + 0x2F0
            return -1
        return 0

    k.AddVectoredExceptionHandler(1, handler)
    k.VirtualAlloc(base + 0x10030000, 0x1000, 0x1000, 0x40)
    put(0x10030000 + 0x2F0, b"\xb8\xad\xde\x00\x00\xc3")
    codepos = [pe(0x0800_0100)]

    def call(elf, regs, ret_elf=None, *, dimensions=(64, 32), total=1, remaining=1, base_mip=0):
        """Synthetic retail caller: `push rbp; mov rbp,rsp; mov regs; call elf` returning to ELF ret_elf."""
        regs_code = bytearray()
        for name, op in (("rax", b"\x48\xb8"), ("rdi", b"\x48\xbf"), ("rsi", b"\x48\xbe"), ("rdx", b"\x48\xba"), ("rcx", b"\x48\xb9"), ("r8", b"\x49\xb8"), ("r9", b"\x49\xb9"), ("rbx", b"\x48\xbb")):
            if name in regs:
                regs_code += op + struct.pack("<Q", regs[name])
        pre = b"\x55\x48\x89\xe5\x53\x41\x55\x57\x56"  # preserve Win64 RBX/R13/RDI/RSI
        pre += bytes.fromhex("4881ece0000000")
        if elf == edge.MAP_SITE:
            # Synthetic original mapper locals and preserved R13D countdown.
            pre += bytes.fromhex("c78568ffffff") + struct.pack("<I", total)
            pre += bytes.fromhex("c78540ffffff") + struct.pack("<I", dimensions[0])
            pre += bytes.fromhex("c78544ffffff") + struct.pack("<I", dimensions[1])
            pre += bytes.fromhex("c7458c") + struct.pack("<I", base_mip)
            pre += bytes.fromhex("41bd") + struct.pack("<I", remaining)
        pre += regs_code
        post = bytes.fromhex("4881c4e00000005e5f415d5b5dc3")
        if ret_elf is not None:
            a = pe(ret_elf) - len(pre) - 5
        else:
            a = codepos[0]
            codepos[0] = (a + len(pre) + 5 + len(post) + 0x20) & ~0xF
        put(a, pre + b"\xe8" + struct.pack("<i", pe(elf) - (a + len(pre)) - 5) + post)
        return C.CFUNCTYPE(C.c_uint64)(base + a)() & 0xFFFFFFFF

    # ---- native backing through the real texfamily owner: 64x32 R8G8B8A8
    W, H = 64, 32
    put(DESC, desc(W, H, 28))
    b1 = dll.fixture_make_backing(base, base + DESC)
    assert b1 >= base + heap, hex(b1)
    rb = b1 - base
    assert u32(rb + 56) & 0xFFFF == W and (u32(rb + 56) >> 16) == H, "description copy at +56/+58"
    assert u64(rb + 24) == 0, "native backing leaves the console address null"
    ctx_vt = base + G(0x0A3E5BE0)
    put(CTX, struct.pack("<Q", ctx_vt) + b"\0" * 0x100)
    put(CTX + 24, struct.pack("<I", 1))  # format dword: R8G8B8A8 (4*w)

    def mapdesc(backing, sub=0, kind=2, at=MAPDESC):
        put(at, b"\xdd" * 0x40)
        put(at + 0x30, struct.pack("<QIB", backing, sub, 0)[:12])
        put(at + 0x3C, bytes([kind]))
        return base + at

    def pattern(seed, n):
        return bytes((seed * 31 + i * 7) & 0xFF for i in range(n))

    def read(backing, mip=0, n=W * H * 4):
        buf = (C.c_ubyte * n)()
        assert dll.fixture_readback(base, backing, mip, buf, n) == 1
        return bytes(buf)

    # A: map -> OK, publishes pointer/pitch/slice pitch; decoder writes; unmap commits; GPU data matches
    d = mapdesc(b1)
    assert call(edge.MAP_SITE, dict(rdi=d, rbx=base + CTX)) & 0xFF == 1, "map must report AL=1"
    ptr, pitch, slice_pitch = u64(MAPDESC), u32(MAPDESC + 8), u32(MAPDESC + 12)
    assert ptr and pitch == W * 4 and slice_pitch == W * 4 * H, (hex(ptr), pitch, slice_pitch)
    assert dll.fixture_pending(base + CTX) == 1
    C.memmove(ptr, pattern(1, W * H * 4), W * H * 4)
    assert call(0x0050A590, dict(rdi=base + CTX, rsi=1), ret_elf=0x01A1B7F5) == MARK | 2, "unmap replays the stock body"
    assert dll.fixture_pending(base + CTX) == 0
    assert read(b1) == pattern(1, W * H * 4), "native upload: GPU image equals decoded staging bytes"
    st = (C.c_uint64 * 2)()
    assert dll.fixture_upload_state(base, b1, st) == 1 and st[0] == 1 and st[1] == 1, list(st)
    print("map -> decode -> unmap(commit): pointer/pitch contract, timeline upload, readback equal: pass", flush=True)

    # B: rewrite of an already-written mip (old layout SHADER_READ_ONLY) and a discard (failed decode return word)
    d = mapdesc(b1)
    assert call(edge.MAP_SITE, dict(rdi=d, rbx=base + CTX)) & 0xFF == 1
    C.memmove(u64(MAPDESC), pattern(2, W * H * 4), W * H * 4)
    assert call(0x0050A590, dict(rdi=base + CTX, rsi=1), ret_elf=0x01A1B7F5) == MARK | 2
    assert read(b1) == pattern(2, W * H * 4), "rewrite after sampling layout"
    d = mapdesc(b1)
    assert call(edge.MAP_SITE, dict(rdi=d, rbx=base + CTX)) & 0xFF == 1
    C.memmove(u64(MAPDESC), pattern(3, W * H * 4), W * H * 4)
    assert call(0x0050A590, dict(rdi=base + CTX, rsi=0), ret_elf=0x01A1B8DF) == MARK | 2
    assert dll.fixture_pending(base + CTX) == 0
    assert read(b1) == pattern(2, W * H * 4), "failed decode (01A1B8DC) discards the slice"
    print("rewrite and discard (01A1B8DF return word): pass", flush=True)

    # C: stock replays
    other = 0x0B00_1000
    put(other, b"\0" * 0x80)
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(base + other), rbx=base + CTX)) == MARK | 1, "non-texfamily backing replays stock"
    put(CTX + 0x200, struct.pack("<Q", 0x1234) + b"\0" * 0x100)
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(b1), rbx=base + CTX + 0x200)) == MARK | 1, "foreign context replays stock"
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(b1, kind=1), rbx=base + CTX)) == MARK | 1, "desc +3C != 2 replays stock"
    assert call(0x0050A590, dict(rdi=base + CTX + 0x200, rsi=1)) == MARK | 2 and call(0x0050A590, dict(rdi=0)) == MARK | 2
    print("stock replays: non-native backing, foreign context, wrong desc kind, unmap of unknown context: pass", flush=True)

    # D: failure results are the stock null-map result (AL=0), never fabricated success
    put(CTX + 24, struct.pack("<I", 0x32))
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(b1), rbx=base + CTX)) & 0xFF == 0, "engine plane layout unknown -> fail"
    put(CTX + 24, struct.pack("<I", 1))
    big = 0x0B01_0000
    put(big, desc(4096, 4096, 28))
    bb = dll.fixture_make_backing(base, base + big)
    assert bb >= base + heap
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(bb), rbx=base + CTX), dimensions=(4096, 4096)) & 0xFF == 0, "64 MB plane exceeds the 8 MB staging budget"
    assert dll.fixture_pending(base + CTX) == 0
    # Duplicate subresource fails; the real mapper takes the stock false exit and aborts the transaction.
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(b1), rbx=base + CTX)) & 0xFF == 1
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(b1, at=MAPDESC + 0x100), rbx=base + CTX)) & 0xFF == 0
    assert dll.fixture_pending(base + CTX) == 1
    assert call(edge.ABORT_SITE, dict(rbx=base + CTX, rdx=base + MAPDESC)) == 0
    assert dll.fixture_pending(base + CTX) == 0
    # r78: the early format exit (cmp ax,400h; je 01A1C7DB) drops leases only on its taken arm.
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(b1), rbx=base + CTX)) & 0xFF == 1
    assert dll.fixture_pending(base + CTX) == 1
    call(edge.EARLY_SITE, dict(rbx=base + CTX, rax=0))
    assert dll.fixture_pending(base + CTX) == 1, "not-taken arm must keep the map transaction"
    call(edge.EARLY_SITE, dict(rbx=base + CTX, rax=0x400))
    assert dll.fixture_pending(base + CTX) == 0, "taken arm is the false exit"
    assert read(b1) == pattern(2, W * H * 4)
    print("failure paths: unknown plane layout, staging exhausted, repeated subresource -> AL=0; no stray state: pass", flush=True)

    # E: plane retire drops pending slices; backing retire drops layout state
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(b1), rbx=base + CTX)) & 0xFF == 1
    SHELL, PLANES = 0x0B02_0000, 0x0B02_0200
    put(SHELL, struct.pack("<Q", base + G(0x0A3E5C50)) + b"\0" * 0xA0)
    put(SHELL + 0x45, bytes([1]))
    put(SHELL + 0x60, struct.pack("<Q", base + PLANES))
    put(PLANES, struct.pack("<Q", b1) + b"\0" * 0x28)
    assert call(0x01A1A0F0, dict(rdi=base + SHELL)) == MARK | 3, "plane release replays the stock body"
    assert dll.fixture_pending(base + CTX) == 0, "release dropped the staging slice"
    assert call(0x0050A590, dict(rdi=base + CTX, rsi=1), ret_elf=0x01A1B7F5) == MARK | 2
    assert read(b1) == pattern(2, W * H * 4), "no upload after release"
    assert call(0x01A1A0F0, dict(rdi=0)) == MARK | 3 and call(0x01A1A0F0, dict(rdi=base + SHELL + 0x400)) == MARK | 3
    dll.fixture_retire_backing(base, b1)
    assert dll.fixture_upload_state(base, b1, st) == 0, "retired backing keeps no layout state"
    print("plane release / backing retire: slices dropped before the shell dies, layout state cleared: pass", flush=True)

    # F: real FP32 layout for a 4096-byte kind-10 row, followed
    # by the real RawImage update thunk on explicit pitched mip records.
    put(DESC, desc(256, 1, 0x02, 2))
    fp = dll.fixture_make_backing(base, base + DESC)
    assert fp >= base + heap
    put(CTX + 24, struct.pack("<I", 10))
    assert call(edge.MAP_SITE, dict(rdi=mapdesc(fp), rbx=base + CTX), dimensions=(256, 1), base_mip=1) & 0xFF == 1
    ptr = u64(MAPDESC)
    assert u32(MAPDESC + 8) == u32(MAPDESC + 12) == 2048
    probe = MAPDESC + 0x180
    call(edge.SIZE_SITE, dict(rax=base + probe, rdx=0, rcx=999, rbx=base + CTX, rsi=ptr))
    assert u64(probe + 0x10) == 2048, "size hook publishes the owning native lease span"
    call(edge.SIZE_SITE, dict(rax=base + probe, rdx=0, rcx=999, rbx=base + CTX, rsi=0))
    assert u64(probe + 0x10) == 999, "stock size remains unchanged"
    C.memmove(ptr, pattern(4, 2048), 2048)
    assert call(0x0050A590, dict(rdi=base + CTX, rsi=1), ret_elf=0x01A1B7F5) == MARK | 2
    assert read(fp, 1, 2048) == pattern(4, 2048)
    FMT, DATA, RECORDS, PIXELS = 0x0B02_0400, 0x0B02_0500, 0x0B02_0600, 0x0B04_0000
    put(PLANES, struct.pack("<Q", fp) + b"\0" * 0x28)
    put(SHELL + 0x44, bytes([2, 1]))
    q(SHELL + 0x58, base + FMT)
    put(FMT + 8, struct.pack("<IIQ", 10, 0x1002, base + G(0x01A1D5F0)))
    vt = G(0x0A3E5C50)
    q(vt + 0xb8, base + G(0x08CF9840))
    put(DATA, struct.pack("<IIBBHHH", 10, 0, 1, 2, 2, 0, 0))
    q(DATA + 0x10, base + RECORDS)
    for mip, n in enumerate((4096, 2048)):
        pixels = PIXELS + 0x20000 * mip
        put(pixels, pattern(5 + mip, n) + b"\xff" * 19)
        put(RECORDS + 32 * mip, struct.pack("<IIQQQ", 256 >> mip, 1, n + 19, n, base + pixels))
    call(edge.RAW_SITE, dict(rax=base + vt, rdi=base + SHELL, rsi=base + DATA))
    for mip, n in enumerate((4096, 2048)):
        assert read(fp, mip, n) == pattern(5 + mip, n)
    print("FP32 map/published span, nonzero mip origin, and pitched RawImage update: pass", flush=True)
    assert not traps, traps
    dll.fixture_retire_all(base)
    dll.fixture_shutdown()


def integrated_attach(base_pe):
    import pefile
    from installers.abi.attach_ps5_arena import attach

    image = pefile.PE(data=bytes(attach(bytearray(Path(base_pe).read_bytes()))))
    for elf, _ in edge.WINDOWS:
        assert image.get_data(pe(elf), 1) == b"\xe9", hex(elf)
    imports = {item.name for dll in image.DIRECTORY_ENTRY_IMPORT for item in dll.imports}
    assert set(edge.EXPORTS) <= imports

    def detour(elf):
        rva = pe(elf)
        opcode, displacement = struct.unpack('<Bi', image.get_data(rva, 5))
        assert opcode == 0xE9
        target = rva + 5 + displacement
        section = image.get_section_by_rva(target)
        assert section is not None and section.Characteristics & 0x20000000
        return target, image.get_data(target, 1024)

    raw, thunk = detour(edge.RAW_SITE)
    assert bytes.fromhex('4889c14889f24889fe') in thunk  # RCX=vptr, RDX=ImageData, RSI=shell
    replay = thunk.index(bytes.fromhex('48870424ffa0b8000000')) - 7
    assert thunk[replay:replay+3] == bytes.fromhex('488d05')
    assert raw + replay + 7 + struct.unpack_from('<i', thunk, replay + 3)[0] == pe(0x01A1BE0C)
    assert image.get_data(pe(edge.RAW_SITE) + 5, 1) == b'\x90'

    # r78: the ordered draw 00513FC3 is no longer a ring frontier; its console windows
    # inside 01A1FFA0 are owned by attach_ps5_sf_hal_draw (checked by test_ps5_sf_hal_draw).
    for elf, _ in edge.WINDOWS:
        target, thunk = detour(elf)
        assert bytes.fromhex('0f0b') in thunk, hex(elf)  # every edge keeps its focused stop
    assert image.get_data(pe(0x00AC3A23), 5) == bytes.fromhex('0f0b909090')
    print(f"full offline attach: {len(edge.EXPORTS)} imports, {len(edge.WINDOWS)} edges, RawImage stock continuation, TXD UD2 intact", flush=True)


def edges_x64(scene, iats, patches):
    """r78: execute the two abort edges (01A1C7D4, 01A1C4AC) as generated, in a synthetic
    mapping, with an assembly stub as the abort export (records RDI, counts calls)."""
    import ctypes as C
    k = C.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualAlloc.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    base = k.VirtualAlloc(None, 0x10030000, 0x2000, 0x40)
    assert base, C.WinError(C.get_last_error())
    committed = set()

    def put(rva, data):
        for page in range(rva & ~0xFFF, (rva + len(data) + 0xFFF) & ~0xFFF, 0x1000):
            if page not in committed:
                assert k.VirtualAlloc(base + page, 0x1000, 0x1000, 0x40), C.WinError(C.get_last_error())
                committed.add(page)
        C.memmove(base + rva, bytes(data), len(data))

    def q(rva, value):
        put(rva, struct.pack("<Q", value))

    def get(rva):
        return C.c_uint64.from_address(base + rva).value

    put(SCENE, scene)
    STUB, CELLS, CODE = 0x10028000, 0x10029000, 0x1002A000
    # abort stub (sysv64): [CELLS] = rdi; [CELLS+8] += 1; ret
    put(STUB, bytes.fromhex("48893d") + struct.pack("<i", CELLS - (STUB + 7)) +
        bytes.fromhex("48ff05") + struct.pack("<i", CELLS + 8 - (STUB + 14)) + b"\xc3")
    q(CELLS, 0)
    q(CELLS + 8, 0)
    for name, slot in iats.items():
        q(slot, base + STUB)
    for site, entry in patches.items():
        put(site, b"\xe9" + struct.pack("<i", entry - site - 5))
    seed_abort_guard(put, base)
    marks = {pe(edge.ABORT_EXIT): 1, pe(edge.EARLY_NEXT): 2}
    # landing pads: mov eax,mark; store rdx in [CELLS+16]; ret
    for rva, mark in marks.items():
        put(rva, b"\xb8" + struct.pack("<I", mark) + bytes.fromhex("488915") +
            struct.pack("<i", CELLS + 16 - (rva + 12)) + b"\xc3")

    def run(site_elf, rax, rbx):
        # push rbx; mov rax,imm; mov rbx,imm; call site; pop rbx; ret
        code = (b"\x53" + b"\x48\xb8" + struct.pack("<Q", rax) + b"\x48\xbb" + struct.pack("<Q", rbx) +
                b"\xe8" + struct.pack("<i", pe(site_elf) - (CODE + 21 + 5)) + b"\x5b\xc3")
        put(CODE, code)
        return C.CFUNCTYPE(C.c_uint32)(base + CODE)()

    ctx = 0x0BAD_C0DE_0000
    assert run(edge.ABORT_SITE, 0, ctx) == 1 and get(CELLS) == ctx and get(CELLS + 8) == 1
    assert get(CELLS + 16) == base + MAPDESC, "rdx reloaded from the stack-guard slot"
    assert run(edge.EARLY_SITE, 0x0400, ctx + 1) == 1 and get(CELLS) == ctx + 1 and get(CELLS + 8) == 2
    assert run(edge.EARLY_SITE, 0x0401, ctx + 2) == 2 and get(CELLS + 8) == 2, "not-taken arm calls no abort"
    assert run(edge.EARLY_SITE, 0x1400, ctx + 3) == 2, "only AX compares"
    print("abort edges x64: 01A1C7D4 drops leases and reloads RDX; 01A1C4AC taken arm aborts, other arm resumes 01A1C4B6: pass", flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("elf")
    ap.add_argument("images", nargs="+")
    ap.add_argument("--integrate", action="store_true")
    ap.add_argument("--no-gpu", action="store_true")
    a = ap.parse_args()
    sys.argv[1] = a.elf
    scene, iats, patches = preflight(a.elf, a.images)
    edges_x64(scene, iats, patches)
    if not a.no_gpu:
        execute(scene, iats, patches, compile_fixture())
    if a.integrate:
        integrated_attach(a.images[0])
