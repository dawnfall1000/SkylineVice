"""Row 252 checks: windows vs ELF / both PEs, emitted x64 on a synthetic
title mapping, real Rust placement on the actual Vulkan device. No boot."""

import argparse
import ctypes as C
import os
from pathlib import Path
import struct
import subprocess
import sys

import attach_ps5_row252_placement as edge
import attach_ps5_transient_transition as transition
from test_ps5_row180_nested_subsurface import readers

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "tools/title-startup/arena-host/src"
OUT = ROOT / "target/wk-r252"
DEPS = ROOT / "target/arena-host/release/deps"
ASH = DEPS / "libash-1a73d902eb6b27d5.rlib"
ANYHOW = DEPS / "libanyhow-f75d33db06c286de.rlib"
SCENE, IAT, WORK = 0x10010000, 0x10020000, 0x10030000
pe = edge._pe


def assemble(rva, *pieces):
    body = bytearray()
    for piece in pieces:
        if isinstance(piece, tuple):
            opcode, target = piece
            body.extend(bytes.fromhex(opcode))
            body.extend(struct.pack("<i", target - rva - len(body) - 4))
        else:
            body.extend(bytes.fromhex(piece) if isinstance(piece, str) else piece)
    return body


def transition_cuts():
    """Cut sites the transition installer still claims (captured, not run)."""
    captured = []
    original = transition._install
    transition._install = lambda cuts, *rest: captured.extend(cuts)
    try:
        transition.install_transient_transition(None, 0, None, None, None)
    finally:
        transition._install = original
    return {elf: original_bytes for elf, original_bytes, _ in captured}


def preflight():
    elf = (ROOT / "_decomp/ps5-retail/eboot.elf").read_bytes()
    windows = (*edge.ANCHORS, *edge.CUTS)
    # Exact windows must not overlap each other or the remaining transition cuts.
    spans = sorted((site, site + len(stock) // 2) for site, stock in windows)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:]))
    claimed = transition_cuts()
    assert set(claimed) >= {site for site, _ in edge.CUTS}, "transfer source changed"
    remaining = {s: b for s, b in claimed.items() if s not in dict(edge.CUTS)}
    for site, stock in windows:
        for other, data in remaining.items():
            assert other + len(data) // 2 <= site or site + len(stock) // 2 <= other, hex(other)
    out = None
    for stage in ("ps5-boot-current", "ps5-boot-native-menu-regular-ui-smh-pe"):
        image = (ROOT / f"target/{stage}/retail.exe").read_bytes()
        read_elf, read_pe = readers(elf, image)
        for site, stock in windows:
            assert read_elf(pe(site), len(stock) // 2) == bytes.fromhex(stock), hex(site)
        if stage == "ps5-boot-current":
            read = read_pe
        else:
            # Staged PE: the transition installer owns both cuts today.
            for site, stock in edge.ANCHORS:
                assert read_pe(pe(site), len(stock) // 2) == bytes.fromhex(stock), hex(site)
            for site, stock in edge.CUTS:
                data = read_pe(pe(site), len(stock) // 2)
                assert data[0] == 0xE9 and data != bytes.fromhex(stock), hex(site)
            continue
        for reader in (read_elf, read):
            scene, iats, patches = bytearray(), {}, {}

            def patch(site, stock, entry, opcode):
                assert reader(site, len(stock) // 2) == bytes.fromhex(stock)
                assert site not in patches
                patches[site] = (stock, entry, opcode)

            edge.install_row252_placement(scene, SCENE,
                lambda name: iats.setdefault(name, IAT + 8 * len(iats)), patch, reader)
            if out is not None:
                assert out == (scene, iats, patches)
            out = scene, iats, patches
    assert len(out[1]) == 2 and len(out[2]) == 2
    print(f"{len(windows)} windows match ELF and baseline; staged PE anchors match and "
          f"both cuts carry the transition installer's JMP; {len(remaining)} remaining "
          f"transition cuts do not overlap; {len(out[0])} thunk bytes", flush=True)
    return out


FIXTURE = r'''
#![allow(dead_code, unused_imports)]
mod startup_output {
    use anyhow::Result;
    use std::panic::catch_unwind;
    __BRIDGE__
    type TitleLockOperation = unsafe extern "sysv64" fn(*mut u8);
    __LOCK__
    pub(crate) mod startup_transient_transition {
        use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
        use anyhow::{Context, Result, ensure};
        use ash::vk;
        use std::collections::BTreeMap;
        use std::sync::{Arc, Mutex};
        const MODE: usize = 0x0e39_4158;
        __TRANSITION__
        #[path = "__PLAN__"]
        pub(crate) mod placement_plan;
        #[path = "__OWNER__"]
        pub(crate) mod row252_placement;
    }
}
#[path = "__FRAME__"]
mod startup_frame_commands;
mod renderer_memory {
    use anyhow::{Context, Result};
    use ash::{Device, Entry, Instance, vk};
    use std::sync::Mutex;
    pub(crate) struct Vulkan { pub entry: Entry, pub inst: Instance, pub physical: vk::PhysicalDevice, pub dev: Device, pub family: u32 }
    pub(crate) static DEVICE: Mutex<Option<Vulkan>> = Mutex::new(None);
    pub(crate) fn with_startup_device<T>(f: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>) -> Result<T> {
        let d = DEVICE.lock().unwrap();
        let v = d.as_ref().context("missing renderer device")?;
        f(&v.inst, v.physical, &v.dev)
    }
    fn init() -> Result<u64> {
        let entry = unsafe { Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let inst = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)? };
        let physical = unsafe { inst.enumerate_physical_devices()? }[0];
        let props = unsafe { inst.get_physical_device_properties(physical) };
        eprintln!("fixture device {:?}, bufferImageGranularity {}", props.device_name_as_c_str()?, props.limits.buffer_image_granularity);
        let families = unsafe { inst.get_physical_device_queue_family_properties(physical) };
        let family = families.iter().position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS)).context("graphics queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.])];
        let mut v13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
        let dev = unsafe { inst.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues).push_next(&mut v13), None)? };
        *DEVICE.lock().unwrap() = Some(Vulkan { entry, inst, physical, dev, family });
        Ok(props.limits.buffer_image_granularity)
    }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_init() -> u64 {
        init().unwrap_or_else(|e| { eprintln!("fixture Vulkan init failed: {e:#}"); 0 })
    }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_shutdown() {
        if let Some(v) = DEVICE.lock().unwrap().take() {
            unsafe { v.dev.device_wait_idle().ok(); v.dev.destroy_device(None); v.inst.destroy_instance(None); }
        }
    }
}
use ash::vk;
use anyhow::{Context, Result, ensure};
use startup_output::startup_transient_transition::row252_placement::*;

fn guest(backing: usize) -> TransientKey { TransientKey::Guest { backing } }

fn overlap(a: &PlacedTransient, b: &PlacedTransient) -> bool {
    match (a.residence, b.residence) {
        (Residence::Placed { memory: m1, offset: o1, size: s1, .. }, Residence::Placed { memory: m2, offset: o2, size: s2, .. }) =>
            m1 == m2 && o1 < o2 + s2 && o2 < o1 + s1,
        _ => false,
    }
}

fn verify(base: usize, b: [usize; 5], v: [usize; 5]) -> Result<()> {
    let image = base as *const u8;
    let [ta, tb, bc, bd, pre] = b;
    let a = resolve_transient(image, guest(ta), 0x10)?;
    let bb = resolve_transient(image, guest(tb), 0x16)?;
    let c = resolve_transient(image, guest(bc), 0x13)?;
    let d = resolve_transient(image, guest(bd), 0x17)?;
    let p = resolve_transient(image, guest(pre), 0x12)?;
    ensure!(resolve_transient(image, guest(ta), 0x13).is_err(), "pass bound not enforced");
    ensure!(overlap(&a, &bb) && a.aliases.contains(&guest(tb)) && bb.aliases.contains(&guest(ta)), "A/B did not alias: {a:?} {bb:?}");
    ensure!(!overlap(&c, &a) && !overlap(&c, &bb) && !c.aliases.contains(&guest(ta)), "live C overlaps: {c:?}");
    ensure!(d.must_discard() && !overlap(&d, &c), "D: {d:?}");
    ensure!(p.residence == Residence::Prebound && p.aliases.is_empty(), "prebound: {p:?}");
    ensure!(a.generation == c.generation && a.descriptor != c.descriptor, "descriptor identity");
    let native = resolve_transient(image, TransientKey::Native { cell: 0x0BEF_FFE8, ordinal: 1 }, 0x11)?;
    ensure!(matches!(native.handle, PlacedHandle::Buffer { size: 4096, .. }), "native enrollment {native:?}");
    let [sa, sc, stb, std, fa] = v;
    let view = resolve_transient_view(image, sa, 0x11)?;
    ensure!(view.role == ViewRole::Sampled && matches!(view.view, PlacedView::Image { format: vk::Format::R16G16B16A16_SFLOAT, .. }), "{view:?}");
    let view = resolve_transient_view(image, sc, 0x11)?;
    ensure!(matches!(view.view, PlacedView::Buffer { offset: 160, range: 1600, .. }), "{view:?}");
    let view = resolve_transient_view(image, stb, 0x15)?;
    ensure!(view.role == ViewRole::Storage && matches!(view.view, PlacedView::Image { format: vk::Format::R32G32B32A32_UINT, .. }), "{view:?}");
    let view = resolve_transient_view(image, std, 0x17)?;
    ensure!(matches!(view.view, PlacedView::Buffer { offset: 0, range: 1024, .. }), "{view:?}");
    let view = resolve_transient_view(image, fa, 0x12)?;
    ensure!(view.role == ViewRole::Attachment, "{view:?}");
    gpu(&a, &bb, &c)
}

fn gpu(a: &PlacedTransient, b: &PlacedTransient, c: &PlacedTransient) -> Result<()> {
    let d = renderer_memory::DEVICE.lock().unwrap();
    let v = d.as_ref().context("device")?;
    let dev = &v.dev;
    unsafe {
        let pool = dev.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(v.family), None)?;
        let cmd = dev.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1))?[0];
        dev.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())?;
        let stage = vk::PipelineStageFlags2::CLEAR;
        let access = vk::AccessFlags2::TRANSFER_WRITE;
        let dst = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
        let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
        for (t, clear) in [(a, vk::ClearColorValue { float32: [1.0; 4] }), (b, vk::ClearColorValue { uint32: [7; 4] })] {
            let barrier = t.first_use_image_barrier(stage, access, dst, vk::ImageLayout::GENERAL)?;
            ensure!(barrier.old_layout == vk::ImageLayout::UNDEFINED, "aliased first use must discard");
            dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&[barrier]));
            let PlacedHandle::Image { image, .. } = t.handle else { anyhow::bail!("image") };
            dev.cmd_clear_color_image(cmd, image, dst, &clear, &[range]);
        }
        let barrier = c.first_use_buffer_barrier(vk::PipelineStageFlags2::CLEAR, access)?;
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]));
        let PlacedHandle::Buffer { buffer, .. } = c.handle else { anyhow::bail!("buffer") };
        dev.cmd_fill_buffer(cmd, buffer, 0, vk::WHOLE_SIZE, 0x1234_5678);
        dev.end_command_buffer(cmd)?;
        let fence = dev.create_fence(&vk::FenceCreateInfo::default(), None)?;
        let queue = dev.get_device_queue(v.family, 0);
        dev.queue_submit(queue, &[vk::SubmitInfo::default().command_buffers(&[cmd])], fence)?;
        dev.wait_for_fences(&[fence], true, 5_000_000_000)?;
        dev.destroy_fence(fence, None);
        dev.destroy_command_pool(pool, None);
    }
    Ok(())
}

struct Prebound { dev: ash::Device, image: vk::Image, view: vk::ImageView, memory: vk::DeviceMemory }
impl Drop for Prebound {
    fn drop(&mut self) { unsafe { self.dev.destroy_image_view(self.view, None); self.dev.destroy_image(self.image, None); self.dev.free_memory(self.memory, None); } }
}

fn prebound(base: usize, backing: usize) -> Result<()> {
    let target = renderer_memory::with_startup_device(|inst, physical, dev| unsafe {
        let image = dev.create_image(&vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D)
            .format(vk::Format::R16G16B16A16_SFLOAT).extent(vk::Extent3D { width: 16, height: 16, depth: 1 })
            .mip_levels(1).array_layers(1).samples(vk::SampleCountFlags::TYPE_1).tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT), None)?;
        let req = dev.get_image_memory_requirements(image);
        let props = inst.get_physical_device_memory_properties(physical);
        let index = (0..props.memory_type_count).find(|&i| req.memory_type_bits & (1 << i) != 0
            && props.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)).context("type")?;
        let memory = dev.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)?;
        dev.bind_image_memory(image, memory, 0)?;
        let view = dev.create_image_view(&vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D)
            .format(vk::Format::R16G16B16A16_SFLOAT).subresource_range(vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1)), None)?;
        Ok(Prebound { dev: dev.clone(), image, view, memory })
    })?;
    let (image, view) = (target.image, target.view);
    unsafe {
        startup_output::startup_transient_transition::publish_transient_texture(base as *const u8, backing, 0x11, 0x12, image,
            startup_output::startup_transient_transition::TransientViews { sampled: Some(view), storage: None, attachment: Some(view) },
            std::sync::Arc::new(target))
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn fixture_prebound(base: usize, backing: usize) -> u32 {
    prebound(base, backing).map(|_| 1).unwrap_or_else(|e| { eprintln!("prebound: {e:#}"); 0 })
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_enroll(base: usize) -> u32 {
    enroll_native_transient(base as *const u8, 0, 0x0BEF_FFE8, 1, NativeTransientDesc::Buffer { size: 4096 }, 0x11, 0x13)
        .map(|_| 1).unwrap_or(0)
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_verify(base: usize, b: *const [usize; 5], v: *const [usize; 5]) -> u32 {
    verify(base, unsafe { *b }, unsafe { *v }).map(|_| 1).unwrap_or_else(|e| { eprintln!("verify: {e:#}"); 0 })
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_live(base: usize, backing: usize) -> u32 {
    resolve_transient(base as *const u8, guest(backing), 0x10).is_ok() as u32
}
'''


def compile_fixture():
    transition_text = (SRC / "startup_transient_transition.rs").read_text(encoding="utf-8")
    start = transition_text.index("#[derive(Clone, Copy, PartialEq, Eq)]\npub(crate) struct TransientViews")
    stop = transition_text.index("unsafe fn inspect_color_rebuilds")
    output = (SRC / "startup_output.rs").read_text(encoding="utf-8")
    b0 = output.index("pub(super) fn effect_bridge_result")
    bridge = output[b0:output.index("\n}", b0) + 2]
    l0 = output.index("unsafe fn frame_ring_lock")
    lock = output[l0:output.index("\n}", l0) + 2]
    text = (FIXTURE.replace("__BRIDGE__", bridge).replace("__LOCK__", lock)
            .replace("__TRANSITION__", transition_text[start:stop])
            .replace("__PLAN__", (SRC / "startup_transient_placement_plan.rs").as_posix())
            .replace("__OWNER__", (SRC / "startup_row252_placement.rs").as_posix())
            .replace("__FRAME__", (SRC / "startup_frame_commands.rs").as_posix()))
    OUT.mkdir(parents=True, exist_ok=True)
    rs, dll = OUT / "placement_fixture.rs", OUT / "placement_fixture.dll"
    rs.write_text(text, encoding="utf-8")
    subprocess.run(["rustc", "--edition=2024", "--crate-type=cdylib", "-C", "panic=abort", "-O",
                    str(rs), "-L", f"dependency={DEPS}", "--extern", f"ash={ASH}",
                    "--extern", f"anyhow={ANYHOW}", "-o", str(dll)], check=True)
    return dll


# Guest layout inside the synthetic mapping (all PE RVAs).
ACTIVE, ALLOCATED, MODE = 0x0E3E1F28, 0x0E3E1F30, 0x0E394158
PHYS_POOLS, VIEW_POOLS = 0x0E3E1F00, (0x0E3E1F08, 0x0E3E1F10, 0x0E3E1F18)
PHYS_CAPS, VIEW_CAPS = 0x0E7CBB30, 0x0E7CBB38


def execute(scene, iats, patches, dll_path):
    dll = C.WinDLL(str(dll_path))
    for name in ("fixture_prebound", "fixture_live"):
        getattr(dll, name).argtypes = [C.c_size_t, C.c_size_t]
    dll.fixture_enroll.argtypes = [C.c_size_t]
    dll.fixture_verify.argtypes = [C.c_size_t, C.c_void_p, C.c_void_p]
    dll.fixture_init.restype = C.c_uint64
    k = C.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = C.c_void_p, C.c_size_t, C.c_ulong
    base = k.VirtualAlloc(None, WORK + 0x20000, 0x2000, 0x40)
    assert base
    committed = set()

    def put(rva, data):
        data = bytes.fromhex(data) if isinstance(data, str) else bytes(data)
        for page in range(rva & -0x1000, (rva + len(data) + 0xfff) & -0x1000, 0x1000):
            if page not in committed:
                assert k.VirtualAlloc(base + page, 0x1000, 0x1000, 0x40)
                committed.add(page)
        C.memmove(base + rva, data, len(data))

    def q(rva, value):
        put(rva, struct.pack("<Q", value))

    def run(rva):
        return C.CFUNCTYPE(C.c_uint64)(base + rva)()

    traps, expected = [], [None]
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @handler_type
    def handler(pointers):
        record, context = pointers[0], pointers[1]
        code = C.c_uint32.from_address(record).value
        rip = C.c_uint64.from_address(context + 0xF8)
        if not (expected[0] and base + SCENE <= rip.value < base + SCENE + len(scene)):
            return 0
        opcode = C.string_at(rip.value, 2)
        if (code, opcode) != expected[0]:
            return 0
        traps.append(opcode.hex())
        rip.value = base + WORK + 0x400
        return -1

    k.AddVectoredExceptionHandler.argtypes = C.c_ulong, handler_type
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = (C.c_void_p,)
    veh = k.AddVectoredExceptionHandler(1, handler)
    assert veh

    def trap(kind, action):
        expected[0] = kind
        before = len(traps)
        try:
            assert action() == 0xDEAD
            assert len(traps) == before + 1
        finally:
            expected[0] = None

    UD2, INT41 = (0xC000001D, b"\x0f\x0b"), (0xC0000005, b"\xcd\x41")
    planner_site, reset_site = pe(edge.PLANNER[0]), pe(edge.RESET[0])
    stub, reset_stub = WORK + 0x500, WORK + 0x580
    rows_rva = WORK + 0x6000

    def place(count):
        put(stub, assemble(stub, "5357564883ec20", b"\x48\xc7\xc7\x00\x00\x00\x00",
                           b"\x48\xbe" + struct.pack("<Q", base + rows_rva),
                           b"\x48\xc7\xc2" + struct.pack("<I", count),
                           ("e8", planner_site), "4883c4205e5f5bc3"))
        return run(stub)

    def node_list(pool, slab, stride, payloads):
        """Pool header at `pool`, nodes at `slab`; payload(node) fills fields."""
        q(pool + 0x20, base + slab)
        q(pool + 0x40, len(payloads))
        nodes = [slab + i * stride for i in range(len(payloads))]
        links = [base + n for n in nodes] + [base + pool + 0x28]
        q(pool + 0x30, links[0])
        for i, n in enumerate(nodes):
            put(n, b"\0" * stride)
            q(n + 8, links[i + 1])
            payloads[i](n)
        return nodes

    backings = [WORK + 0x5000 + i * 0x100 for i in range(5)]

    def backing(rva, kind, ident, usage, *, w=0, h=0, fmt=0, elements=0, stride=0):
        put(rva, b"\0" * 0x80)
        put(rva + 0x08, struct.pack("<IHHHH", elements, stride, usage, kind, ident))
        put(rva + 0x38, struct.pack("<HHHBBBBB", w, h, 1, 1, fmt, 0, 0, 1))

    def setup(rows, views):
        """rows: [(backing_rva, first, last)], views: 3 lists of payload fns."""
        q(ACTIVE, 1)
        q(ALLOCATED, 1)
        put(MODE, b"\x01")
        put(0x11050, "c3")
        put(0x11000, "c3")
        q(PHYS_POOLS, base + WORK + 0x2000)
        q(PHYS_CAPS, base + WORK + 0x2100)
        q(WORK + 0x2100, 8)
        q(VIEW_CAPS, base + WORK + 0x2200)
        q(WORK + 0x2200, 8)
        for i, pool in enumerate(VIEW_POOLS):
            q(pool, base + WORK + 0x3000 + 0x100 * i)

        def phys(rva, first, last):
            def fill(n):
                q(n + 0x10, base + rva)
                q(n + 0x18, 2)  # tag-2 entry, end of list
                put(n + 0x20, struct.pack("<II", first, last))
                q(rva + 0x30, base + n + 0x18)
            return fill

        nodes = node_list(WORK + 0x2000, WORK + 0x4000, 0x30, [phys(*row) for row in rows])
        for i, n in enumerate(nodes):
            q(rows_rva + 0x18 * i, base + n + 0x10)
        for i, (payloads, stride) in enumerate(zip(views, (0x40, 0x40, 0x28))):
            node_list(WORK + 0x3000 + 0x100 * i, WORK + 0x7000 + 0x400 * i, stride, payloads)

    def view(record, target, *, flags=0, recipe=b"", at=0x18):
        def fill(n):
            put(record, b"\0" * 0x20)
            q(record + 8, base + target)
            put(record + 0x12, bytes([flags]))
            q(n + 0x10, base + record)
            if recipe:
                put(n + at, recipe)
        return fill

    tex_full = struct.pack("<IIIII", 0, 0, 1, 0, 1)  # +0 ?, mip 0 x1, layer 0 x1
    ta, tb, bc, bd, tp = backings
    records = [WORK + 0x9000 + i * 0x40 for i in range(6)]
    sa, sc, stb, std, fa, fp = records

    def good_views():
        return (
            [view(sa, ta, recipe=tex_full), view(sc, bc, recipe=struct.pack("<III", 10, 100, 0), at=0x34),
             view(records[5] + 0x200, tp, recipe=tex_full)],
            [view(stb, tb, recipe=tex_full), view(std, bd, recipe=struct.pack("<III", 0, 999, 0), at=0x34)],
            [view(fa, ta, flags=1, recipe=struct.pack("<IIIB", 0, 0, 1, 0x0a)),
             view(fp, tp, flags=1, recipe=struct.pack("<IIIB", 0, 0, 1, 0x0a))],
        )

    def good_rows():
        backing(ta, 0x0981, 0x31, 0x20, w=64, h=32, fmt=0x0a)
        backing(tb, 0x0981, 0x32, 0x20, w=64, h=32, fmt=0x03)
        backing(bc, 0x1601, 0x33, 0, elements=1000, stride=16)
        backing(bd, 0x0101, 0x34, 0x80, elements=256, stride=4)
        backing(tp, 0x0981, 0x35, 0x20, w=16, h=16, fmt=0x0a)
        return [(ta, 0x10, 0x12), (tb, 0x14, 0x16), (bc, 0x10, 0x16), (bd, 0x17, 0x17), (tp, 0x11, 0x12)]

    try:
        put(SCENE, scene)
        put(WORK + 0x400, "b8adde0000c3")
        for name, addr in iats.items():
            q(addr, C.cast(getattr(dll, name.decode()), C.c_void_p).value)
        for site, (original, to, op) in patches.items():
            put(site, assemble(site, (op.hex(), to)).ljust(len(original) // 2, b"\x90"))
        put(pe(edge.REJOIN), "b811110000c3")
        put(pe(0x0852FACD), "0f94c00fb6c00d00220000c3")  # report ZF after the replayed store
        put(reset_stub, assemble(reset_stub, "534883ec2031c0", ("e8", reset_site), "4883c4205bc3"))

        rows = good_rows()
        setup(rows, good_views())
        # No renderer: native allocation class (INT 41), nothing published.
        trap(INT41, lambda: place(len(rows)))
        assert dll.fixture_live(base, base + ta) == 0
        bits = dll.fixture_init()
        assert bits, "Vulkan init"
        assert dll.fixture_prebound(base, base + tp) == 1
        assert dll.fixture_enroll(base) == 1
        # Count changed between collection and the call: reject.
        trap(UD2, lambda: place(len(rows) - 1))
        # Unverified engine format: focused reject, nothing published.
        rows = good_rows()
        backing(tb, 0x0981, 0x32, 0x20, w=64, h=32, fmt=0x77)
        setup(rows, good_views())
        trap(UD2, lambda: place(len(rows)))
        assert dll.fixture_live(base, base + ta) == 0
        rows = good_rows()
        # Final rebuild 08517A80 (usage 0x40, flags bit 0 clear) is not lowered.
        bad = good_views()
        backing(ta, 0x0981, 0x31, 0x60, w=64, h=32, fmt=0x0a)
        setup(rows, (bad[0], bad[1], [view(fa, ta, flags=0, recipe=struct.pack("<IIIB", 0, 0, 1, 0x0a))]))
        trap(UD2, lambda: place(len(rows)))
        rows = good_rows()
        setup(rows, good_views())
        assert place(len(rows)) == 0x1111, "native placement must rejoin 08530BC3"
        b5 = (C.c_size_t * 5)(*(base + x for x in (ta, tb, bc, bd, tp)))
        v5 = (C.c_size_t * 5)(*(base + x for x in (sa, sc, stb, std, fa)))
        assert dll.fixture_verify(base, b5, v5) == 1
        # Reset: flags of the preceding CMP survive, store replays, generation retires.
        assert run(reset_stub) == 0x2201
        assert C.c_uint8.from_address(base + MODE).value == 0
        assert dll.fixture_live(base, base + ta) == 0
        put(MODE, b"\x01")
        assert run(reset_stub) == 0x2201  # nothing live: still replays stock
        # Re-drain after reset publishes a new generation.
        assert place(len(rows)) == 0x1111 and dll.fixture_live(base, base + ta) == 1
        assert run(reset_stub) == 0x2201
        dll.fixture_shutdown()
    finally:
        assert k.RemoveVectoredExceptionHandler(veh)
        assert k.VirtualFree(base, 0, 0x8000)
    print("Executed emitted x64: no-renderer INT 41, count/format/final-rebuild rejects, native "
          "placement with aliasing + views + prebound + native enrollment on the real device, "
          "first-use barriers submitted, reset flag/store replay, retire and re-drain", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bytes-only", action="store_true")
    parser.add_argument("--execute", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    prepared = preflight()
    if args.execute:
        execute(*prepared, args.execute)
    elif not args.bytes_only:
        path = compile_fixture()
        env = os.environ | {"VK_LOADER_LAYERS_DISABLE": "~implicit~"}
        subprocess.run([sys.executable, __file__, "--execute", str(path)], env=env, timeout=120, check=True)
